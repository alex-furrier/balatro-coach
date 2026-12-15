#!/usr/bin/env python3
"""Gold Stake Retail Lockstep Parity Release Gate for balatro-coach.

Drives N retail Balatro Gold Stake / Red Deck runs in lockstep against the Rust
simulator via `watch_play.py` + `replay_cli` inside an isolated temporary HOME
so personal Balatro saves and Mods/.lovelyignore state are never modified.

Enforces strict release-gate thresholds across every seed:
  - 0 chip/scoring diffs between retail Balatro and the Rust simulator
  - 0 Rust-vs-retail state drifts
  - 0 stalls, timeouts, fallbacks, or RPC/action rejections
  - 100% clean terminal outcomes (WON or GAME_OVER)
  - Verified SHA-256 save-data and .lovelyignore restoration after exit

Usage examples:
  # Run 5 default Gold Stake Red Deck seeds against retail Balatro (macOS):
  python3 scripts/gold_parity_gate.py --ckpt /path/to/model.pt

  # Run custom seeds or fewer/more seeds:
  python3 scripts/gold_parity_gate.py --ckpt /path/to/model.pt --seeds COACHE2E,F57VSZ8J,GOLD0001

  # Offline Rust-only dry-run (no retail Balatro launch):
  python3 scripts/gold_parity_gate.py --ckpt /path/to/model.pt --dry-run --count 3

  # Re-audit existing watch_play .jsonl logs without launching Balatro:
  python3 scripts/gold_parity_gate.py --verify-only /path/to/harness/logs/watch
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import shutil
import signal
import socket
import subprocess
import sys
import tempfile
import time
from dataclasses import asdict, dataclass, field
from pathlib import Path
from typing import Iterable

REPO_ROOT = Path(__file__).resolve().parents[1]

DEFAULT_SEEDS: tuple[str, ...] = (
    "COACHE2E",
    "F57VSZ8J",
    "VL18P82N",
    "GOLD0001",
    "GOLD0002",
)

PERSONAL_SAVE_RELPATHS: tuple[str, ...] = (
    "settings.jkr",
    "1/profile.jkr",
    "1/meta.jkr",
    "1/save.jkr",
)


@dataclass
class GateThresholds:
    max_chip_diffs: int = 0
    max_drifts: int = 0
    max_fallbacks: int = 0
    max_rejections: int = 0


@dataclass
class SeedAudit:
    seed: str
    log_path: str
    completed: bool
    end: str
    moves: int
    ante: int
    score: float
    won: bool
    chip_diffs: list[dict] = field(default_factory=list)
    state_drifts: list[dict] = field(default_factory=list)
    fallbacks: list[int] = field(default_factory=list)
    rejections: list[dict] = field(default_factory=list)
    failures: list[str] = field(default_factory=list)

    @property
    def passed(self) -> bool:
        return not self.failures


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def snapshot_personal_state(real_balatro_dir: Path) -> dict:
    saves: dict[str, str | None] = {}
    for rel in PERSONAL_SAVE_RELPATHS:
        p = real_balatro_dir / rel
        saves[rel] = sha256_file(p) if p.is_file() else None

    mods_dir = real_balatro_dir / "Mods"
    markers: dict[str, str] = {}
    if mods_dir.is_dir():
        for m in sorted(mods_dir.rglob(".lovelyignore")):
            rel = str(m.relative_to(mods_dir))
            markers[rel] = sha256_file(m) if m.is_file() else "<non-file>"

    return {"saves": saves, "lovelyignore": markers}


def verify_personal_state(real_balatro_dir: Path, before: dict) -> list[str]:
    after = snapshot_personal_state(real_balatro_dir)
    problems: list[str] = []
    if after["saves"] != before["saves"]:
        for rel in PERSONAL_SAVE_RELPATHS:
            if after["saves"].get(rel) != before["saves"].get(rel):
                problems.append(
                    f"personal save changed: {rel} ({before['saves'].get(rel)} -> {after['saves'].get(rel)})"
                )
    if after["lovelyignore"] != before["lovelyignore"]:
        problems.append(
            f".lovelyignore inventory changed: before={sorted(before['lovelyignore'])} after={sorted(after['lovelyignore'])}"
        )
    return problems


def _extract_state_diffs(rec: dict) -> list:
    diffs: list = []
    for key in ("start_diffs", "diffs", "chips_readback"):
        val = rec.get(key)
        if val:
            diffs.extend(val if isinstance(val, list) else [val])
    return diffs


def audit_watch_jsonl(
    log_path: Path,
    *,
    expected_seed: str | None = None,
    expected_stake: str = "GOLD",
    expected_deck: str = "RED",
    require_retail: bool = True,
    thresholds: GateThresholds | None = None,
) -> SeedAudit:
    """Audit a single watch_play.py JSONL trace against release-gate rules."""
    thresholds = thresholds or GateThresholds()
    records: list[dict] = []
    with log_path.open("r", encoding="utf-8") as f:
        for line in f:
            line = line.strip()
            if line:
                records.append(json.loads(line))

    if not records:
        return SeedAudit(
            seed=expected_seed or "UNKNOWN",
            log_path=str(log_path),
            completed=False,
            end="empty",
            moves=0,
            ante=0,
            score=0.0,
            won=False,
            failures=["watch trace is empty"],
        )

    first_real = next((r["real"] for r in records if isinstance(r.get("real"), dict)), None)
    seed = expected_seed or (first_real.get("seed") if first_real else "UNKNOWN") or "UNKNOWN"

    failures: list[str] = []
    if require_retail and first_real is None:
        failures.append("trace has no retail Balatro snapshots (dry-run only)")

    identity = {"seed": seed, "stake": expected_stake, "deck": expected_deck}
    comparisons = 0

    chip_diffs: list[dict] = []
    state_drifts: list[dict] = []
    fallbacks: list[int] = []
    rejections: list[dict] = []
    moves = 0

    for rec in records:
        move_no = int(rec.get("move", 0))
        if rec.get("executed"):
            moves += 1
        if rec.get("real_error"):
            rejections.append({"move": move_no, "error": rec["real_error"]})
        if rec.get("fallback"):
            fallbacks.append(move_no)

        diffs = _extract_state_diffs(rec)
        if diffs:
            state_drifts.append({"move": move_no, "diffs": diffs})

        real_gs = rec.get("real")
        eng_gs = rec.get("engine")
        if not any(key in rec for key in ("real", "engine", "executed")):
            if "end" in rec or "move" not in rec:
                continue  # Summaries and metadata carry no snapshots.
        for snapshot in (real_gs, eng_gs):
            if not require_retail or not isinstance(snapshot, dict):
                continue
            for key, expected in identity.items():
                if (snapshot is first_real or key in snapshot) and snapshot.get(key) != expected:
                    failures.append(f"move {move_no}: {key} mismatch: expected {expected}, got {snapshot.get(key)}")
        if not isinstance(real_gs, dict) or not isinstance(eng_gs, dict):
            if require_retail:
                side = "real" if not isinstance(real_gs, dict) else "engine"
                failures.append(f"move {move_no}: missing {side}")
            continue
        round_state = real_gs.get("round")
        r_chips = round_state.get("chips") if isinstance(round_state, dict) else None
        e_chips = eng_gs.get("chips")
        if r_chips is None or e_chips is None:
            if require_retail:
                field = "real.round.chips" if r_chips is None else "engine.chips"
                failures.append(f"move {move_no}: missing {field}")
            continue
        comparisons += 1
        if r_chips != e_chips:
            chip_diffs.append({"move": move_no, "real": r_chips, "engine": e_chips})

    if require_retail and not comparisons:
        failures.append("no chip comparisons")
    if require_retail and not moves:
        failures.append("no executed moves")

    last = records[-1]
    end = str(last.get("end", "incomplete"))
    if last.get("drifts"):
        if not state_drifts:
            state_drifts.append({"move": int(last.get("move", moves)), "diffs": [f"summary drifts={last['drifts']}"]})

    last_real = next((r["real"] for r in reversed(records) if isinstance(r.get("real"), dict)), None)
    last_eng = next((r["engine"] for r in reversed(records) if isinstance(r.get("engine"), dict)), None)

    ante = 0
    score = 0.0
    won = False
    if last_real is not None:
        ante = int(last_real.get("ante_num") or 0)
        last_round = last_real.get("round")
        if isinstance(last_round, dict):
            score = float(last_round.get("chips") or 0.0)
        # Vanilla Balatro sets won=true before the losing Ante 8 boss branch
        # (functions/state_events.lua:110-115); normalize GAME_OVER as a loss.
        won = bool(last_real.get("won")) and last_real.get("state") != "GAME_OVER"
    elif last_eng is not None:
        ante = int(last_eng.get("ante") or 0)
        score = float(last_eng.get("chips") or 0.0)
        won = bool(last_eng.get("won")) and end == "WON"

    completed = end in ("lost", "WON")
    if not completed:
        failures.append(f"run did not reach terminal outcome (end={end!r})")
    if len(chip_diffs) > thresholds.max_chip_diffs:
        failures.append(f"chip_diffs={len(chip_diffs)} exceeds max {thresholds.max_chip_diffs}")
    if len(state_drifts) > thresholds.max_drifts:
        failures.append(f"state_drifts={len(state_drifts)} exceeds max {thresholds.max_drifts}")
    if len(fallbacks) > thresholds.max_fallbacks:
        failures.append(f"fallbacks={len(fallbacks)} exceeds max {thresholds.max_fallbacks}")
    if len(rejections) > thresholds.max_rejections:
        failures.append(f"rejections={len(rejections)} exceeds max {thresholds.max_rejections}")

    return SeedAudit(
        seed=seed,
        log_path=str(log_path),
        completed=completed,
        end=end,
        moves=moves,
        ante=ante,
        score=score,
        won=won,
        chip_diffs=chip_diffs,
        state_drifts=state_drifts,
        fallbacks=fallbacks,
        rejections=rejections,
        failures=failures,
    )


def _port_is_free(host: str, port: int) -> bool:
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
        try:
            s.bind((host, port))
            return True
        except OSError:
            return False


def _love_processes_running() -> list[str]:
    res = subprocess.run(["pgrep", "-x", "love"], capture_output=True, text=True, check=False)
    return [line.strip() for line in res.stdout.splitlines() if line.strip()]


def _prepare_isolated_home(
    tmp_home: Path,
    real_balatro_dir: Path,
    profile_home: Path | None,
) -> Path:
    """Create an isolated HOME with smods + Balatrobot enabled and BalatroCoach excluded.

    Never mutates real Mods/ or real .lovelyignore files: Balatrobot is linked
    entry-by-entry into the isolated HOME with .lovelyignore omitted.
    """
    iso_balatro = tmp_home / "Library" / "Application Support" / "Balatro"
    iso_mods = iso_balatro / "Mods"
    iso_mods.mkdir(parents=True, exist_ok=True)
    (tmp_home / ".config").mkdir(parents=True, exist_ok=True)
    (tmp_home / ".local" / "share").mkdir(parents=True, exist_ok=True)

    real_mods = real_balatro_dir / "Mods"
    smods_src = real_mods / "smods"
    bot_src = real_mods / "Balatrobot"
    if not smods_src.is_dir():
        raise FileNotFoundError(f"Steamodded not found: {smods_src}")
    if not bot_src.is_dir():
        raise FileNotFoundError(f"Balatrobot not found: {bot_src}")

    (iso_mods / "smods").symlink_to(smods_src)
    iso_bot = iso_mods / "Balatrobot"
    iso_bot.mkdir(parents=True, exist_ok=True)
    for entry in bot_src.iterdir():
        if entry.name == ".lovelyignore":
            continue
        (iso_bot / entry.name).symlink_to(entry)

    # Optional pre-bootstrapped full-unlocks profile (e.g. from evidence/real-game-parity/home)
    if profile_home is not None:
        src_balatro = profile_home / "Library" / "Application Support" / "Balatro"
        if not src_balatro.is_dir():
            src_balatro = profile_home
        for rel in ("settings.jkr", "1"):
            src = src_balatro / rel
            if src.is_dir():
                shutil.copytree(src, iso_balatro / rel, dirs_exist_ok=True)
            elif src.is_file():
                shutil.copy2(src, iso_balatro / rel)

    return iso_balatro


def _resolve_default_harness_root() -> Path | None:
    env_root = os.environ.get("BALATRO_HARNESS_ROOT")
    if env_root:
        return Path(env_root).expanduser()
    candidates = (
        Path.home() / "Documents" / "Codex" / "2026-11-27" / "task" / "Forkei-coach",
        Path.home() / "Documents" / "Codex" / "2026-11-27" / "task" / "Forkei-BalatroAI",
    )
    for c in candidates:
        if (c / "harness" / "watch_play.py").is_file():
            return c
    return None


def _resolve_python_bin(harness_root: Path, explicit: str | None) -> str:
    if explicit:
        return explicit
    for cand in (
        harness_root / ".venv" / "bin" / "python",
        harness_root.parent / "Forkei-BalatroAI" / ".venv" / "bin" / "python",
    ):
        if cand.is_file():
            return str(cand)
    return sys.executable


def _resolve_lovely_dylib(real_balatro_dir: Path) -> Path:
    env_val = os.environ.get("LOVELY_DYLIB")
    if env_val:
        return Path(env_val).expanduser()
    candidates = (
        real_balatro_dir / "CoachRuntime" / "v0.10.0" / "liblovely.dylib",
        Path.home()
        / "Library"
        / "Application Support"
        / "Steam"
        / "steamapps"
        / "common"
        / "Balatro"
        / "liblovely.dylib",
    )
    for c in candidates:
        if c.is_file():
            return c
    return candidates[0]


def _extract_watch_log_path(output: str, harness_root: Path) -> Path | None:
    for line in reversed(output.splitlines()):
        if "log:" in line:
            tail = line.split("log:", 1)[1].strip()
            p = Path(tail)
            if not p.is_absolute():
                p = harness_root / p
            if p.is_file():
                return p
    return None


def _print_summary(audits: Iterable[SeedAudit], dry_run: bool) -> None:
    mode = "DRY-RUN" if dry_run else "RETAIL LOCKSTEP"
    print(f"\n=== Gold Stake Parity Release Gate ({mode}) ===")
    print(f"{'Seed':<10} {'Status':<6} {'End':<10} {'Moves':>5} {'Ante':>4} {'ChipDiff':>8} {'Drifts':>6} {'Fallb':>5} {'Rej':>4}")
    print("-" * 68)
    for a in audits:
        status = "PASS" if a.passed else "FAIL"
        print(
            f"{a.seed:<10} {status:<6} {a.end:<10} {a.moves:>5} {a.ante:>4} "
            f"{len(a.chip_diffs):>8} {len(a.state_drifts):>6} {len(a.fallbacks):>5} {len(a.rejections):>4}"
        )
        for reason in a.failures:
            print(f"  FAIL [{a.seed}]: {reason}")


def parse_args(argv: list[str] | None = None) -> argparse.Namespace:
    p = argparse.ArgumentParser(
        description="Gold Stake Retail Lockstep Parity Release Gate for balatro-coach."
    )
    p.add_argument(
        "--seeds",
        default=os.environ.get("BALATRO_PARITY_SEEDS", ",".join(DEFAULT_SEEDS)),
        help="Comma-separated seed list (default: COACHE2E,F57VSZ8J,VL18P82N,GOLD0001,GOLD0002).",
    )
    p.add_argument(
        "--count",
        type=int,
        default=None,
        help="Optional cap on number of seeds from --seeds to run.",
    )
    p.add_argument(
        "--ckpt",
        default=os.environ.get("BALATRO_PARITY_CKPT"),
        help="Path to policy checkpoint (.pt) for watch_play.py.",
    )
    p.add_argument(
        "--harness-root",
        default=None,
        help="Path to Forkei-coach / BalatroAI repo containing harness/watch_play.py.",
    )
    p.add_argument(
        "--python",
        dest="python_bin",
        default=os.environ.get("BALATRO_PARITY_PYTHON"),
        help="Python interpreter with torch/balatro_env installed.",
    )
    p.add_argument(
        "--replay-cli",
        default=os.environ.get("REPLAY_CLI"),
        help="Path to compiled replay_cli binary (optional; watch_play auto-discovers).",
    )
    p.add_argument(
        "--profile-home",
        default=os.environ.get("BALATRO_PARITY_PROFILE_HOME"),
        help="Optional pre-bootstrapped full-unlocks profile directory to copy into isolated HOME.",
    )
    p.add_argument(
        "--port",
        type=int,
        default=int(os.environ.get("BALATROBOT_PORT", "12346")),
        help="Localhost TCP port for isolated Balatrobot JSON-RPC (default: 12346).",
    )
    p.add_argument(
        "--timeout",
        type=int,
        default=600,
        help="Per-seed timeout in seconds (default: 600).",
    )
    p.add_argument(
        "--dry-run",
        action="store_true",
        help="Run watch_play.py in offline --dry-run mode (no retail Balatro launch).",
    )
    p.add_argument(
        "--verify-only",
        default=None,
        help="Audit an existing watch .jsonl file or directory of .jsonl files without running games.",
    )
    p.add_argument("--max-chip-diffs", type=int, default=0)
    p.add_argument("--max-drifts", type=int, default=0)
    p.add_argument("--max-fallbacks", type=int, default=0)
    p.add_argument("--max-rejections", type=int, default=0)
    p.add_argument("--keep-tmp", action="store_true", help="Preserve isolated temporary HOME on exit.")
    p.add_argument("--json-out", default=None, help="Optional path to write JSON gate report.")
    return p.parse_args(argv)


def main(argv: list[str] | None = None) -> int:
    args = parse_args(argv)
    thresholds = GateThresholds(
        max_chip_diffs=args.max_chip_diffs,
        max_drifts=args.max_drifts,
        max_fallbacks=args.max_fallbacks,
        max_rejections=args.max_rejections,
    )

    if args.verify_only:
        target = Path(args.verify_only).expanduser()
        if target.is_file():
            files = [target]
        elif target.is_dir():
            files = sorted(target.glob("*.jsonl"))
        else:
            print(f"[gold-parity-gate] ERROR: --verify-only path not found: {target}", file=sys.stderr)
            return 2
        if not files:
            print(f"[gold-parity-gate] ERROR: no .jsonl files found under {target}", file=sys.stderr)
            return 2
        audits = [
            audit_watch_jsonl(f, require_retail=not args.dry_run, thresholds=thresholds)
            for f in files
        ]
        _print_summary(audits, dry_run=args.dry_run)
        passed = all(a.passed for a in audits)
        if args.json_out:
            Path(args.json_out).write_text(
                json.dumps({"passed": passed, "seeds": [asdict(a) for a in audits]}, indent=2),
                encoding="utf-8",
            )
        return 0 if passed else 1

    seeds = [s.strip() for s in args.seeds.split(",") if s.strip()]
    if args.count is not None:
        seeds = seeds[: args.count]
    if not seeds:
        print("[gold-parity-gate] ERROR: no seeds specified.", file=sys.stderr)
        return 2

    if not args.ckpt:
        print("[gold-parity-gate] ERROR: --ckpt (or BALATRO_PARITY_CKPT) is required.", file=sys.stderr)
        return 2
    ckpt_path = Path(args.ckpt).expanduser().resolve()
    if not ckpt_path.is_file():
        print(f"[gold-parity-gate] ERROR: checkpoint not found: {ckpt_path}", file=sys.stderr)
        return 2

    harness_root = Path(args.harness_root).expanduser().resolve() if args.harness_root else _resolve_default_harness_root()
    if harness_root is None or not (harness_root / "harness" / "watch_play.py").is_file():
        print(
            "[gold-parity-gate] ERROR: watch_play.py not found; pass --harness-root or set BALATRO_HARNESS_ROOT.",
            file=sys.stderr,
        )
        return 2

    python_bin = _resolve_python_bin(harness_root, args.python_bin)
    real_balatro_dir = Path.home() / "Library" / "Application Support" / "Balatro"

    before_state: dict | None = None
    tmp_home: Path | None = None
    love_proc: subprocess.Popen | None = None

    def _handle_sig(_signum, _frame):
        raise KeyboardInterrupt

    signal.signal(signal.SIGTERM, _handle_sig)
    signal.signal(signal.SIGHUP, _handle_sig)

    audits: list[SeedAudit] = []
    cleanup_problems: list[str] = []

    try:
        if not args.dry_run:
            if sys.platform != "darwin":
                print("[gold-parity-gate] ERROR: live retail launch currently requires macOS.", file=sys.stderr)
                return 2
            love_bin = Path(
                os.environ.get(
                    "BALATRO_LOVE_BIN",
                    str(
                        Path.home()
                        / "Library"
                        / "Application Support"
                        / "Steam"
                        / "steamapps"
                        / "common"
                        / "Balatro"
                        / "Balatro.app"
                        / "Contents"
                        / "MacOS"
                        / "love"
                    ),
                )
            )
            lovely_dylib = _resolve_lovely_dylib(real_balatro_dir)
            if not love_bin.is_file():
                print(f"[gold-parity-gate] ERROR: Balatro binary not found: {love_bin}", file=sys.stderr)
                return 2
            if not lovely_dylib.is_file():
                print(f"[gold-parity-gate] ERROR: liblovely.dylib not found: {lovely_dylib}", file=sys.stderr)
                return 2
            if _love_processes_running():
                print("[gold-parity-gate] ERROR: Balatro (love) is already running; close it first.", file=sys.stderr)
                return 2
            if not _port_is_free("127.0.0.1", args.port):
                print(f"[gold-parity-gate] ERROR: 127.0.0.1:{args.port} is already in use.", file=sys.stderr)
                return 2

            before_state = snapshot_personal_state(real_balatro_dir)
            tmp_home = Path(tempfile.mkdtemp(prefix="balatro-gold-parity-"))
            profile_home = Path(args.profile_home).expanduser() if args.profile_home else None
            iso_balatro = _prepare_isolated_home(tmp_home, real_balatro_dir, profile_home)

            love_env = {
                **os.environ,
                "HOME": str(tmp_home),
                "CFFIXED_USER_HOME": str(tmp_home),
                "XDG_DATA_HOME": str(tmp_home / ".local" / "share"),
                "XDG_CONFIG_HOME": str(tmp_home / ".config"),
                "DYLD_INSERT_LIBRARIES": str(lovely_dylib),
                "BALATROBOT_HOST": "127.0.0.1",
                "BALATROBOT_PORT": str(args.port),
                "BALATROBOT_GAMESPEED": "8",
                "BALATROBOT_AUDIO": "0",
                "BALATROBOT_RENDER_ON_API": "1",
                "BALATROBOT_FAST": "1",
            }
            retail_stdout = (tmp_home / "retail.log").open("w", encoding="utf-8")
            launch_ts = time.time()
            love_proc = subprocess.Popen(
                ["/usr/bin/arch", "-arm64", str(love_bin)],
                cwd=tmp_home,
                env=love_env,
                stdout=retail_stdout,
                stderr=subprocess.STDOUT,
                start_new_session=True,
            )
            print(f"[gold-parity-gate] Launched isolated retail Balatro (PID {love_proc.pid}, HOME={tmp_home})")

            ready = False
            for _ in range(60):
                time.sleep(0.5)
                if love_proc.poll() is not None:
                    raise RuntimeError(f"isolated Balatro exited early with code {love_proc.returncode}")
                lsof = subprocess.run(
                    ["lsof", "-anP", "-p", str(love_proc.pid), "-iTCP:" + str(args.port), "-sTCP:LISTEN"],
                    capture_output=True,
                    text=True,
                    check=False,
                )
                if f"127.0.0.1:{args.port}" in lsof.stdout:
                    ready = True
                    break
            if not ready:
                raise RuntimeError(f"owned Balatro PID {love_proc.pid} did not bind 127.0.0.1:{args.port}")

            lovely_logs = list((iso_balatro / "Mods" / "lovely" / "log").glob("*.log"))
            if not any(f.stat().st_mtime >= launch_ts - 1.0 for f in lovely_logs):
                print("[gold-parity-gate] WARNING: no fresh isolated Lovely log detected", file=sys.stderr)
            time.sleep(2.0)

        watch_env = {
            **os.environ,
            "RAYON_NUM_THREADS": "1",
            "OMP_NUM_THREADS": "1",
            "OPENBLAS_NUM_THREADS": "1",
            "VECLIB_MAXIMUM_THREADS": "1",
            "PYTHONDONTWRITEBYTECODE": "1",
            "BALATROBOT_PORT": str(args.port),
        }
        if args.replay_cli:
            watch_env["REPLAY_CLI"] = str(Path(args.replay_cli).expanduser().resolve())

        for seed in seeds:
            cmd = [
                python_bin,
                "-Bu",
                str(harness_root / "harness" / "watch_play.py"),
                "--auto-only",
                "--no-amp",
                "--threads",
                "1",
                "--autoplay-delay",
                "0.08",
                "--ckpt",
                str(ckpt_path),
                "--deck",
                "RED",
                "--stake",
                "GOLD",
                "--seed",
                seed,
            ]
            if args.dry_run:
                cmd.append("--dry-run")

            print(f"[gold-parity-gate] Running seed {seed} ({'dry-run' if args.dry_run else 'retail'})...")
            try:
                res = subprocess.run(
                    cmd,
                    cwd=harness_root,
                    env=watch_env,
                    capture_output=True,
                    text=True,
                    timeout=args.timeout,
                    check=False,
                )
            except subprocess.TimeoutExpired:
                audits.append(
                    SeedAudit(
                        seed=seed,
                        log_path="",
                        completed=False,
                        end="timeout",
                        moves=0,
                        ante=0,
                        score=0.0,
                        won=False,
                        failures=[f"timed out after {args.timeout}s"],
                    )
                )
                continue

            combined = (res.stdout or "") + "\n" + (res.stderr or "")
            log_path = _extract_watch_log_path(combined, harness_root)
            if log_path is None:
                audits.append(
                    SeedAudit(
                        seed=seed,
                        log_path="",
                        completed=False,
                        end="no_log",
                        moves=0,
                        ante=0,
                        score=0.0,
                        won=False,
                        failures=[f"watch_play exited {res.returncode} without producing a watch log"],
                    )
                )
                continue

            audit = audit_watch_jsonl(
                log_path,
                expected_seed=seed,
                expected_stake="GOLD",
                expected_deck="RED",
                require_retail=not args.dry_run,
                thresholds=thresholds,
            )
            if res.returncode != 0:
                audit.failures.append(f"watch_play exited with non-zero code {res.returncode}")
            audits.append(audit)

    finally:
        if love_proc is not None and love_proc.poll() is None:
            love_proc.terminate()
            try:
                love_proc.wait(timeout=5)
            except subprocess.TimeoutExpired:
                love_proc.kill()
                love_proc.wait(timeout=5)
        if tmp_home is not None:
            if args.keep_tmp:
                print(f"[gold-parity-gate] Preserved isolated HOME: {tmp_home}")
            else:
                shutil.rmtree(tmp_home, ignore_errors=True)
        if before_state is not None:
            cleanup_problems.extend(verify_personal_state(real_balatro_dir, before_state))
            if _love_processes_running():
                cleanup_problems.append("stray love process still running after cleanup")
            if not _port_is_free("127.0.0.1", args.port):
                cleanup_problems.append(f"port 127.0.0.1:{args.port} still bound after cleanup")

    _print_summary(audits, dry_run=args.dry_run)
    for prob in cleanup_problems:
        print(f"[gold-parity-gate] CLEANUP FAIL: {prob}", file=sys.stderr)

    passed = bool(audits) and all(a.passed for a in audits) and not cleanup_problems
    if args.json_out:
        Path(args.json_out).write_text(
            json.dumps(
                {
                    "passed": passed,
                    "dry_run": args.dry_run,
                    "cleanup_problems": cleanup_problems,
                    "seeds": [asdict(a) for a in audits],
                },
                indent=2,
            ),
            encoding="utf-8",
        )
    if passed:
        print(f"[gold-parity-gate] PASS: {len(audits)}/{len(audits)} seeds passed with 0 drifts, 0 chip diffs, 0 fallbacks.")
        return 0
    print("[gold-parity-gate] FAIL: release gate did not pass.", file=sys.stderr)
    return 1


if __name__ == "__main__":
    raise SystemExit(main())
