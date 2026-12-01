# Issue #590: npm runtime URL reflection

Scope: `createEnvironment` npm runtime; native browser-env source is unchanged.
The original root-relative anchor reproduction was red (`/orders/7` rather than
`https://example.com/orders/7`) before this change. The npm runtime now shares
URL parsing/base resolution across href, src, form action and hyperlink components.
Content attributes preserve their authored spelling. Document URL/documentURI
remain separate from baseURI; base changes, removal, and node adoption are covered.

## Controls and checks

- Fresh official CfT metadata on 2026-12-01 identified Stable 158.0.8127.88:
  https://googlechromelabs.github.io/chrome-for-testing/last-known-good-versions.json
- The approved recording wrapper verified the existing immutable executable pin
  and recorded `test/fixtures/url-properties/chrome158.json` from the separately
  hashed probe; no previous control was overwritten. It records V8 15.8.62.31,
  executable/probe/collector hashes and launch environment. All requests are
  fulfilled locally, with no external page content.
- `test/url-properties.test.mjs`: original reproduction; live base, navigation,
  adoption and inert-document inverses; differential comparison to this control;
  invalid special form-URL serialization tests.
- The separate `setter-conversion-chrome158.json` control covers 27 Symbol
  assignments on missing/invalid/valid href, once-only hostile conversions that
  create/change href, change base or adopt the node, and exact exception identity.
  It was red before converting the Web IDL string ahead of URL reads, then green.
- Full npm coverage: 1,296 tests passed, zero failed; 100% lines/functions and
  97.37% branches. Existing raw-property expectations were corrected while
  retaining independent raw `getAttribute` assertions. No floors were changed.

## Native audit

The reported native counterpart already exists and is installed after the older
bootstrap accessors:

- `reflected_urls_tests.rs` and native URL reflection resolve href/src against
  document base URL and retain authored attributes.
- `hyperlink_utils.rs` / `hyperlink_utils.js` implement native a/area decomposition
  and setters through `url::quirks`, with owner-document scope and brand checks.
- `form_controls.js` action reflection calls the `action-url` native dispatch in
  `browser_env.rs`; empty actions use document URL and invalid special URLs have
  the explicit `invalid_form_action` serialization helper.

No duplicate native implementation or Rust dependency changes were introduced.
This audit is source evidence, not a new native execution pass.

## Qualifications

This fixes the reported npm behavior; it does not claim complete URL-platform
parity. The npm runtime retains its existing shared Element class/reflection
surface rather than introducing new per-interface constructor/prototype brands.
A bare V8 host without a URL global retains raw values when parsing is unavailable;
full URL parsing requires the host web-platform URL capability.

A supplementary actual-Chrome check found a distinct pre-existing lifecycle gap:
relative base URLs freeze at insertion across history.replaceState, while the
base element's href getter itself resolves against the new document URL. The
current npm and native resolution helpers recompute relative bases; a complete
frozen-base lifecycle would require insertion/attribute mutation bookkeeping and
is outside this scoped change. The main control does not assert that case. Durable supplementary collector, actual
Chrome receipt, minimal npm reproduction and npm output are the neighboring
`issue590-frozen-base-*` files. The
native helper also appears by source to fall back to document URL for a malformed
first base, unlike the new Chrome control's about:blank. These native/lifecycle
observations are explicitly not a claim that the full new npm control passes in
native browser-env.
