# Issue 661: Surf fixed containing-block evidence

Recorded 2026-12-14 with turbo-dom commit `7906f54c85844c6f914a1fa6eb4225e2b0cf9827`, Surf evidence branch commit `4ad3a4522cf569347d7df29cba5e2b4310f01a87`, the existing patched V8 158 SDK, and Chrome for Testing `158.0.8127.88` on macOS arm64. Surf was built locally with a Cargo path overlay to that turbo-dom commit. This is an integration check; the Surf host branch is separate from the turbo-dom release branch.

The local control uses a translated outer block, an inner block scaled by 1.5, a fixed child, a clipped overflow region and an unrelated box. At document scroll offsets 0 and 40, Surf matched Chrome for all four rectangles and both inside/outside hit tests. At offset 0, the child rectangle was `[57.5,130.5,30,15]`; at offset 40, it was `[57.5,90.5,30,15]`. Both engines hit the child inside and returned no element at the tested point outside the clip.

The issue's original reduction returned parent `[50,50,100,80]` and fixed child `[55,57,20,10]`, matching the issue's Chrome control. The unrelated text geometry succeeded at `[0,0,400,18.5]`; the issue recorded Chrome height `18`, so its text height differs by 0.5 CSS px. This check does not claim text metric parity.

Surf returned the explicit unsupported-containing-block error for a fixed descendant under `rotateX`, a transformed grid item, and a planar transformed fixed owner in a document over the 256-visible-node limit. These remain unsupported rather than being assigned guessed geometry. Other limitations remain, including general depth-bearing 3D and unadmitted flex/grid cases.

A later column-flex control used turbo-dom commit `fb142b25e02267fdf5a22dfd72e95a8a9a7ccb69` with the same Surf evidence branch and SDK. For a single transformed item in a 50px-high column, Chrome and Surf both returned item `[1,0,100,50]` and fixed child `[51,25,20,25]`. Adding an in-flow `::after` made Chrome keep the item at 80px; Surf returned the explicit unsupported-containing-block error because the no-generated-content proof no longer held. This covers the supported default flex-factor path, not general column flex or grid.

The live Google check returned HTTP 200 and title `Google`. Surf saw 627 elements and three fixed elements; none had a transformed ancestor according to Surf's computed styles. HTML and body geometry returned `[0,0,1280,800]` without error. This response did **not** reproduce the original transformed-fixed trigger, so the check does not establish that the original Google node is fixed. Google also logged a `DOMImplementation` illegal-invocation timer error. With an isolated `SOCS=CAI` consent cookie, a second HTTP 200 response had 470 elements and one fixed element, again with no transformed ancestor; HTML and body geometry succeeded. A `q=weather&hl=en` search response had only 19 elements and no fixed elements, so it was not representative of a search results page. Pinned Chrome 158 fetched different live DOMs: without a consent cookie it saw 453 elements, two fixed and none under a transformed ancestor; with the isolated consent cookie it saw 295 elements and no fixed elements. The different responses cannot prove that Surf saw all of Chrome's styles. Live content and locale can change.

The controls are in `scripts/issue-661-surf-control.mjs`. Build the Surf evidence branch against the desired local turbo-dom checkout and existing patched SDK, then set `TURBO_SURF_NAPI_PATH` to its built addon. Set `SURF_SHIM` to the absolute path of Surf's `rust/playwright-shim/index.mjs`, `PLAYWRIGHT_CORE` to a local `playwright-core` package, and `CHROME_PATH` to the pinned Chrome executable:

```sh
node scripts/issue-661-surf-control.mjs controls
node scripts/issue-661-surf-control.mjs column
node scripts/issue-661-surf-control.mjs google
GOOGLE_CONSENT=1 node scripts/issue-661-surf-control.mjs google
node scripts/issue-661-surf-control.mjs chrome-google
GOOGLE_CONSENT=1 node scripts/issue-661-surf-control.mjs chrome-google
```

The `controls` and `column` modes compare Chrome and Surf and assert the supported geometry and unsupported errors. The `google` and `chrome-google` modes need network access and record each engine's actual response; they do not assert that the original trigger is present. Existing pinned DOM geometry, scroll, hit and clip controls are in the layout snapshot and CSSOM view tests.
