---
name: verify-feature
description: This skill drives and repairs executable feature verification when behavior changes, a route is missing, or a verification audit is requested.
---

# Verify a feature

Read the [feature map](../project-workflow/SKILL.md) and [verification card](../project-workflow/references/verification.md). Select the changed journey and its actual public boundary. Use native tests and commands as proof owners; do not create a route registry, evidence schema or second readiness system.

## Read, run, inspect, repair

1. Read root and nearest AGENTS.md, current implementation, command definitions, tests and the selected card. Name prerequisites, input, expected output/side effects, isolation and cleanup before running.
2. Run the documented check/verify command from AGENTS.md. For integration claims, launch the documented run command in an owned disposable instance, wait for usable readiness, then drive the actual consumer. HTTP health alone cannot prove a browser is ready.
3. Inspect outputs and durable effects. Exercise a successful input and a safe rejected/boundary input. A zero exit, source assertion or screenshot alone cannot establish the whole journey.
4. On surprise, preserve the first failure and distinguish product defect, harness defect, prerequisite failure and unavailable authority. Reset a stale browser or wedged owned session before trusting it again.
5. Repair the smallest actual owner: product, test, fixture, selector, readiness probe, observation or teardown. Do not lower expected results to make a pass. Reproduce the original failure or negative control, then rerun affected proof.
6. Update the feature map/card for changed entry points, prerequisites and expectations. Remove obsolete starter examples only after replacing their current behavior. Report passed, failed, blocked and unrun routes separately.

## Make a complex card easier to scan

When several entry points or outcomes are hard to follow in prose, use a compact table in the existing verification card: **Entrypoint | Check | Expected result | Witness**. Name the existing test or public action in Check. A witness is the output or durable effect to inspect, tied to the checked source. Keep failed, blocked and unrun observations explicit; a planned row is not proof.

Use the table only where it reduces lookup effort. Replace overlapping prose rather than maintaining both. Keep prerequisites, cleanup and proof limits beside it. Simple cards can stay as prose; no separate matrix file or full-map run is needed.

## Match proof to the boundary

- Pure core: direct input/output and rejected-input tests.
- CLI: invoke the public command, inspect stdout/stderr, exit code and unintended writes.
- Library: build the artifact, install/import it outside the source tree and exercise its public API. Source imports do not prove packaged consumption.
- HTTP service: real isolated request and payload/error inspection, then confirm owned listener shutdown.
- Browser: real labelled controls at normal/narrow widths; keyboard focus, errors and literal text handling. Exercise built preview for production-build claims. State browser/tool gaps explicitly.
- Workspace: scoped component checks plus a connected real network journey. A mock API or static browser result does not prove composition.
- Extension: actual host discovery/loading and lifecycle cleanup; stub-only tests remain qualified. Do not start models or change credentials for a proof claim.
- TUI: real owned PTY, key-driven state, rejected input where applicable, clean quit and terminal restoration. Headless rendering alone is insufficient.

## Cleanup and audit scope

Use a finally/teardown path. Close only owned tabs, listeners, children and temporary state; never kill by name, stop unrelated services or erase user data. Confirm cleanup even after failures. Keep raw output in ignored temporary storage and retain useful failure evidence while investigating.

For ordinary changes, rerun affected routes and retain valid unaffected observations with their original scope. For an explicitly requested whole-map audit, reconcile every card against source and drive every mapped route; report gaps rather than calling partial coverage clean. No mandatory panel or new ledger is required.

<!-- environment-specific-dependencies:v1 -->
## Environment-specific dependencies

Classify this skill as portable. Use the generated native commands and existing test tooling. Browser binaries, PTY automation and extension hosts are separate prerequisites, not bundled by these instructions. If missing, name the exact blocked route and continue independent checks without claiming live proof.
