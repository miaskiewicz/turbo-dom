# npm DOM selector sensitivity

`dom-selector-sensitive-flag` follows https://www.w3.org/TR/selectors-4/#attribute-case : explicit `s`/`S` requires exact attribute-value matching, including HTML attributes whose default value matching folds case. Pinned Chrome158 rejects direct syntax and drops it from forgiving lists. This npm milestone preserves that behavior in Chrome mode and admits `s`/`S` in spec DOM querySelector(All), matches, and closest. Stylesheet admission stays unchanged. Native implementation is a separate companion milestone; this branch does not claim it.

The direct oracle is `harness/dom-wpt/oracles/rust-legacy-selector-chrome158.json`, derived from unchanged reviewed normal-wrapper output `test/fixtures/rust-legacy-selector-chrome158.json`. The reviewed source is `scripts/rust-legacy-selector-probe.js`, recorded with `scripts/rust-legacy-selector-chrome-control.mjs`. The npm test compares its twelve selector rows only; the two historical-document rows belong to the separate native milestone.

The original pinned `dom/nodes/querySelector-mixed-case.html` now passes in npm spec mode. Chrome mode retains the same foreign-attribute-folding failure as actual Chrome158. WPT source/resources/assertions stay unchanged. Parser tests cover nested selectors, malformed flags, implicit HTML value folding overrides, and both profile caches. Query-result caches retain a private weak identity token for the owning document, so adoption between equal-version documents cannot reuse another profile's result and does not add a strong old-document reference.

This is bounded proof, not a new full401 battery. The MathML relList fixture and same-realm host route changes are separate work.

Review follow-up decodes modifier identifiers with the existing CSS identifier scanner, so escaped i/I and s/S obey the same profile rules. It also reads the private document version in query caches. A public __version getter cannot adopt the root during lookup or return a stale profile result. Targeted tests retain the reported warm-cache reentry case.

A second review follow-up separates the existing cascade caller (`scope === null`) from DOM matches/closest calls. Spec DOM support cannot revive an unsupported `s` item inside a forgiving CSS style selector. Both modes keep direct CSS.supports rejection, dropped-only style behavior, and valid forgiving-list fallbacks.
