---
name: cleanup
description: This skill removes unnecessary code and prose from a scoped change when preparing a handoff while preserving behavior, contracts and evidence.
---

# Clean up the scoped change

Establish the requested files or verified base/candidate diff. Preserve behavior and historical evidence. Keep unrelated rewrites outside the scope.

1. Inspect unnecessary indirection, defensive checks on trusted paths, swallowed errors, type bypasses, nesting and style drift. Prefer an existing owner or early return to a new wrapper. Preserve real identity, authorization, idempotency and recovery rules.
2. Apply the [comment pass](references/comment-pass.md). Use a fresh read-only reviewer when authorized and supported; otherwise review inline and state the independence limit. Inspect nearby code and the actual rule before judging a suppression. Never hide a correctness issue to remove a comment.
3. Apply the [four technical-writing layers](references/technical-writing.md) to changed prose. Preserve exact paths, symbols, warnings and qualifications.
4. Apply [unslop](references/unslop.md) to remove filler, vague attributions, invented jargon and repetitive caveats. Do not weaken a behavioral boundary for readability.
5. Run affected focused checks after meaningful edits and apply [writing-check](../writing-check/SKILL.md) for changed prose. Inspect the final diff for accidental deletions, scope escapes and semantic drift.

Report useful changes, checks and remaining findings. No deletion quota or score is a goal. Keep logs and captures temporary; preserve unrelated runtime/user state.

<!-- environment-specific-dependencies:v1 -->
## Environment-specific dependencies

Classify this skill as portable with optional integration. Native review works without named agents or external services. The writing checker is optional and governed by its linked skill; missing tooling remains an explicit gap.
