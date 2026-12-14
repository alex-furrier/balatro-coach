# balatro-coach

Standalone local AI strategy coach for **Balatro**, powered by the **SP320M** ONNX policy network running natively inside a **Steamodded** in-game HUD mod. Zero terminal, zero Python, and zero network calls required during play.

## Features

- **4-Phase Coaching + Cash Out**: Real-time top-K move recommendations with plain-English explanations across **Playing** (play/discard), **Shop** (buy, voucher, pack, reroll, next round), **Blind Select** (select/skip/reroll boss), **Pack Selection**, and **Round Eval** (Cash Out).
- **1-Click `Do Move (E)`**: Execute the coach's top recommendation safely with a single click or keypress.
- **Autoplay with Speed Toggle**: Let the coach play hands and menus automatically (`A` to toggle, `S` to cycle speed; defaults to `1.2s` Normal).
- **Hotkeys**:
  - `C` (or `F8`): Show / hide the coach HUD
  - `E`: **Do Move** (execute top recommendation)
  - `A`: Toggle **Autoplay** on / pause (`Space` / `Esc` pauses)
  - `S`: Cycle autoplay speed (`0.4s` / `1.2s` / `2.5s` / `4.5s`)
  - `Tab` (or `F9`): Toggle compact / detailed reasoning
  - `?` or `H` (or `F7`): Toggle hotkey help

## Install

### 1. Windows & Steam Deck — 1-Click via Thunderstore (Recommended)

Install **BalatroCoach** using **[r2modman](https://thunderstore.io/package/ebkr/r2modman/)** or **[Gale](https://thunderstore.io/c/balatro/p/Kesomannen/GaleModManager/)**.

- **Lovely** and **Steamodded** are declared as Thunderstore dependencies and installed automatically.
- The Thunderstore package is a single cross-platform bundle containing native libraries for Windows (`x64`), Steam Deck / Linux (`x64`), and macOS (`arm64`), plus one shared `balatro-coach-SP320M.onnx` model.

### 2. macOS (Apple Silicon) — 1-Line Installer

Run in Terminal (downloads via `curl` with no Gatekeeper quarantine, verifies SHA-256, installs into `Mods/BalatroCoach`, and checks Lovely, Steamodded, and native ARM64 Steam):

```sh
curl -fsSL https://raw.githubusercontent.com/alex-furrier/balatro-coach/main/scripts/install_macos.sh | sh
```

With the native Apple Silicon Steam client, launch Balatro normally from Steam's **Play** button.

<details>
<summary>Fallback if Steam is still running under Rosetta (x86_64)</summary>

If your Steam client has not updated to native ARM64 yet, launching Balatro from Steam inherits `x86_64` and cannot inject an `arm64` `liblovely.dylib`. Either launch via Lovely's `run_lovely_macos.sh` script, or set Balatro's **Steam Launch Options** (**Properties → General → Launch Options**, replacing the path with your `liblovely.dylib` location):

```sh
/usr/bin/arch -arm64 /bin/sh -c 'DYLD_INSERT_LIBRARIES="/path/to/liblovely.dylib" exec "$1/Contents/MacOS/love"' -- %command%
```

</details>

### 3. Manual GitHub Releases `.zip`

Requires [Steamodded](https://github.com/Steamodded/smods) + [Lovely](https://github.com/ethangreen-dev/lovely-injector). Each release `.zip` is completely self-contained (Lua mod + native AI engine + `balatro-coach-SP320M.onnx` weights):

1. **Download** the single `.zip` for your OS from [GitHub Releases](https://github.com/alex-furrier/balatro-coach/releases):
   - **Windows & Steam Deck (Proton)**: `BalatroCoach-<tag>-windows-x64.zip`
   - **macOS (Apple Silicon)**: `BalatroCoach-<tag>-macos-arm64.zip`
   - **Native Linux (x64)**: `BalatroCoach-<tag>-linux-x64.zip`
2. **Unzip** `BalatroCoach/` into your Balatro `Mods/` folder and launch Balatro from Steam:
   - **Windows**: `%APPDATA%\Balatro\Mods\BalatroCoach`
   - **Steam Deck / Proton**: `~/.local/share/Steam/steamapps/compatdata/2379780/pfx/drive_c/users/steamuser/AppData/Roaming/Balatro/Mods/BalatroCoach`
   - **macOS**: `~/Library/Application Support/Balatro/Mods/BalatroCoach`
   - **Native Linux (LÖVE)**: `~/.local/share/love/Balatro/Mods/BalatroCoach`

> **macOS Gatekeeper note**: If macOS blocks the native library from a browser-downloaded `.zip`, clear the quarantine attribute once:
> ```sh
> xattr -dr com.apple.quarantine ~/Library/Application\ Support/Balatro/Mods/BalatroCoach
> ```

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
- [docs/release-checklist.md](docs/release-checklist.md) — pre-release verification and Gold Stake retail lockstep parity gate
- [LICENSE](LICENSE) & [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) — licensing and third-party notices

## Attribution & License

Licensed under the [MIT License](LICENSE).

This project builds on [Forkei/BalatroAI](https://github.com/Forkei/BalatroAI) (`Copyright (c) 2026 BalatroAI contributors`, MIT License) for the Rust `balatro-engine` simulation, observation/mask layout, and the pretrained `SP320M` policy network. See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) for the full notice.
