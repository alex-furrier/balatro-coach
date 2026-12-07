# Architecture and decisions

The `rust` / `tui` starter keeps public ingress, behavior and side effects distinguishable. Read the [feature map](../.agents/skills/project-workflow/SKILL.md) for concrete owners and checks. Avoid extra layers until a present consumer earns them.

Record a lasting decision here when its rationale would otherwise be lost: problem, chosen owner/boundary, alternatives and the likely next-change cost. Use a separate decision file only when the rationale no longer fits. SPEC owns observable contracts; AGENTS owns navigation/traps; README owns first use; local skills own procedures. Test results and raw transcripts are not architecture.
