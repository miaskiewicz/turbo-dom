# Window interface deletion

Pinned Chrome for Testing 158.0.8127.88 has binary SHA-256 `61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97`. The collector `window-interface-chrome.cjs` SHA-256 is `7e74e900ce982ba8b49e02d3847bc172ec4878ef79c96ebc58bfe6496133519a`; JSON SHA-256 is `8d2c6a2435073f801d4bc11f8a271368d8306c0231827ff04494db03ec37cfa3`. It checks descriptors, deletion, reassignment, enumeration and isolation across Windows.

On local source based on `f95fee79213b6b793fd593f9b53018fd3b77769c`, the source-pinned, split-Window npm WPT `dom/interface-objects.html` completes 23 named subtests, matching Chrome's IDs. It passes 22; the absent DOMTokenList interface remains a failure. The adapted host precreates only this fixture's synthetic load event because the fixture deletes Window.Event. All outcomes remain provisional.

Eight paired processes measured 900,000 mixed Window reads per sample: across-process medians 20.411 ms baseline and 20.551 ms changed, ratios 0.998–1.029. Six paired processes measured 500 createEnvironment/reset operations per sample: baseline median about 2.54 ms, changed about 2.81 ms. The latter is a material roughly 11% increase in this small sample. Raw data and scripts are included; do not infer general performance.

Window own-key behavior and other interfaces remain partial. The existing runtime has a split VM global; these observations do not establish full Window conformance.

The first prototype above was replaced. The current prototype reports the initial DocumentFragment descriptor as non-enumerable and materializes it before a write or definition. Chrome controls also cover writing, defining, making it non-configurable, deleting an inherited name, and Window extensibility. `window-fragment-descriptor-chrome.cjs` / JSON SHA-256: `3557d7aec3add40c634265030b433b635e6d7bcee098a1a355737fa226187dd9` / `1988247594cdc565f596e33974ae9dce6f813ee61f3605b15c05d2544dc61f48`. `window-interface-invariants-chrome.cjs` / JSON SHA-256: `9075797be3165e8b944bf5f5024d4d2a3d7e54d831afb533926768c47aad3063` / `3517383978d2cec8244000a7f8642be2f8299d371ebcc8970a46d95e11204a13`.

Six paired current-prototype samples measured median 2.703 ms baseline and 2.508 ms changed for 500 createEnvironment/reset operations, and 19.874 ms baseline and 20.164 ms changed for 900,000 mixed Window reads (about 1.5% slower; process ratios 1.006–1.023). Files ending `-proto-final.jsonl` and `-read-proto.jsonl` contain these samples. Both microbenchmarks are small and do not establish general performance.

The npm host now records `npm-interface-precreated-load-v1`; reports without it are unverified, and both passes and failures remain provisional. A real pinned-harness negative control removes Event before the fixture and confirms the Event failure is recorded. The current report has 22 provisional passes and one provisional failure.

The literal pre-commit hook on release base `449199454831a279a25225d15c8928888a703bb9` plus this WIP reported 1,840 passes, no failures, one skip, two TODOs and 97.34% displayed branch coverage. The separate exact-coverage duplicate-path check is unresolved; this result does not establish that the exact floor has cleared. Parser and combined addons came from the source-identified `58472aa49` build; tracked parser/core/layout inputs match the release base.

A second Node reporter recorded 15,258/15,675 covered branches, 22,467/22,467 lines and 3,767/3,767 functions. Its summary contains the runtime path `css-construction-fields.mjs` twice. The exact validator must reject that duplicate; these raw totals are diagnostic, not a cleared exact coverage gate.
