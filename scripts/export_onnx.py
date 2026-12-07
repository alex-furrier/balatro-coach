#!/usr/bin/env python3
"""Export BalatroAI SP320M PyTorch policy to a unified FP32 ONNX graph and verify parity.

Usage:
    python scripts/export_onnx.py --verify
"""

from __future__ import annotations

import argparse
import hashlib
import json
import sys
from pathlib import Path

import numpy as np
import torch
import torch.nn as nn
import torch.nn.functional as F

DEFAULT_WEIGHTS = Path(
    "/Users/alexfurrier/Documents/Codex/2026-11-27/task/Forkei-BalatroAI/runs/weights/balatroai-net-SP320M.pt"
)
DEFAULT_BALATROAI_PY = Path(
    "/Users/alexfurrier/Documents/Codex/2026-11-27/task/Forkei-BalatroAI/engine-py/python"
)
DEFAULT_FIXTURES_DIR = Path(
    "/Users/alexfurrier/Documents/Codex/2026-11-27/task/Forkei-coach/coach/fixtures"
)
DEFAULT_OUT_DIR = Path("/tmp/balatro-coach-onnx")
ONNX_FILENAME = "balatro-coach-SP320M.onnx"

# Sorted list of all 25 active raw observation tensors consumed by SP320M (r5).
OBS_KEYS: tuple[str, ...] = (
    "consumables",
    "consumables_id",
    "deck_aux",
    "deck_mods",
    "deck_remaining",
    "g_pv",
    "g_r5",
    "g_x",
    "global",
    "global_ids",
    "hand",
    "jokers",
    "jokers_id",
    "jokers_x",
    "pack",
    "pack_effect",
    "pack_id",
    "pack_x",
    "shop",
    "shop_id",
    "shop_x",
    "sub_play",
    "tok_r5",
    "x5",
    "x5_id",
)

OUTPUT_NAMES: tuple[str, ...] = (
    "type_logits",
    "play_logits",
    "discard_logits",
    "ptr_logits",
    "move_to_logits",
    "tgt_cons_logits",
    "tgt_pack_logits",
    "value",
)


class BalatroCoachOnnxWrapper(nn.Module):
    """Pure FP32 inference wrapper exposing all policy heads from raw r5 obs tensors."""

    def __init__(self, net: nn.Module, policy_mod) -> None:
        super().__init__()
        self.net = net
        self.X5 = policy_mod.X5
        self.F_CARD = policy_mod.F_CARD
        self.F_JOKER = policy_mod.F_JOKER
        self.F_CONS = policy_mod.F_CONS
        self.F_SHOP = policy_mod.F_SHOP
        self.R5T_SHOP0 = policy_mod.R5T_SHOP0
        self.N_SHOP = policy_mod.N_SHOP
        self.MAX_PACK = policy_mod.MAX_PACK
        self.MAX_TGT = policy_mod.MAX_TGT
        self.HAND_WINDOW = policy_mod.HAND_WINDOW
        self.register_buffer(
            "tgt_steps", torch.arange(self.MAX_TGT, dtype=torch.long), persistent=False
        )

    def _merge_r5_obs(self, obs: dict[str, torch.Tensor]) -> dict[str, torch.Tensor]:
        X = self.X5
        B = obs["hand"].shape[0]
        dev = obs["hand"].device

        def blk(off: int, rows: int, cols: int, dtype: torch.dtype) -> torch.Tensor:
            return obs["x5"][:, off : off + rows * cols].reshape(B, rows, cols).to(dtype)

        def ids(off: int, n: int) -> torch.Tensor:
            return obs["x5_id"][:, off : off + n]

        o = dict(obs)
        o["hand"] = torch.cat(
            [obs["hand"], blk(X["HAND"], X["HAND_X5"], self.F_CARD, obs["hand"].dtype)], 1
        )
        o["jokers"] = torch.cat(
            [obs["jokers"], blk(X["JOKERS"], X["JOK_X5"], self.F_JOKER, obs["jokers"].dtype)], 1
        )
        o["jokers_x"] = torch.cat(
            [
                obs["jokers_x"],
                blk(X["JOKERS_X"], X["JOK_X5"], X["F_JOKER_X"], obs["jokers_x"].dtype),
            ],
            1,
        )
        o["jokers_id"] = torch.cat([obs["jokers_id"], ids(X["ID_JOKERS"], X["JOK_X5"])], 1)
        o["consumables"] = torch.cat(
            [
                obs["consumables"],
                blk(X["CONS"], X["CONS_X5"], self.F_CONS, obs["consumables"].dtype),
            ],
            1,
        )
        o["consumables_id"] = torch.cat(
            [obs["consumables_id"], ids(X["ID_CONS"], X["CONS_X5"])], 1
        )
        o["shop"] = torch.cat(
            [obs["shop"], blk(X["SHOP"], X["VOUCH_X5"], self.F_SHOP, obs["shop"].dtype)], 1
        )
        o["shop_id"] = torch.cat([obs["shop_id"], ids(X["ID_SHOP"], X["VOUCH_X5"])], 1)
        o["shop_x"] = torch.cat(
            [
                obs["shop_x"],
                torch.zeros(
                    B, X["VOUCH_X5"], obs["shop_x"].shape[-1], dtype=obs["shop_x"].dtype, device=dev
                ),
            ],
            1,
        )
        tok = obs["tok_r5"][:, self.R5T_SHOP0 : self.R5T_SHOP0 + self.N_SHOP]
        o["shop_card_r5"] = torch.cat(
            [tok, torch.zeros(B, X["VOUCH_X5"], self.F_CARD, dtype=tok.dtype, device=dev)], 1
        )
        o["x5_g"] = obs["x5"][:, X["G"] : X["G"] + X["G_LEN"]]
        return o

    def _encode_onnx(
        self, o: dict[str, torch.Tensor]
    ) -> tuple[torch.Tensor, torch.Tensor]:
        net = self.net
        toks, present = net._tokens(o)
        B = toks.shape[0]
        S = int(net.L.n_tokens)
        x = toks
        amask = present.view(B, 1, 1, S)
        for lyr in net.encoder.layers:
            d = int(lyr.norm1.normalized_shape[0])
            H = int(lyr.self_attn.num_heads)
            hd = d // H
            h = lyr.norm1(x)
            qkv = F.linear(h, lyr.self_attn.in_proj_weight, lyr.self_attn.in_proj_bias)
            qkv = qkv.reshape(B, S, 3, H, hd).permute(2, 0, 3, 1, 4)
            q, k, v = qkv[0], qkv[1], qkv[2]
            scale = hd ** -0.5
            attn = torch.matmul(q, k.transpose(-2, -1)) * scale
            attn = attn.masked_fill(~amask, float("-inf"))
            attn = F.softmax(attn, dim=-1)
            a = torch.matmul(attn, v)
            a = a.transpose(1, 2).reshape(B, S, d)
            x = x + F.linear(a, lyr.self_attn.out_proj.weight, lyr.self_attn.out_proj.bias)
            h = lyr.norm2(x)
            x = x + lyr.linear2(F.gelu(lyr.linear1(h)))

        out = net.out_norm(x)
        scores = (net.pool_k(out) @ net.pool_q).masked_fill(~present, -1e9)
        w = F.softmax(scores, -1).unsqueeze(-1)
        pooled = (out * w).sum(1)
        trunk = net.trunk(torch.cat([pooled, out[:, int(net.L.t_glob)]], -1))
        net._pv = None
        return out, trunk

    def forward(self, *tensors: torch.Tensor) -> tuple[torch.Tensor, ...]:
        net = self.net
        L = net.L
        raw_obs = {k: t for k, t in zip(OBS_KEYS, tensors)}
        o = self._merge_r5_obs(raw_obs)

        out, trunk = self._encode_onnx(o)

        B = trunk.shape[0]
        value = net.value_head(trunk).squeeze(-1)

        g_hand, g_jok, g_cons, g_shop, g_pack, _ = out.split(
            [int(L.n_hand), int(L.n_jok), int(L.n_cons), int(L.n_shop), int(self.MAX_PACK), 1], 1
        )
        groups = (
            (int(L.t_hand), int(L.n_hand), g_hand),
            (int(L.t_joker), int(L.n_jok), g_jok),
            (int(L.t_cons), int(L.n_cons), g_cons),
            (int(L.t_shop), int(L.n_shop), g_shop),
            (int(L.t_pack), int(self.MAX_PACK), g_pack),
        )

        def window(t0: int, w: int) -> torch.Tensor:
            for g0, gn, gt in groups:
                if g0 <= t0 < g0 + gn:
                    return gt[:, t0 - g0 : t0 - g0 + w]
            raise AssertionError((t0, w))

        # 1. Action-type raw logits (B, n_types)
        type_logits = net.type_head(trunk)
        if net.has_type_skip:
            type_logits = type_logits + net.type_skip(o["global"].float())

        # 2. Play & Discard subset raw logits (B, N_SUB)
        e = net.sub_card(g_hand[:, : self.HAND_WINDOW])
        lin = net.sub_mlp[0]
        ew = F.linear(e, lin.weight)
        cw = F.linear(net.sub_ctx(trunk), lin.weight, lin.bias)
        base_pre = net.SUBF @ ew + cw.unsqueeze(1)

        if net.obs_v4:
            pv = net._pv_split(o)
            pre_p = base_pre + net.pv_play(pv["f_p"])
            skip_p = net.pv_play_skip(pv["f_p"]).squeeze(-1)
            pre_d = base_pre + net.pv_disc(pv["f_d"])
            skip_d = net.pv_disc_skip(pv["f_d"]).squeeze(-1)
        else:
            pre_p = base_pre
            skip_p = 0.0
            pre_d = base_pre
            skip_d = 0.0

        play_logits = (
            F.linear(F.gelu(pre_p), net.play_out.weight, net.play_out.bias).squeeze(-1) + skip_p
        )
        discard_logits = (
            F.linear(F.gelu(pre_d), net.discard_out.weight, net.discard_out.bias).squeeze(-1)
            + skip_d
        )

        # 3. All 8 pointer heads laid out to (B, 8, ptr_w)
        ptrs = [
            net.ptr_sell_joker,
            net.ptr_sell_cons,
            net.ptr_use_cons,
            net.ptr_buy,
            net.ptr_buy_use,
            net.ptr_open_pack,
            net.ptr_pick_pack,
            net.ptr_move_from,
        ]
        dk = net.ptr_buy.q.out_features
        qall = F.linear(
            trunk,
            torch.cat([q_.q.weight for q_ in ptrs], 0),
            torch.cat([q_.q.bias for q_ in ptrs], 0),
        ).view(B, len(ptrs), dk)
        wl = []
        for h, (q_, (t0, w)) in enumerate(zip(ptrs, L.ptr_windows)):
            kh = q_.k(window(t0, w))
            wl.append((kh @ qall[:, h].unsqueeze(-1)).squeeze(-1))
        lcat = torch.cat(wl + [net.ZERO_COL.expand(B, 1)], 1) * net.ptr_buy.scale
        ptr_logits = lcat[:, net.PTR_LOGIT_IDX]

        # 4. Move-joker `to` raw logits for every `from` slot: (B, n_jok, n_jok)
        to_query = trunk.unsqueeze(1) + net.move_from_ctx(g_jok)
        q_mv = net.ptr_move_to.q(to_query)
        k_mv = net.ptr_move_to.k(g_jok)
        move_to_logits = (
            torch.matmul(q_mv, k_mv.transpose(-1, -2)) * net.ptr_move_to.scale
        ).reshape(B, int(L.n_jok), int(L.n_jok))

        # 5. Hand-target raw logits for every consumable and pack slot:
        #    tgt_cons_logits: (B, n_cons, MAX_TGT, n_hand + 1)
        #    tgt_pack_logits: (B, MAX_PACK, MAX_TGT, n_hand + 1)
        keys = torch.cat([net.tgt_k(g_hand), net.tgt_stop.expand(B, 1, -1)], dim=1)
        keys_t = keys.transpose(1, 2)  # (B, dk, n_hand + 1)
        step_emb = net.tgt_step_emb(self.tgt_steps)  # (MAX_TGT, d)
        trunk_tgt = net.tgt_ctx(trunk).unsqueeze(1)  # (B, 1, d)

        ctx_cons = trunk_tgt + g_cons  # (B, n_cons, d)
        q_cons = net.tgt_q(ctx_cons.unsqueeze(2) + step_emb.view(1, 1, self.MAX_TGT, -1))
        tgt_cons_logits = (
            torch.matmul(q_cons.reshape(B, L.n_cons * self.MAX_TGT, -1), keys_t).reshape(
                B, L.n_cons, self.MAX_TGT, L.n_hand + 1
            )
            * net.tgt_scale
        )

        ctx_pack = trunk_tgt + g_pack  # (B, MAX_PACK, d)
        q_pack = net.tgt_q(ctx_pack.unsqueeze(2) + step_emb.view(1, 1, self.MAX_TGT, -1))
        tgt_pack_logits = (
            torch.matmul(q_pack.reshape(B, self.MAX_PACK * self.MAX_TGT, -1), keys_t).reshape(
                B, self.MAX_PACK, self.MAX_TGT, L.n_hand + 1
            )
            * net.tgt_scale
        )

        return (
            type_logits,
            play_logits,
            discard_logits,
            ptr_logits,
            move_to_logits,
            tgt_cons_logits,
            tgt_pack_logits,
            value,
        )


def load_fixture(path: Path) -> tuple[dict[str, np.ndarray], dict[str, np.ndarray], dict]:
    with np.load(path, allow_pickle=False) as d:
        obs = {k[2:]: d[k] for k in d.files if k.startswith("o.")}
        mask = {k[2:]: d[k] for k in d.files if k.startswith("m.")}
        pub = json.loads(str(d["public"]))
    return obs, mask, pub


def batch1_torch(d: dict[str, np.ndarray]) -> dict[str, torch.Tensor]:
    return {k: torch.as_tensor(v).unsqueeze(0) for k, v in d.items()}


def batch1_numpy(d: dict[str, np.ndarray]) -> dict[str, np.ndarray]:
    return {k: np.expand_dims(v, 0) for k, v in d.items()}


def export_model(
    wrapper: BalatroCoachOnnxWrapper,
    sample_obs: dict[str, np.ndarray],
    out_path: Path,
    opset: int,
) -> None:
    import onnx

    out_path.parent.mkdir(parents=True, exist_ok=True)
    sample_t = tuple(torch.as_tensor(sample_obs[k]).unsqueeze(0) for k in OBS_KEYS)
    dynamic_axes = {name: {0: "batch"} for name in (*OBS_KEYS, *OUTPUT_NAMES)}

    with torch.no_grad():
        torch.onnx.export(
            wrapper,
            sample_t,
            str(out_path),
            export_params=True,
            opset_version=opset,
            do_constant_folding=True,
            input_names=list(OBS_KEYS),
            output_names=list(OUTPUT_NAMES),
            dynamic_axes=dynamic_axes,
            dynamo=False,
        )

    model = onnx.load(str(out_path))
    onnx.checker.check_model(model)

    size_mb = out_path.stat().st_size / (1024 * 1024)
    sha256 = hashlib.sha256(out_path.read_bytes()).hexdigest()
    print(f"Exported: {out_path} ({size_mb:.2f} MiB, sha256={sha256[:16]}...)")
    print("Inputs:")
    for inp in model.graph.input:
        dims = [d.dim_param or d.dim_value for d in inp.type.tensor_type.shape.dim]
        dtype = onnx.TensorProto.DataType.Name(inp.type.tensor_type.elem_type)
        print(f"  {inp.name}: {dims} {dtype}")
    print("Outputs:")
    for out in model.graph.output:
        dims = [d.dim_param or d.dim_value for d in out.type.tensor_type.shape.dim]
        dtype = onnx.TensorProto.DataType.Name(out.type.tensor_type.elem_type)
        print(f"  {out.name}: {dims} {dtype}")


def _masked_log_softmax(logits: np.ndarray, mask: np.ndarray) -> np.ndarray:
    masked = np.where(mask, logits, -1e30)
    mx = masked.max(axis=-1, keepdims=True)
    ex = np.where(mask, np.exp(masked - mx), 0.0)
    lse = mx + np.log(np.maximum(ex.sum(axis=-1, keepdims=True), 1e-38))
    return np.where(mask, masked - lse, -1e30)


def verify_parity(
    net: nn.Module,
    wrapper: BalatroCoachOnnxWrapper,
    policy_mod,
    onnx_path: Path,
    fixtures_dir: Path,
    tol: float = 1e-4,
) -> None:
    import onnxruntime as ort

    sess = ort.InferenceSession(str(onnx_path), providers=["CPUExecutionProvider"])
    fixtures = sorted(fixtures_dir.glob("*.npz"))
    if not fixtures:
        raise RuntimeError(f"No .npz fixtures found in {fixtures_dir}")

    A_PLAY = policy_mod.A_PLAY
    A_DISCARD = policy_mod.A_DISCARD

    overall_max_diff = 0.0
    total_fixtures = 0
    top1_matches = 0

    for fp in fixtures:
        obs, mask, pub = load_fixture(fp)
        total_fixtures += 1

        # 1. Run ONNX Runtime
        ort_inputs = {k: np.expand_dims(obs[k], 0) for k in OBS_KEYS}
        ort_outs = dict(zip(OUTPUT_NAMES, sess.run(list(OUTPUT_NAMES), ort_inputs)))

        # 2. Run PyTorch wrapper
        pt_inputs = tuple(torch.as_tensor(obs[k]).unsqueeze(0) for k in OBS_KEYS)
        with torch.no_grad():
            pt_outs = dict(
                zip(OUTPUT_NAMES, (t.numpy() for t in wrapper(*pt_inputs)))
            )

        fixture_max_diff = 0.0
        per_head = {}
        for name in OUTPUT_NAMES:
            diff = float(np.max(np.abs(pt_outs[name] - ort_outs[name])))
            per_head[name] = diff
            fixture_max_diff = max(fixture_max_diff, diff)

        # 3. Cross-check against untouched policy._encode + policy._heads_static over all legal Play/Discard
        with torch.no_grad():
            o1, m1 = net._merge_r5(batch1_torch(obs), batch1_torch(mask))
            tokens1, trunk1, _ = net._encode(o1, True, None, True)
            net._pv = None
            pm_t, dm_t = net._subset_masks_static(m1)
            pm = pm_t[0].numpy()
            dm = dm_t[0].numpy()
            tm = (m1["action_type_mask"][0, : net.n_types] & net.MODELED).numpy().copy()
            tm[A_PLAY] &= bool(pm.any())
            tm[A_DISCARD] &= bool(dm.any())

            legal_types: list[int] = []
            legal_subs: list[int] = []
            if bool(tm[A_PLAY]):
                for s in np.flatnonzero(pm).tolist():
                    legal_types.append(A_PLAY)
                    legal_subs.append(int(s))
            if bool(tm[A_DISCARD]):
                for s in np.flatnonzero(dm).tolist():
                    legal_types.append(A_DISCARD)
                    legal_subs.append(int(s))

            N = len(legal_types)
            oN = {k: v.expand((N, *v.shape[1:])) for k, v in o1.items()}
            mN = {k: v.expand((N, *v.shape[1:])) for k, v in m1.items()}
            tokensN = tokens1.expand((N, *tokens1.shape[1:]))
            trunkN = trunk1.expand((N, *trunk1.shape[1:]))
            actions = {
                "a_type": torch.tensor(legal_types, dtype=torch.long),
                "a_sub": torch.tensor(legal_subs, dtype=torch.long),
                "a_ptr": torch.full((N,), -1, dtype=torch.long),
                "a_tgt": torch.full((N, policy_mod.MAX_TGT), -1, dtype=torch.long),
            }
            ref_out = net._heads_static(oN, mN, tokensN, trunkN, actions, True)
            net._pv = None
            pt_logp = ref_out["logp"].numpy()
            pt_val = float(ref_out["value"][0].item())

        # Compute exact joint logp from ONNX raw outputs
        onnx_lsm_type = _masked_log_softmax(ort_outs["type_logits"][0], tm)
        onnx_lsm_play = _masked_log_softmax(ort_outs["play_logits"][0], pm)
        onnx_lsm_disc = _masked_log_softmax(ort_outs["discard_logits"][0], dm)
        onnx_logp = np.array(
            [
                onnx_lsm_type[t] + (onnx_lsm_play[s] if t == A_PLAY else onnx_lsm_disc[s])
                for t, s in zip(legal_types, legal_subs)
            ],
            dtype=np.float32,
        )

        logp_diff = float(np.max(np.abs(pt_logp - onnx_logp)))
        val_diff = abs(pt_val - float(ort_outs["value"][0]))

        pt_best_idx = int(np.argmax(pt_logp))
        onnx_best_idx = int(np.argmax(onnx_logp))
        pt_top1 = (legal_types[pt_best_idx], legal_subs[pt_best_idx])
        onnx_top1 = (legal_types[onnx_best_idx], legal_subs[onnx_best_idx])
        matched = pt_top1 == onnx_top1
        if matched:
            top1_matches += 1

        fixture_max_diff = max(fixture_max_diff, logp_diff, val_diff)
        overall_max_diff = max(overall_max_diff, fixture_max_diff)

        print(
            f"[verify] {fp.name} ({pub.get('state')}, {N} legal play/disc): "
            f"max_abs_diff={fixture_max_diff:.2e} "
            f"(logp={logp_diff:.2e}, type={per_head['type_logits']:.2e}, "
            f"play={per_head['play_logits']:.2e}, disc={per_head['discard_logits']:.2e}, "
            f"ptr={per_head['ptr_logits']:.2e}, move={per_head['move_to_logits']:.2e}, "
            f"tgt_c={per_head['tgt_cons_logits']:.2e}, tgt_p={per_head['tgt_pack_logits']:.2e}, "
            f"val={val_diff:.2e}) "
            f"top1={'MATCH' if matched else 'MISMATCH'} pt={pt_top1} onnx={onnx_top1}"
        )

        if fixture_max_diff >= tol:
            raise AssertionError(
                f"{fp.name}: max abs diff {fixture_max_diff:.3e} >= tolerance {tol:.1e}"
            )
        if not matched:
            raise AssertionError(
                f"{fp.name}: top-1 mismatch pt={pt_top1} vs onnx={onnx_top1}"
            )

    print(
        f"PARITY PASS: {total_fixtures}/{total_fixtures} fixtures, "
        f"top-1 match {top1_matches}/{total_fixtures} (100%), "
        f"overall max_abs_diff={overall_max_diff:.2e} (< {tol:.1e})"
    )


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--weights", type=Path, default=DEFAULT_WEIGHTS)
    ap.add_argument("--out-dir", type=Path, default=DEFAULT_OUT_DIR)
    ap.add_argument("--opset", type=int, default=17)
    ap.add_argument("--balatroai-py", type=Path, default=DEFAULT_BALATROAI_PY)
    ap.add_argument("--fixtures-dir", type=Path, default=DEFAULT_FIXTURES_DIR)
    ap.add_argument("--verify", action="store_true")
    ap.add_argument("--skip-export", action="store_true")
    ap.add_argument("--tol", type=float, default=1e-4)
    args = ap.parse_args()

    sys.path.insert(0, str(args.balatroai_py))
    import evalkit
    import policy as policy_mod

    torch.set_num_threads(1)
    net = evalkit.load_policy(str(args.weights), torch.device("cpu"), 5).eval()
    wrapper = BalatroCoachOnnxWrapper(net, policy_mod).eval()

    out_path = args.out_dir / ONNX_FILENAME
    if not args.skip_export:
        fixtures = sorted(args.fixtures_dir.glob("*.npz"))
        if not fixtures:
            raise RuntimeError(f"No .npz fixtures found in {args.fixtures_dir}")
        sample_obs, _, _ = load_fixture(fixtures[0])
        export_model(wrapper, sample_obs, out_path, args.opset)

    if args.verify:
        verify_parity(net, wrapper, policy_mod, out_path, args.fixtures_dir, tol=args.tol)

    return 0


if __name__ == "__main__":
    raise SystemExit(main())
