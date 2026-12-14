# cancelBubble listener guard

`results.json` SHA-256: `36366fa6505606ed87e24f3fdb33abbb70673db7c1151e67bcd23c66f5343549`.
The pinned WPT source produces eight matching IDs in npm, browser-env and
Chrome 158.0.8127.88. Chrome and browser-env pass all eight; npm fails all
eight. Local results remain provisional.

The exact-source guard checks that each propagation stopper ran. A separate
per-run probe checks that failing WPT assertions are recorded in both capture
and bubble listeners. Negative controls skip dispatch and reject both phase
probes. Source, harness, reporter and resource closure are pinned. Older
unguarded reports remain invalid. The native probe was source-identified when
built, but identity with the final release build is not proven.
