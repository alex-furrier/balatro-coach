# Scoped comment pass

Report only on comments and related refactor targets inside the selected diff. Read nearby code and actual consumers before flagging a claim. Remove narration, banners and commented-out dead code when they add no needed information.

Preserve legal notices, public API contracts, proven external platform/protocol limitations, and issue/RFC links explaining constraints code cannot express. Keep useful rationale until an accepted code change makes it redundant. Do not delete an uncertain warning merely because it is verbose.

Inspect lint/type suppressions against their actual rules. A style-only or faulty-rule exception can remain. A suppression masking correctness needs a concrete finding and focused proof. Do not replace a useful comment with a meaningless guard.

Return location, evidence, smallest deletion or structural correction, and preserved exceptions. Keep code edits with the implementation owner. Reject scope escapes or unsupported claims, then rerun the focused pass if needed. Independence is optional; label inline review accurately.
