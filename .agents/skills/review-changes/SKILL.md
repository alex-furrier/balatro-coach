---
name: review-changes
description: This skill reviews a scoped design or implementation for correctness, architecture, code health and UI quality when a change raises a concrete review question.
---

# Review the actual change

Choose planning or implemented-change review. Establish the verified base, candidate revision and included working changes. Read intent, non-goals, nearest AGENTS.md, diff, consumers and tests. State omitted binary/generated material.

Select only relevant lenses. A local seam-preserving fix needs focused correctness review. Ownership/state/integration changes benefit from [architecture and health](references/architecture-health.md). Material presentation changes need [UI and design](references/ui-design.md). Documentation rewrites need [semantic preservation](references/semantic-preservation.md). Do not run every lens as a mandatory panel.

1. Name the question, concrete failure mode and owning boundary before reviewing.
2. Trace public ingress through the owner, effects and tests. Check errors, unintended writes, compatibility, lifecycle/recovery and cleanup. Challenge expected results with a credible counterexample or negative control.
3. Use a fresh read-only reviewer when authorized and supported. Provide source and intent without a requested grade or the author's preferred diagnosis. Otherwise review inline and state the independence limit. Never install a model service to obtain a review.
4. Report only source-grounded findings: location, trigger, consequence, smallest coherent correction and discriminating check. Separate correctness defects, maintainability concerns and optional polish. Report no finding when none is evidenced; retain counterevidence and limits.
5. When fixes are authorized, repair accepted material findings and rerun affected proof. Recheck the original concern after the fix. Keep commands run separate from suggestions.

Return scope/revision, lenses selected, findings or no finding, checks observed and remaining limits. Avoid letter grades, composite scores and readiness claims unsupported by the review. Tests, visual inspection and judgment answer different questions.

<!-- environment-specific-dependencies:v1 -->
## Environment-specific dependencies

Classify this skill as portable. Repository commands and source-backed judgment provide the baseline. Browser/PTY tools and independent reviewers are optional capabilities; report their absence without claiming they ran. No standalone complexity analyzer is bundled, and lint/typecheck results are not equivalent complexity measurements.
