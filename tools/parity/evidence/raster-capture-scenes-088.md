# v0.8.8 crop, snapshot diff and component scene acceptance

Issues: #581, #583 and #584. Efficient region painting (#582) remains separate.

## Integrated source

Release commit `467a0ce35a2342e7a19c2b1642a2da331fbf5425` contains:

- `4721f171`: correctness-first page regions and exact decoded snapshot diffs.
- `467a0ce3`: immutable full-context component/composed-source paint scenes.
- `5de28083`: the separately reviewed absolute containing-block correction.

The complete `crates/turbo-dom-layout` and `crates/turbo-dom-raster` trees are
byte-identical to candidate `56f7c8c966094dab46221d95ac1b4b41416e8b8f` tested in
[Linux candidate validation](https://github.com/miaskiewicz/turbo-dom/actions/runs/46379736800).
The temporary manual selector exists only on the candidate branch. It was not
merged into the release branch. This run establishes its four raster jobs, not
full release CI acceptance.

## Executed gates

Rust 1.98.0, original floors and timeout policies:

| Linux gate | Result |
| --- | --- |
| Existing raster lint/test feature job | Passed |
| Default LLVM coverage | 100%, 4,217/4,217 lines |
| JXL LLVM coverage | 100%, 4,243/4,243 lines |
| AVIF LLVM coverage | 100%, 4,357/4,357 lines |

Coverage jobs executed tests; these were not compile-only checks. The existing
AVIF child-process helper remains intentionally ignored in the parent test
inventory and is separately invoked by its corpus control. No new skip, floor,
timeout or tolerance change was used. The unchanged baseline also reproduced
the local macOS corrupt-AVIF timeout; that classification alone was not accepted
as candidate validation. The Linux candidate subsequently passed the full gate.

Local default layout coverage passed 99.8018% (20,142/20,182), including all
134 new paint-metadata lines. Local default raster coverage passed 100%; strict
Clippy, package formatting and configured complexity gates passed. Independent
source reviews cleared the component scene and containing-block changes.

## Capability boundary

Page regions are full paint followed by a crop, with explicit finite CSS-pixel
coordinates, outward device rounding, canvas clipping and allocation/error
contracts. They do not promise reduced full-page painting cost. Region SVG is
explicitly unsupported. Examples are `region_capture` and `visual_diff` in the
raster crate.

Visual diffs compare immutable decoded RGBA with explicit transparent-RGB and
mask policies at equal-sized pixel origins. Unequal dimensions are errors; no
threshold, perceptual score, padding, resampling or automatic alignment is added.
The utility returns captures, original positions, a diff image and exact metrics.
It does not infer live DOM/WAAPI state from serialized markup.

Component scenes retain complete layout context, source identities, resources
and shadow layers. Scene-bound opaque tokens reject foreign scenes. Selected
paint retains ancestor transforms, clips and opacity while suppressing unrelated
own paint. Closed-root inputs require trusted composed capture; no guest access
bypass is introduced. Unsupported native effects/geometry fail closed. The
independent Chrome controls are scoped static observations, not universal browser
or live-consumer pixel parity. See `crates/turbo-dom-raster/COMPONENT-SCENES.md`.

These are native Rust APIs. No new npm raster surface, independent component
layout, retained incremental repaint, or efficient-region cost claim is implied.
No PR, tag or publication was performed.
