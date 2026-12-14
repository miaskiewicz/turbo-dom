# Capture listener guard

`results.json` SHA-256: `0af01daf6df448e7819d5a4287f5581a8f152ca7bf0715fa856dbdc0c7664bf3`.
The pinned WPT source produces four matching IDs in npm, browser-env and
Chrome 158.0.8127.88. Chrome and browser-env pass all four; npm fails two.
Local results remain provisional.

The exact-source guard wraps the fixture's two helper listeners with the
current WPT test's `step_func`, so duplicate-call assertions are reported.
A separate per-run probe checks assertion reporting on document capture and
bubble listeners. Negative controls duplicate listener calls and omit each
phase. Source, harness, reporter and resource closure are pinned. Older
unguarded reports remain invalid. Native probe identity with the final release
build is not proven.
