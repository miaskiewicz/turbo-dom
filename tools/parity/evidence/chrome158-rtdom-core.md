# Chrome 158 rtdom core control, initial capture

Captured 2026-11-27 UTC from official mac-arm64 Chrome for Testing Stable 158.0.8127.88. The [desktop release announcement](https://chromereleases.googleblog.com/2026/11/stable-channel-update-for-desktop_01734282054.html) lists Mac 158.0.8127.88/.89; the [Stable channel metadata](https://googlechromelabs.github.io/chrome-for-testing/) lists the selected mac-arm64 binary. Chromium [158.0.8127.88 DEPS](https://chromium.googlesource.com/chromium/src/+/refs/tags/158.0.8127.88/DEPS) pins V8 `b601a2347f005e8bfadd32f285df97ffba5cf1bd`; its [version header](https://chromium.googlesource.com/v8/v8/+/b601a2347f005e8bfadd32f285df97ffba5cf1bd/include/v8-version.h) is 15.8.62.31.

- Archive SHA256: `6caf16b007aafaf6d4a4db252262be8ebbf0d91a2af005257e388996dbe463d6`.
- Executable SHA256: `61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97`.
- DevTools runtime: `Chrome/158.0.8127.88`, V8 `15.8.62.31`, WebKit `537.36 (@0cefb18236a23db1ebb6b2bc040fbbaf8cbe759e)`. Headless UA: `Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) HeadlessChrome/158.0.0.0 Safari/537.36`.
- Probe: `scripts/rtdom-core-chrome-control.mjs`, SHA256 `7edffdcbd50a133580c04422a0168835b6d19a8b8b0ad99d1a537d8234d5d809`; Playwright Core 1.58.2. Probe launch flags remain its source-controlled flags.
- New control: `crates/turbo-dom/tests/fixtures/rtdom_core_chrome158.json`, SHA256 `83b75c741fbe54a5e0af34aa824c133218c1d8d826d4c55b6ab16f4591eb11e3`. Historical Chrome 156 control SHA256 `2ff9bf8ebb1509356099646eff3131ada1f46ee1593378051ea7d32aaf72460c` remains untouched.

The 198 parsed document results and 14 DOM API probes are identical between controls. Of 833 selectors, exactly five acceptance fields changed from invalid to valid (all still match no elements): `::details-content:playing`, `::picker(select):playing`, `::part(x):playing`, `::slotted(x):is(a)`, and `::slotted(x):where(:hover)`. This comparison excludes only recording metadata (`chrome`, `playwright_core`). No producer assertion changed. Recheck each changed selector against the actual upgraded engine before an expectation update.

The full source-hashed [field diff](chrome158-rtdom-core-diff.json) contains ten changed JSON fields (validity and match result for each of the five selectors), with no array-length or missing-field changes.
