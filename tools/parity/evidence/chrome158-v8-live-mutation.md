# Chrome 158 V8-mutated live geometry

On 2026-11-29 at 10:03 UTC, the official [desktop Stable announcement](https://chromereleases.googleblog.com/2026/11/stable-channel-update-for-desktop_01734282054.html)
listed 158.0.8127.88/.89 for the staged Mac rollout. The [Chrome for Testing Stable metadata](https://googlechromelabs.github.io/chrome-for-testing/)
listed mac-arm64 158.0.8127.88, revision r1727472. The selected CfT executable
SHA256 was `61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97`;
CDP reported Chrome 158.0.8127.88 and V8 15.8.62.31. This is the .88 binary,
not an inferred .89 build.

The separate six-phase Chrome recording was captured at 10:03:21 UTC, using
320×240 viewport, DPR 1, headless and Playwright Core 1.65.1. Its control at
`.evidence/chrome158/live-mutation-attempt1/control.json` has SHA256
`844faa88a7133cad9be59b08b27e540870d1f7e2750da0e3b6cba9794a722ef2`.
The collector SHA256 is `cf5186ef63e61e8633a4c99cab435f248ceab51f9f736526f8510ea886890341`;
the shared JS probe is `37148871edce52ce12a766605007f7b20787227bf0257f36e4c7e44d46be39c3`;
and the fixture input is `d259daf29fc748ce76a9829bcf4b1b6ba456080490f5cef7b7c473397cab7c27`.
The six PNGs are retained alongside the control; their SHA256 values are:

| Phase PNG | SHA256 |
| --- | --- |
| `baseline.png` | `7f5a1b55ebe84cb1f6beebeffc60aaaa3d54b294aa38bc52600065c5d540aa39` |
| `cssom-width.png` | `4ffaa63dc1db5e381ebc518db0342f6b0d68e5abe4c703c0dce9c3d599d98f6f` |
| `attribute-move.png` | `ffa35aabb09e8028c76627b5546af05f4175fa2e2551ef9acf01faffbe613ac9` |
| `unrelated-sibling.png` | `ffa35aabb09e8028c76627b5546af05f4175fa2e2551ef9acf01faffbe613ac9` |
| `remove-reinsert.png` | `ffa35aabb09e8028c76627b5546af05f4175fa2e2551ef9acf01faffbe613ac9` |
| `cssom-shrink.png` | `3808c8b252d36d18b57433b6e0dda9e6c0f2377a41ae268f74c642a1ffb58dcc` |

The local native example ran the same JS in the actual V8 isolate, captured the
mutated rtdom Tree directly via `live::capture` / `live::snapshot`, and matched
**six phases and 24 geometry coordinates** within 0.01 CSS pixels. Tree
versions by phase were `5, 6, 7, 11, 13, 14`; the recorded CSSOM and live-state
revisions were zero throughout. Baseline `[20,30,40,20]` changed to
`[20,30,80,20]`, then `[35,45,80,20]`, stayed there for the two unchanged
controls, and ended at `[35,45,25,20]`.

The native command was:

```sh
CARGO_TARGET_DIR=crates/turbo-dom-v8/.download/target-browser-env-simdutf-158 \
cargo +stable run --locked --offline -p turbo-dom-browser-env --features host-internals \
  --example v8_live_mutation -j 1 -- .evidence/chrome158/live-mutation-attempt1
```

It used the explicit mac-arm64 default SDK archive
`crates/turbo-dom-v8/.download/target-158-mac-arm64/release/gn_out/obj/librusty_v8.a`
SHA256 `c0fb08bd40b347ae58583c420193c9a1ef990221c58592d53b796fd2584d1665`
and sibling `gn_out/src_binding.rs` SHA256
`d9bd6f77bfcfc6910c68c13c6894b55c4f11773888a4fd786045a6de1fa055c0`.
The target directory's name does not imply a simdutf SDK or feature was used.
The built example SHA256 was `f006ffd140a249ca11407fd6cfe43cef45fe2339a64520cf79987eef6d552edc`;
the raw `.evidence/chrome158/live-mutation-native-attempt1.log` SHA256 was
`f333986aaeb0b13a8928099bddbbc2ae9c4df7011613e3b7c621babad4eb05c7`.
The example source SHA256 at that run was
`032947a2d1a3f057dd1956e053ca4def2a7f89b74fc0c476f3ca402018dc02ba`; it was
subsequently rustfmt-formatted to the committed SHA256
`873bf10e4ad72c891cc377d751f7eab19adf60544e5303ac802411f561123c22`.
The local working tree also contained uncommitted producer changes, so repeat
this comparison on the final clean committed source graph.

The shared-probe offline test passed 1/1; its retained log
`.evidence/chrome158/live-mutation-offline-commit.log` SHA256 is
`a5863400be1cd00e8b4d4bc34166d1ae30dfc95c8882d8136d63d4a8be630077`.
Chrome used the same process-local network-deny/localhost-and-Unix-socket sandbox
as [the network capture](chrome158-network-local.md); Chromium-descendant egress
denial has not independently been proven.

This result covers a single text-free light-DOM/inline-style document. The native
comparison consumes the V8-mutated live Tree without serialization, but does not
compare native screenshot pixels. It does not establish shadow DOM, iframe,
external CSS, full-page rendering, downstream consumer or network parity.
