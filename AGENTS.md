# balatro-coach

Standalone AI coach for Balatro powered by SP320M ONNX and Steamodded

[README.md](README.md) owns first use. [SPEC.md](SPEC.md) owns behavior/invariants; [PLAN.md](PLAN.md) owns the current change and proof. Read nearest module guidance before editing a component.

Track product ideas, feature requests, and future improvements as GitHub issues in [alex-furrier/balatro-coach](https://github.com/alex-furrier/balatro-coach/issues) with the `backlog` label.

Commands from this root:

- Setup: `cargo fetch --locked`
- Run: `cargo run --locked`
- Check: `python3 scripts/tasks.py check`
- Build: `cargo build --release --locked`
- Verify: `python3 scripts/verify.py`
- Context: `python3 scripts/context-check.py`

Run starts the [helper watcher](src/main.rs) and requires weights. For an offline smoke test, build first and use Verify. Its cash-out fixture bypasses inference. See [architecture](docs/architecture.md) for the mod and helper paths and the [release checklist](docs/release-checklist.md) for host-only checks. Never launch retail or access personal profiles or mods without explicit authorization.

Read [.agents/skills/project-workflow/SKILL.md](.agents/skills/project-workflow/SKILL.md) for implementation and the current feature map/card. Read [context-engineering](.agents/skills/context-engineering/SKILL.md) when contracts, ownership or commands change; [verify-feature](.agents/skills/verify-feature/SKILL.md) to drive or repair proof; [cleanup](.agents/skills/cleanup/SKILL.md) before handoff; and [review-changes](.agents/skills/review-changes/SKILL.md) for a concrete review question. Use [readme-improver](.agents/skills/readme-improver/SKILL.md) for first-use instructions. [Maintenance and provenance](.agents/MAINTENANCE.md) explain scope and optional tools.

Keep dependency choices explicit. Add meaningful regression proof for defects. Update durable facts in their owner, run relevant checks, and report blocked/unrun routes. Stop only owned processes and preserve user state. Keep environments, raw logs/captures and build output ignored. No task ledger or review panel is required.
