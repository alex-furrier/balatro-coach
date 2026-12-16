---
name: verify-feature
description: This skill drives and repairs Balatro Coach verification when behavior changes or a proof route is missing.
---

# Verify a feature

1. Find the caller in the [feature map](../project-workflow/SKILL.md). Select the [verification route](../project-workflow/references/verification.md) that exercises the changed boundary. Name the input, expected result, rejection and side effects before running it.
2. Rebuild changed artifacts and inspect the actual output and exit status. Check which library and weights ran. Use approved local ONNX fixtures only. Do not start external services or change credentials.
3. Keep a skipped inference test distinct from a passing inference. Lua stubs cannot show the HUD in retail. For visual claims, inspect the running HUD on an authorized isolated host or report that route unverified.
4. Preserve the first failure. Distinguish missing prerequisites from defects in the product or test. Repair the owner and rerun the original negative control without relaxing expectations.
5. Clean up owned processes and temporary state even on failure. Preserve personal saves, mods and unrelated sessions. Report passed, failed, blocked and unrun routes separately.

<!-- environment-specific-dependencies:v1 -->
## Environment-specific dependencies

Portable. The verification card identifies checks that require LuaJIT, model weights or a retail host.
