# balatro-coach

Standalone AI coach for Balatro powered by SP320M ONNX and Steamodded

A working `rust` / `tui` foundation. Replace the greeting example with one useful project slice. This source checkout is not a registry publication.

## First result


Requires Python 3.11+ for local workflow checks. Use the Rust toolchain with Cargo, rustfmt and Clippy; dependencies are locked. Setup may fetch declared package dependencies; it does not create credentials or install global tooling.

```sh
cargo fetch --locked
python3 scripts/tasks.py check
cargo run --locked
cargo build --release --locked
```

The TUI displays a counter. Press `+`/`-` to change it, `r` to reset and `q` to quit. The pure state/update core is separate from the terminal adapter. The public `--help` command exposes key/argument discovery; it does not establish terminal behavior. Actual PTY verification exercises keys, normal/error exit and terminal restoration.

## Verify and change

```sh
python3 scripts/verify.py
```

Read the [feature map and procedure](.agents/skills/project-workflow/SKILL.md) and its [verification card](.agents/skills/project-workflow/references/verification.md). Browser proof uses an existing Chromium executable (`REPO_FOUNDATION_CHROME`) and existing Playwright/Core (`REPO_FOUNDATION_PLAYWRIGHT_MODULE` when not locally resolvable). No browser is downloaded. Missing browser, host or optional writing checker is an explicit unrun prerequisite, not a pass.

[AGENTS.md](AGENTS.md) routes local skills; [SPEC.md](SPEC.md) owns behavior, [PLAN.md](PLAN.md) current work and [architecture](docs/architecture.md) lasting decisions. Keep native checks and CI on the same command owner. Keep credentials, environments and raw run output out of Git. Do not use production data for a demo.
