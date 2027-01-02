# HTML parsing regression cohort

These three original WPT sources contain eight assertions. Source revision,
SHA256 and Git blob identities are pinned in `resources.json`. `sources.json.gz`
retains the original source bytes and testharness resources for offline recovery;
its SHA256 is `793a0bdb716e66648244572db0faedadbe943c651eda60384ea6f442d6e57ac0`.
The source archive names the upstream WPT license.

Run `harness/dom-wpt/selection-range-run.mjs --suite html-pi` with the existing
`--wpt`, `--engine npm|browserEnv|chrome`, `--mode chrome|spec`, parser and
native-probe/Chrome options. The default cohort remains selection-range.
The runner checks every source hash, exact test-name inventory, real harness
completion and an intentionally failing assertion-delivery control. Reports
retain failures; this cohort permits no expected failure or unsupported case.

Both npm parser adapters and the genuine Rust browser binding pass all eight
assertions in each mode. Pinned Chrome158 independently passes the same eight.
The original null-to-empty assertion caught an npm gap during this work; it was
fixed without rewriting the assertion. Added unit controls cover null for
elements, templates and shadow roots, and distinguish undefined.

These are DOM-Parsing cases. They do not inflate the separate DOM-only WPT
denominator or the post-issue 200-case expansion target.
