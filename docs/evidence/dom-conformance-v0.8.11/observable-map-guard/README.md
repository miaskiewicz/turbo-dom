# Observable map subscriber guard

This restores the existing frozen `observable-map.any.js` Window variant. The exact-source guard routes the assertion-bearing source subscriber through `test.step_func` and requires its teardown and active-state checks to run. It does not provide or replace `Observable`. Pinned WPT harness controls on npm and native show that skipped subscriber delivery and swallowed assertion failures both fail, while a correct test-only subscriber passes. Source, harness, reporter, resource closure and admitted npm plan are pinned.

The npm, native and Chrome runs have the same six subtest IDs. Chrome 158.0.8127.88 passes all six; npm and native fail all six because Observable is absent. Local outcomes remain provisional. The native run used `/private/tmp/turbo-dom-wpt-target/debug/examples/wpt_document_probe` SHA-256 `d8d94ec00e8e89827178356f5cf19ca8c2f92f23e7621b46f74e81dda3b41f47`; its build source is unverified, so this is not final release evidence. Chrome binary SHA-256 is `61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97`.

Saved result SHA-256:

- `observable-map-guard-chrome.json`: `885840256312e366fa8c5b58aa5769a5966aeac7e69f918125677c104f544bc2`
- `observable-map-guard-native.json`: `9d72be2e751630c5b9cb112687bccb3851fc2bbebd3b10ab9d38bfc0f8ca0245`
- `observable-map-guard-npm.json`: `d27caebd671afd6ad8f812846bb12f51cda2c58ea4b9e8a9b23fa484cb21a415`
