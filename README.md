# balatro-coach

Standalone local AI strategy coach for **Balatro**, powered by the **SP320M** ONNX policy network running natively inside a **Steamodded** in-game HUD mod. Zero terminal, zero Python, and zero network calls required during play.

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

## 2-Step Install

Requires [Steamodded](https://github.com/Steamodded/smods). Each release `.zip` is completely self-contained (Lua mod + native AI engine + `balatro-coach-SP320M.onnx` weights).

1. **Download** the single `.zip` for your OS from [GitHub Releases](https://github.com/alex-furrier/balatro-coach/releases):
   - **Windows & Steam Deck (Proton)**: `BalatroCoach-<tag>-windows-x64.zip`
   - **macOS (Apple Silicon)**: `BalatroCoach-<tag>-macos-arm64.zip`
   - **Native Linux (x64)**: `BalatroCoach-<tag>-linux-x64.zip`
2. **Unzip** `BalatroCoach/` into your Balatro `Mods/` folder and launch Balatro normally from Steam — no terminal, no Python, no second download:
   - **Windows**: `%APPDATA%\Balatro\Mods\BalatroCoach`
   - **Steam Deck / Proton**: `~/.local/share/Steam/steamapps/compatdata/2379780/pfx/drive_c/users/steamuser/AppData/Roaming/Balatro/Mods/BalatroCoach`
   - **macOS**: `~/Library/Application Support/Balatro/Mods/BalatroCoach`
   - **Native Linux (LÖVE)**: `~/.local/share/love/Balatro/Mods/BalatroCoach`

> **macOS Gatekeeper note**: If macOS blocks the native library from a browser-downloaded `.zip`, clear the quarantine attribute once:
> ```sh
> xattr -dr com.apple.quarantine ~/Library/Application\ Support/Balatro/Mods/BalatroCoach
> ```

> **macOS (Apple Silicon) Steam Launch Option**: Steam for macOS (`steam_osx`) runs under Rosetta (`x86_64`), so launching Balatro's universal binary from Steam inherits `x86_64` and fails to inject an `arm64` `liblovely.dylib`. To keep launching from Steam's **Play** button as native `arm64`, set Balatro's **Launch Options** in Steam (**Properties → General → Launch Options**) to break out of Rosetta (replacing the path with your `liblovely.dylib` location):
> ```sh
> /usr/bin/arch -arm64 /bin/sh -c 'DYLD_INSERT_LIBRARIES="/path/to/liblovely.dylib" exec "$1/Contents/MacOS/love"' -- %command%
> ```
> Alternatively, launch modded Balatro through **Balatro Mod Manager** or Lovely's `run_lovely_macos.sh` script.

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
luajit tests/lua/test_native.lua
luajit tests/lua/test_ffi.lua
```

## Advanced / CLI Mode

If you want external file-bridge mode or terminal logging instead of in-process native inference, build and run the standalone helper binary (`balatro-coach-helper`). Place `balatro-coach-SP320M.onnx` next to the binary (or set `BALATRO_COACH_WEIGHTS=/path/to/balatro-coach-SP320M.onnx`) and launch it with one of the scripts in `scripts/launchers/` (`launch_macos.sh`, `launch_windows.ps1`, or `launch_linux_steamdeck.sh`). When the mod does not find `BalatroCoach/native/` libraries, it falls back automatically to the file bridge.

## Project Docs

- [AGENTS.md](AGENTS.md) — repository commands and local workflow skills
- [SPEC.md](SPEC.md) — behavior contract
- [PLAN.md](PLAN.md) — current work and proof notes
- [LICENSE](LICENSE) & [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) — licensing and third-party notices

## Attribution & License

Licensed under the [MIT License](LICENSE).

This project builds on [Forkei/BalatroAI](https://github.com/Forkei/BalatroAI) (`Copyright (c) 2026 BalatroAI contributors`, MIT License) for the Rust `balatro-engine` simulation, observation/mask layout, and the pretrained `SP320M` policy network. See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) for the full notice.
