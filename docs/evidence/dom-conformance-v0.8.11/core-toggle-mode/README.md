# Direct core attribute toggle controls

These are Rust `Tree` API observations, not WPT runs. The new case checks
caller-supplied HTML document mode, case-sensitive SVG and XHTML-in-XML modes,
force values and ordered mutation records. The existing exact-case Tree toggle
is unchanged; callers must supply the actual document mode to the new helper.
Web IDL and MutationObserver delivery are outside the core controls.

The 60-case Rust probe and pinned Chrome 158.0.8127.88 agree on all observed
values. The Rust probe was built offline from commit `9910654a`; its executable
SHA-256 was `28c0c90d983bf62877434a1cff9a80499ced83e9329374b2713ee27e288ad9e1`.
The Chrome report records the probe, collector and native source hashes. This
binary is not a verified final release build; repeat the comparison after the
final release source and build are fixed.

- `native.json`: `fedaa4f0539e83d7c9c153964e675afdcb587834aae3a1a6f797988e564d99e3`
- `chrome.json`: `a27e311a1a5985c46e4828ab31f4452bf5ae8ba2340183efd1e52dc07b079b8e`
- `comparison.json`: `931b961770fe9f9beeae53ade4eebc606273bacdf3bf4929507dbf9c66fde711`

The separate source-pinned `xml_toggle_chrome158.json` browser-environment
control covers owner document changes, name coercion reentry and lone surrogates.
