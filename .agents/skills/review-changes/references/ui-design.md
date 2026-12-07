# UI, accessibility and design review

Inspect the actual rendered interface at normal and narrow sizes for browser UI, or representative terminal sizes for TUI. Read the existing design language before proposing a replacement. Source assertions alone are not a visual review.

For browser captures, scroll lazy assets into view and wait for image completion/decode before interpreting blank screenshots. Record the actual state, viewport and limitation. Keep captures in ignored temporary output; do not capture unrelated private data.

Inspect hierarchy, alignment, spacing rhythm, readable typography, truncation, contrast, semantic colors, component consistency and responsive proportions. Check empty/loading/error/disabled states and long content. Identify the user-visible consequence instead of reporting arbitrary pixel preferences.

Drive actual keyboard focus and activation. Check labels, error association, announcements when supported, escape/back behavior and retained focus. A screenshot cannot establish keyboard or screen-reader behavior. For TUI, inspect selected state, text clipping, resizing, color-independent meaning, key discoverability and terminal restoration after quit/errors.

Report location/state, visible finding, practical fix and supporting observation. Separate visual polish from workflow defects and accessibility behavior. If no browser or PTY is available, inspect supplied captures/source with explicit limits and leave live interactions unrun. Preserve useful existing design choices.
