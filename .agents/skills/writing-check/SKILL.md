---
name: writing-check
description: This skill drafts clear technical prose and checks an exact candidate with optional source-bound Vale/readability tooling when documentation or handoff text changes.
---

# Write and check exact prose

State the concrete behavior or decision first. Prefer specific actors, nouns and examples. Keep exact technical terms, commands, identifiers, warnings, authority and uncertainty. Remove filler, marketing claims, forced symmetry and vague conclusions. Explain what observed checks establish rather than listing counts alone.

The destination owns structure and meaning. Use [README improver](../readme-improver/SKILL.md) for first-use guidance and [semantic preservation](../review-changes/references/semantic-preservation.md) for consequential rewrites.

## Check an exact candidate

If the independently installed `writing-check` CLI exists, inspect `writing-check --help` before invoking its supported interface. Select `readme`, `pr-description`, `technical-doc-explanatory` or `technical-doc-reference` by purpose. For the documented compatible CLI, the invocation is `writing-check --profile readme --json README.md` from the root. Choose the actual candidate/profile rather than checking unrelated documents.

Keep candidate bytes and tool/rule scope tied to the observation. After editing, rerun instead of reusing a stale clean result. Interpret findings as an advisory queue: fix unclear prose or retain necessary terms/quotes/warnings with a reason. `no_findings` requires Vale to have run. `unavailable`, `input_error` and `execution_error` never mean clean.

Readability may be insufficient for short or table-heavy text. For normal prose, treat FRE 55 and FK 10 as advisory targets only; try a focused clarity pass when useful, at most three total rewrite passes. Preserve meaning and disclose dense sections rather than gaming formulas. A clean pattern check proves neither factuality nor readiness.

<!-- environment-specific-dependencies:v1 -->
## Environment-specific dependencies

Classify this skill as portable with optional integration. These instructions vendor drafting/review guidance, not the `writing-check` CLI or Vale. The source pack names public `writing-check-cli==1.0.0` from PyPI as its compatible distribution; verify an installed tool's help rather than assuming compatibility. If absent, report the automated check unavailable and perform the authorized manual review. Do not install tooling, fetch rules, run `vale sync` or silently substitute a different linter during an ordinary writing pass.
