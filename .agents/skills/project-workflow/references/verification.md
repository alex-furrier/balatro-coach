# Starter verification card

This card describes only the shipped slice. Replace inputs, expected outputs and owners when implementing the brief. Read [verify-feature](../../verify-feature/SKILL.md) for the read/run/repair lifecycle. Commands run from the repository root.

- Check: `python3 scripts/tasks.py check`
- Build: `cargo build --release --locked`
- Verify: `python3 scripts/verify.py`

Inspect native verifier source before relying on its scope. Its successful exit proves only the routes it actually drives. Missing tools and blocked/unrun interactions remain explicit.

- Build before running the native verifier on a POSIX host with Python 3 PTY/termios support. It rejects `--unknown`, drives `+` then `q` in a real owned PTY and compares terminal attributes before/after.
- The injected `--fail-after-draw` path must exit nonzero and still restore the alternate screen, cursor and terminal state. Inspect both normal and failed teardown observations.
- For manual drive, start `cargo run --locked` in a terminal; inspect counter changes, reset, quit, representative widths, clipping and key discoverability. Unit/headless tests alone do not prove terminal lifecycle.
- Stop only the owned PTY/process group and close both file descriptors. Preserve the user's terminal and unrelated sessions.

For a complex journey, the optional table format in [verify-feature](../../verify-feature/SKILL.md) can make entry points, expected results and witnesses easier to scan. Keep simple checks as prose.

For a subsequent feature or repair, update this card and the map to match actual public routes, expectations and cleanup. Challenge the changed behavior with its original repro or a safe negative control. Distinguish first-run failures from repaired proof; do not erase failures or lower expectations to obtain a pass.
