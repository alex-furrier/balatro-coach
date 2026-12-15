# Balatro Coach behavior

The [mod](mod/BalatroCoach/main.lua) requests advice for a public game snapshot. Advice belongs to that snapshot. The HUD presents recommendations, and [autoplay](mod/BalatroCoach/exec.lua) checks available actions before execution. A stale or disabled control is not permission to act.

For `ROUND_EVAL`, the [helper](src/main.rs) in `--once` mode and the [native API](src/ffi.rs) return `status: ok` with `top_move.kind: cash_out` without running the policy. Other decisions require weights. If observation building or advice fails, the [hint](src/hint.rs) reports `unsupported` rather than inventing a move.

The simulator and retail game are distinct. A completed simulation does not establish retail parity. The [release checklist](docs/release-checklist.md) defines the required comparisons and isolation rules.
