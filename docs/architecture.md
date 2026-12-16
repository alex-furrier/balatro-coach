# How a snapshot becomes advice

[Steamodded Lua](../mod/BalatroCoach/public.lua) emits `public-state/v4`. The [native worker](../mod/BalatroCoach/native_worker.lua) calls the [Rust cdylib](../src/ffi.rs) through LuaJIT FFI. The [standalone helper](../src/main.rs) instead reads a file once or watches `public_hand.json` and writes `policy_hint.json`.

The wire schema differs from the model input. The [JSON adapter](../crates/balatro-coach-obs/src/json_input.rs) builds observations from public state. The [obs-v5 tensors and masks](../crates/balatro-coach-obs/src/tensors.rs) feed the [ONNX policy](../src/onnx_policy.rs) and [advisor](../src/advisor.rs). The native handle tracks Joker reorders across requests. The helper uses the stateless observation builder.

Both entry points use [hint formatting](../src/hint.rs) for advice, unsupported states and deterministic cash out. Rust does not click game controls. [Lua](../mod/BalatroCoach/main.lua) connects the [HUD](../mod/BalatroCoach/view.lua) and [executor](../mod/BalatroCoach/exec.lua) to the current game.

The [simulator](../crates/balatro-engine/src/game.rs) drives the [strength benchmark](../examples/bench_strength.rs). It cannot exercise retail HUD controls. See the [verification card](../.agents/skills/project-workflow/references/verification.md) for those boundaries.
