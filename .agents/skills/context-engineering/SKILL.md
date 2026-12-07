---
name: context-engineering
description: This skill maintains truthful, concise repository context when behavior, ownership, commands or durable decisions change.
---

# Maintain repository context

Read existing root and nearest module AGENTS.md, affected source, consumers, tests and command definitions. Use the actual change to decide whether context needs an update. A path category is a search hint, not proof that a document must change.

## Route each fact once

| Changed fact | Owner |
| --- | --- |
| Observable behavior, invariant, acceptance boundary | SPEC.md |
| Lasting technical choice and rationale | Existing architecture document or decision record |
| First useful result, setup, public examples | Root or module README.md |
| Navigation, module ownership, non-obvious trap | Nearest AGENTS.md |
| Repeatable agent procedure | Relevant local skill |
| Current change and next work | PLAN.md |
| Past trial or failed experiment | Concise task finding; raw output stays temporary |
| Mechanical edit without durable consequence | No context update |

## Edit and verify

1. Keep root guidance cross-cutting; place module commands and traps beside their owner. Avoid directory inventories and duplicate contracts.
2. Use a short orientation, real commands and specific DO / NOT / BECAUSE gotchas. Remove guidance whose deletion would not cause a likely mistake.
3. Confirm paths and command definitions before documenting them. Distinguish source inspection, executed proof and historical observations. Preserve accurate warnings and provenance.
4. Update the [feature map](../project-workflow/SKILL.md) and [verification card](../project-workflow/references/verification.md) when public routes, ownership or proof change. Keep inconvenient or blocked routes visible.
5. Read changed links and commands, then run `python3 scripts/context-check.py` from the repository root and affected normal checks from AGENTS.md. Repair the actual owner and rerun after material edits.

The local checker checks only links, skill metadata and explicitly documented command structure. It cannot prove semantic truth or skill use. Review meaning and ownership separately.

<!-- environment-specific-dependencies:v1 -->
## Environment-specific dependencies

Classify this skill as portable with optional integration. Python 3 runs the bundled checker. The independently installed public `context-engineering` CLI can add contract/reference/diff analysis. If present, inspect its help and select the intended Git range. If absent, report that analysis unavailable and continue the source-backed review; do not install it or present local link checks as equivalent analysis. No private checkout or personal wrapper is required.
