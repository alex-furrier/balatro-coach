---
name: project-workflow
description: This skill coordinates proportional implementation and proof when adding a feature, repairing a defect or changing this project.
---

# Project workflow

Read [AGENTS.md](../../../AGENTS.md), [SPEC.md](../../../SPEC.md), [PLAN.md](../../../PLAN.md), and nearest module guidance before editing. Read only the selected sibling skills and references when their procedure applies.

## Feature map

This map names the shipped starter owners for `tui` / `rust`. Keep it aligned with implemented behavior as the project evolves.

| Concern | Owner | Proof |
| --- | --- | --- |
| State and updates | `src/lib.rs` | Rust unit tests, rejected/boundary actions |
| Terminal adapter/lifecycle | `src/main.rs`, `src/terminal.rs` | real PTY keys, quit and terminal restoration |
| Build and PTY proof | `Cargo.toml`, `scripts/tasks.py`, `scripts/verify.py` | `python3 scripts/tasks.py check`, `cargo build --release --locked`, `python3 scripts/verify.py` |

Read the [verification card](references/verification.md) before driving. Update it with the actual implemented slice rather than accumulating stale starter claims.

## Procedure

1. State the outcome, boundaries, owner, credible failure and cheapest discriminating proof in PLAN.md. Keep small changes small; no separate task ledger is required.
2. Inspect source and consumers. Define a successful example and a rejected/boundary example. Add focused checks when they detect a real regression; implement through the owning module.
3. Run `python3 scripts/tasks.py check`. Apply [verify-feature](../verify-feature/SKILL.md), using `python3 scripts/verify.py` and actual public interaction where needed. Build with `cargo build --release --locked` when shipped files or packaging change. Inspect outcomes, not only exits.
4. Apply [context-engineering](../context-engineering/SKILL.md) to changed durable facts, map and card. Keep first use in README and behavior in SPEC. Use [readme-improver](../readme-improver/SKILL.md) when reader instructions change.
5. Apply [cleanup](../cleanup/SKILL.md) and select [review-changes](../review-changes/SKILL.md) for the concrete architecture, health, semantic or UI question. A routine local fix needs no panel. Fix material findings and rerun affected proof.
6. Report behavior changed, checks actually run, negative control, cleanup and remaining limits. Use [writing-check](../writing-check/SKILL.md) for changed prose; missing optional analysis stays explicit.

Keep proof in native tests and concise task/PR findings. Raw logs/captures belong in ignored temporary storage. Preserve unrelated runtime/user state. Do not introduce a readiness registry, mandatory review orchestration or permanent trial archive.

Keep machine cache/browser paths in caller environment variables, with portable defaults. Do not bake trial-specific paths into product commands. When source changes, rebuild before verifying an installed artifact; a previously good wheel or tarball does not prove changed source.

<!-- environment-specific-dependencies:v1 -->
## Environment-specific dependencies

Classify this skill as portable. Generated commands own setup, checking, building and verification. Consult the card for browser, host or PTY prerequisites. No personal wrapper, global skill installation or external model service is required.
