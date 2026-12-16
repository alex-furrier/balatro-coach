# Release Checklist

Every Coach mod or policy-model release must pass all four gates below before tagging or publishing to GitHub Releases / Thunderstore.

A tag push does not publish. After all four checks pass, dispatch [Release](../.github/workflows/release.yml) on the verified `v*` tag with `checklist_passed=true`. The workflow reruns [CI](../.github/workflows/ci.yml) and tests the staged Linux library with the verified weights before publication.

## 1. Static, Rust, and Lua Verification

Run from the repository root:

```sh
python3 scripts/tasks.py check
cargo build --release --locked
python3 scripts/verify.py
luajit tests/lua/test_native.lua
luajit tests/lua/test_ffi.lua
```

## 2. Offline Strength Regression Gate

Run against the candidate ONNX file. Supply `--model` or set `BALATRO_COACH_MODEL`:

```sh
python3 scripts/tasks.py bench-gate --model /path/to/candidate.onnx
```

The [preset](../scripts/tasks.py) requires at least 28 wins in 32 White games and no execution errors, abstentions, or capped runs across both stakes. The [benchmark](../examples/bench_strength.rs) reports 64 Gold games. Gold win rate is observational unless you pass `--min-gold-wr` with a floor.

## 3. Live Coach HUD Autoplay E2E (Isolated Profile)

Verifies the real Steamodded HUD mod, native FFI library, and autoplay loop against retail Balatro on macOS without touching personal saves:

```sh
sh scripts/e2e_balatro_autoplay.sh --full-suite
```

## 4. Gold Stake Retail Lockstep Parity Release Gate

Verifies end-to-end simulator and policy fidelity on **retail Balatro** (Gold Stake, Red Deck) by running `N` full seeds (default 5: `COACHE2E`, `F57VSZ8J`, `VL18P82N`, `GOLD0001`, `GOLD0002`) in lockstep between retail Balatro (via isolated Balatrobot) and the Rust simulator (`replay_cli` + `watch_play.py`):

```sh
BALATRO_PARITY_CKPT=/path/to/model.pt python3 scripts/tasks.py gold-parity-gate
```

Or invoke directly with explicit flags:

```sh
python3 scripts/gold_parity_gate.py \
  --ckpt /path/to/model.pt \
  --profile-home /path/to/full-unlocks-profile \
  --seeds COACHE2E,F57VSZ8J,VL18P82N,GOLD0001,GOLD0002
```

### Mandatory Pass Criteria

- **Completion:** Every seed reaches a clean terminal outcome (`WON` or `lost`), with **0 stalls or timeouts**.
- **Scoring parity:** **0 chip/scoring diffs** (`real.round.chips == engine.chips` across every snapshot).
- **State parity:** **0 Rust-vs-retail state drifts** (`start_diffs`, `diffs`, and `chips_readback` all empty).
- **Execution hygiene:** **0 fallbacks** and **0 RPC/action rejections**.
- **Isolation & cleanup:** Runs inside a disposable isolated `HOME` (with `BalatroCoach` excluded and `Balatrobot` linked without touching real `Mods/.lovelyignore`), stops only the owned `love` process, and verifies pre/post SHA-256 hashes of personal Balatro saves (`settings.jkr`, `1/profile.jkr`, `1/meta.jkr`, `1/save.jkr`), `.lovelyignore` inventory, and port `127.0.0.1:12346` availability.

### Offline Dry-Run & Trace Re-Audit

- **Offline dry-run (no retail Balatro launch):**
  ```sh
  python3 scripts/gold_parity_gate.py --ckpt /path/to/model.pt --dry-run --count 3
  ```
- **Re-audit saved watch `.jsonl` traces:**
  ```sh
  python3 scripts/gold_parity_gate.py --verify-only /path/to/harness/logs/watch
  ```

### Notes

- `GOLD0001` is included in the default seed list as the regression seed for the `RoundEval` defeated-Plant consumable refresh bug (using Mercury before Cash Out must not re-debuff face cards).
- Vanilla Balatro sets `won = true` before the losing Ante 8 boss branch (`functions/state_events.lua:110-115`); the gate normalizes `state == "GAME_OVER"` as a loss.
- Steamodded's `Ramen` floating-point multiplication order can differ by 1 chip from vanilla Lua/Rust at rare fractional values; any chip diff fails the default strict gate (`--max-chip-diffs 0`) so it is explicitly audited before release.
