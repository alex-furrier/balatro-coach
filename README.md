# balatro-coach

Standalone local AI strategy coach for **Balatro**, powered by the **SP320M** ONNX policy network and a **Steamodded** in-game HUD mod. Runs 100% locally with no Python runtime or network calls required during play.

## Features

- **4-Phase Coaching + Cash Out**: Real-time top-K move recommendations with plain-English explanations across **Playing** (play/discard), **Shop** (buy, voucher, pack, reroll, next round), **Blind Select** (select/skip/reroll boss), **Pack Selection**, and **Round Eval** (Cash Out).
- **1-Click `Do Move (E)`**: Execute the coach's top recommendation safely with a single click or keypress.
- **Autoplay with Speed Toggle**: Let the coach play hands and menus automatically with an in-HUD speed toggle.
- **3 Balatro-Native Themes**: Cycle themes anytime to match Balatro's arcade palette.
- **Hotkeys**:
  - `C` (or `F7`): Show / hide the coach HUD
  - `E` (or `F8`): **Do Move** (execute top recommendation)
  - `Tab` (or `F9`): Toggle compact / detailed reasoning
  - `T` (or `F10`): Cycle UI theme
  - `H`: Toggle hotkey help

## Model Weights (`balatro-coach-SP320M.onnx`)

The ONNX policy weights are distributed separately from the OS binary archives due to file size:

1. Download `balatro-coach-SP320M.onnx` from the matching GitHub Release.
2. Place it in the same folder as `balatro-coach-helper` (or set the `BALATRO_COACH_WEIGHTS=/path/to/balatro-coach-SP320M.onnx` environment variable).

## Quick Start

Install [Steamodded](https://github.com/Steamodded/smods), download your platform archive plus `balatro-coach-SP320M.onnx`, and copy `mod/BalatroCoach/` into Balatro's `Mods/` directory.

### macOS (Apple Silicon)

1. Extract `balatro-coach-<tag>-aarch64-apple-darwin.tar.gz` and place `balatro-coach-SP320M.onnx` in the extracted folder.
2. Copy `mod/BalatroCoach` to `~/Library/Application Support/Balatro/Mods/BalatroCoach`.
3. Start the helper before or alongside Balatro:
   ```sh
   ./launch_macos.sh
   ```
   (Targets `~/Library/Application Support/Balatro/BalatroCoach` automatically.)

### Windows

1. Extract `balatro-coach-<tag>-x86_64-pc-windows-msvc.zip` and place `balatro-coach-SP320M.onnx` in the extracted folder.
2. Copy `mod\BalatroCoach` to `%APPDATA%\Balatro\Mods\BalatroCoach`.
3. Start the helper in PowerShell:
   ```powershell
   .\launch_windows.ps1
   ```
   (Targets `%APPDATA%\Balatro\BalatroCoach` automatically.)

### Linux & Steam Deck (Proton)

1. Extract `balatro-coach-<tag>-x86_64-unknown-linux-gnu.tar.gz` and place `balatro-coach-SP320M.onnx` in the extracted folder.
2. Copy `mod/BalatroCoach` into your Balatro `Mods/` folder:
   - **Steam Deck / Proton**: `~/.local/share/Steam/steamapps/compatdata/2379780/pfx/drive_c/users/steamuser/AppData/Roaming/Balatro/Mods/BalatroCoach`
   - **Native Linux (LÖVE)**: `~/.local/share/love/Balatro/Mods/BalatroCoach`
3. Start the helper (auto-detects Steam Deck / Proton `compatdata/2379780` or native Linux):
   ```sh
   ./launch_linux_steamdeck.sh
   ```

## Building & Verifying from Source

Requires Rust 1.88+ and Python 3.11+ (plus `luajit` for the Lua mod test suites):

```sh
cargo fetch --locked
CARGO_BUILD_JOBS=2 python3 scripts/tasks.py check
CARGO_BUILD_JOBS=2 cargo build --release --locked
python3 scripts/verify.py
```

Run the Lua mod suites directly:

```sh
luajit tests/lua/test_public.lua
luajit tests/lua/test_view.lua
luajit tests/lua/test_exec.lua
```

## Project Docs

- [AGENTS.md](AGENTS.md) — repository commands and local workflow skills
- [SPEC.md](SPEC.md) — behavior contract
- [PLAN.md](PLAN.md) — current work and proof notes
- [LICENSE](LICENSE) & [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) — licensing and third-party notices

## Attribution & License

Licensed under the [MIT License](LICENSE).

This project builds on [Forkei/BalatroAI](https://github.com/Forkei/BalatroAI) (`Copyright (c) 2026 BalatroAI contributors`, MIT License) for the Rust `balatro-engine` simulation, observation/mask layout, and the pretrained `SP320M` policy network. See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) for the full notice.
