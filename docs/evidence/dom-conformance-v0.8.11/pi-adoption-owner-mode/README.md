# PI adoption uses target-owner mode

This follow-up to `d0088e49e` fixes a confirmed native/npm policy mismatch. Adopting a PI from Chrome mode into spec mode retained a normalized source cache, while npm parsed its original data under the new owner mode. The reverse retained literal whitespace in Chrome mode. Both warm and cold source caches showed this difference. Import already used target mode and remains unchanged.

The selected implementation policy is target-owner mode on adoption, consistent with npm and the documented document-mode behavior. Mixing two implementation profiles has no direct web-standard rule; this change is a policy consistency repair, not a claim that the DOM standard defines cross-profile adoption.

The native adoption snapshot now carries its source conformance tag. It retains the parsed PI cache only when target conformance matches. A cross-mode target PI keeps the exact original data and parses lazily under its own mode. No guest getter, conversion, callback or V8 allocation is added inside the tree borrow. Non-PI snapshot behavior is unchanged.

`before.json` preserves the actual two-context control. `after.json` equals the independent npm control's eight rows: both mode directions, warm/cold cache, adopt/import. Real source/target mode controls, owner document, node identity and unchanged data are checked. Permanent native tests also retain cached NUL values under same-mode adoption in both profiles; dropping every cache would fail those checks. Default Chrome same-mode behavior is preserved.

Ten native conformance/frame-mode tests pass. The existing deep adoption snapshot test passes with 8,193 records. These are bounded checks, not a new full battery or native coverage-floor run. No forced-GC result is claimed. The original source feature remains frozen; this branch contains only the follow-up.

`raw-proof.json.gz` is a JSON map of exact UTF-8 logs and control sources. `manifest.json` hashes all packed entries, both changed source files, and the copied native test binary. Source was compiled in an isolated `/private/tmp` archive copy; the committed files match those tested bytes. Existing pinned V8 and SDK inputs were reused without source changes.

To repeat the eight-row comparison, run `node npm-control.mjs /path/to/feature`. The retained native binary can run only the focused test:

```sh
/private/tmp/pi-adoption-owner-mode-native-tests-v1 --exact \
  browser_env::conformance_tests::pi_cross_mode_adoption_cache_uses_target_owner \
  --nocapture
```

The normal commit hook is retained. It has no npm gate for a change limited to native Rust and evidence. The native focused checks above provide this follow-up's validation; npm production source is unchanged.
