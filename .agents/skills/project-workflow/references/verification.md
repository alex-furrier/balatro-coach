# Verification routes

Use the commands in [AGENTS.md](../../../../AGENTS.md) from the repository root.

- **Check:** [tasks.py](../../../../scripts/tasks.py) runs context checks, Clippy, workspace tests including doctests, the benchmark example tests and Python discovery. The [ONNX test](../../../../tests/onnx_inference.rs) returns early without its weights.
- **Helper:** Build before Verify. [verify.py](../../../../scripts/verify.py) prefers release over debug. It checks help, rejection of `--unknown` and `--once` cash out for `ROUND_EVAL`. That path bypasses model loading. Without LuaJIT it skips the public, view and executor suites.
- **Native bridge:** Run `luajit tests/lua/test_native.lua` and `luajit tests/lua/test_ffi.lua` with `BALATRO_COACH_LIB` set to the built library. See [CI](../../../../.github/workflows/ci.yml) for platform paths. Set `BALATRO_COACH_WEIGHTS` to an approved ONNX file. Look for Playing inference in the [FFI output](../../../../tests/lua/test_ffi.lua), not just null-handle cash out or a successful exit.
- **Parity:** Use `python3 scripts/gold_parity_gate.py --verify-only TRACE.jsonl` on a sanitized trace. A missing engine chip must fail. Neither trace replay nor a dry run proves a live release.

For model strength, HUD behavior or retail parity, follow the [release checklist](../../../../docs/release-checklist.md). Only run authorized host checks with an isolated profile. Stop only owned processes.
