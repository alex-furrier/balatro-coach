# Balatro Coach

Standalone local AI strategy coach for Balatro powered by an SP320M ONNX policy network running natively inside Steamodded. Zero terminal, zero Python, and zero second download.

## Features

- **4-phase coaching**: live recommendations for Playing, Shop, Blind Select, Pack Selection, and Round Eval (Cash Out).
- **1-click execution**: press `E` (or click **Do Move**) to apply the top recommended action safely.
- **Autoplay**: optional hands-free play (`A` to toggle, `S` to cycle speed; defaults to `1.2s`).
- **Clean Balatro-native HUD**: clickable controls, `C` to show/hide, `Tab` for details, and `?` or `H` for help.

## 1-Click Install

Install via **r2modman** or **Gale** from Thunderstore — **Lovely** and **Steamodded** are declared as dependencies and installed automatically. This cross-platform bundle includes native libraries for Windows (`x64`), Steam Deck / Linux (`x64`), and macOS (`arm64`) plus the shared `balatro-coach-SP320M.onnx` weights.

For standalone OS `.zip` bundles or the 1-line macOS installer, see [GitHub Releases](https://github.com/alex-furrier/balatro-coach/releases).

## Attribution

Built on [Forkei/BalatroAI](https://github.com/Forkei/BalatroAI) (`Copyright (c) 2026 BalatroAI contributors`, MIT License).
