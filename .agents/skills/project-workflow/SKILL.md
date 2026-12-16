---
name: project-workflow
description: This skill coordinates implementation and verification when changing Balatro Coach.
---

# Project workflow

Read [AGENTS.md](../../../AGENTS.md), [SPEC.md](../../../SPEC.md), [PLAN.md](../../../PLAN.md) and the nearest module guidance. Use [architecture](../../../docs/architecture.md) to trace a request across boundaries.

## Feature map

| Change | Owner | First check |
| --- | --- | --- |
| Public snapshots | [Lua exporter](../../../mod/BalatroCoach/public.lua), [Rust adapter](../../../crates/balatro-coach-obs/src/json_input.rs) | [Lua fixtures](../../../tests/lua/test_public.lua), [phase inputs](../../../crates/balatro-coach-obs/tests/json_input_phases.rs) |
| Decisions | [Advisor](../../../src/advisor.rs), [engine](../../../crates/balatro-engine/src/game.rs) | Unit tests and [scripted stress](../../../tests/sim_stress.rs) |
| Helper and native API | [CLI](../../../src/main.rs), [FFI](../../../src/ffi.rs) | [CLI smoke](../../../scripts/verify.py), [FFI suite](../../../tests/lua/test_ffi.lua) |
| HUD and autoplay | [View](../../../mod/BalatroCoach/view.lua), [executor](../../../mod/BalatroCoach/exec.lua) | [View tests](../../../tests/lua/test_view.lua), [action tests](../../../tests/lua/test_exec.lua) |
| Release gates | [Strength](../../../examples/bench_strength.rs), [trace audit](../../../scripts/gold_parity_gate.py) | [Release checklist](../../../docs/release-checklist.md) |

## Procedure

1. Trace the affected caller. Choose a successful input and a rejection that would expose the defect. Record multi-step plans in PLAN.md when useful.
2. Add regression coverage at the owning boundary. Run Check from AGENTS.md and the affected [verification routes](references/verification.md). Use [verify-feature](../verify-feature/SKILL.md) to repair a missing route.
3. Update durable facts through [context-engineering](../context-engineering/SKILL.md). Apply [cleanup](../cleanup/SKILL.md) and report results, negative controls and unrun checks.

<!-- environment-specific-dependencies:v1 -->
## Environment-specific dependencies

Portable. Model-backed and retail checks have separate prerequisites on the verification card.
