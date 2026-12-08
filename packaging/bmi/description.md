# Balatro Coach

Standalone local AI strategy coach for **Balatro**, powered by the **SP320M** policy network (running locally via ONNX Runtime) and a lightweight **Steamodded** HUD mod.

## Highlights

- **4-Phase Coaching**: Recommendations across Playing hands, Shop decisions, Blind Select, Booster Packs, and Round Eval (Cash Out).
- **Safe 1-Click Execution**: Press `E` or click **Do Move** to execute the top move directly in-game.
- **Autoplay with Speed Toggle**: Let the coach play automatically at your chosen speed.
- **Balatro-Native UI**: 3 built-in themes (`T`), compact/detailed views (`Tab`), toggle (`C`), and hotkey help (`H`).

## Requirements

- [Steamodded](https://github.com/Steamodded/smods)
- The companion `balatro-coach-helper` binary and `balatro-coach-SP320M.onnx` model weights from [GitHub Releases](https://github.com/alex-furrier/balatro-coach/releases).

## Credits

Engine simulation, observation layout, and SP320M weights are adapted from [Forkei/BalatroAI](https://github.com/Forkei/BalatroAI) (`Copyright (c) 2026 BalatroAI contributors`, MIT License).
