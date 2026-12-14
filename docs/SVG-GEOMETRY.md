# Native SVG geometry

The V8 browser environment computes local geometry for `path`, `rect`, `circle`,
`ellipse`, `line`, `polyline` and `polygon`. This does not change the npm JS
runtime's separate geometry implementation.

## Supported queries

`getTotalLength`, `getPointAtLength`, `getBBox`, `isPointInFill` and
`isPointInStroke` use native paths and curve math. Shape lengths resolve supported
CSS lengths, including physical units, em/rem, percentages and calc expressions.
Presentation attributes participate below stylesheet and inline declarations.
Stroke queries account for caps, joins, miter limits and dash patterns. Numeric
`pathLength` calibrates dash lengths and offsets; it does not change the path
length or point-at-length APIs. Dash lengths and offsets support physical units,
em/rem, supported calc expressions and bounded custom-property substitution.
Percentages use the normalized diagonal
of an explicit, valid SVG viewBox or the host layout's outer SVG content box.
Nested SVG dimensions resolve against the parent user-space viewport. A
percentage without a known basis, or a unit that cannot be resolved, throws
`NotSupportedError` for stroke hit queries. CSS path
`d:path(...)` supports bounded custom-property substitution, including inherited
values, fallbacks and cycles. Registered properties or animated custom properties
that cannot be resolved safely throw `NotSupportedError`; full stylesheet layer
rollback remains open.

`getCTM` composes supported SVG transform attributes, CSS matrices and viewport
mappings. Some CSS transform origins and relative viewport lengths remain
unsupported. An embedder may set `layoutSVGScreenCTM(element)` on the engine
namespace to return `[a, b, c, d, e, f]` in screen coordinates. The host
must account for display state and hidden viewport ancestors. Without that seam
`getScreenCTM` retains the identity fallback. Turbo Surf supplies this seam for
a single main-document SVG viewport with unscrolled, untransformed HTML ancestors.
Frames, nested SVG viewports, shadow trees and unsupported CSS transforms still
use the fallback.

An embedder may set `layoutSVGTextQuery(element, operation, arguments)` on the
engine namespace. It returns a number for count, length, rotation and hit-index
queries; `[x, y]` for character positions; `[x, y, width, height]` for character
extents and `getBBox`; and performs `selectSubString` and returns a non-undefined value for that operation. Index
arguments are already converted to unsigned 32-bit integers; `getCharNumAtPosition`
receives `[x, y]`. The host must apply SVG text shaping, layout, selection and
range errors. The host can return `undefined` when an operation is not certified;
the binding then uses its no-host behavior. Without this seam text methods
retain the existing no-layout stubs, with out-of-range errors for empty or
unrendered text. Simple rendered text without child elements or whitespace other
than ASCII whitespace reports its UTF-16 character count when text transforms and
text security are inactive. ASCII whitespace runs collapse and leading/trailing
whitespace is removed when the computed white-space mode supports it and the text
has no explicit `xml:space`. Inline
preformatted text and own `xml:space="preserve"` preserve ASCII spaces, tabs,
and line breaks; form feeds are omitted in preserved mode. Inline `pre-wrap` and
`break-spaces` preserve whitespace when the text contains a non-whitespace character. The paired Surf host serves source-mapped lengths,
positions, bounds and character hit tests only for the pinned Liberation Serif web font with default
descriptors and one URL source, direct ASCII alphanumeric text with one glyph per character,
integral sizes from 0 to 512px and coordinates within ±100000 (on a 1/64-pixel grid
for sizes of at least 3px; otherwise integral), scale 1 or 2, and no SVG viewBox, nested viewport, transforms or zoom. Other
faces, styles, scripts and selection remain unsupported.

Connected `g.getBBox()` unions group subtrees containing basic shapes, paths,
polylines and polygons. Single axis-aligned or axis-swapping `matrix`, `translate`
and `scale` attributes, and literal bounded integer quarter-turn `rotate` attributes with optional bounded integer centers, are supported when
coefficients, local bounds and intermediates are
integers within the exact float range. A leaf rectangle with no rounded corners and
untransformed ancestors also supports a single bounded integer affine matrix. It skips hidden descendants and zero-sized
rectangles, circles and ellipses; degenerate lines and paths may contribute a point.
Other descendants and transforms, subtrees over 1,024 elements or 64 levels, and
groups exceeding one million UTF-16 geometry/transform source units throw
`NotSupportedError`. The curve tolerances below also apply to group bounds.

Results use the shape's local user coordinates. `getBBox` is a shape box, not a
screen box or a stacked-layer visibility result. Hit queries require a genuine
SVG ancestor. Detached paths can calculate length; detached non-path shapes
reject length queries. A shape with `display:none` has an empty box and no hit.
Hidden ancestor behavior follows the paired Chrome controls; a geometric hit
alone does not prove that a page element can be clicked.

SVGPoint/SVGRect results have private state with branded prototype accessors.
Their fields are not own enumerable properties, so JSON serialization gives `{}`.
Float setters and point queries reject non-finite float values. Conversion order,
missing arguments, wrong receivers and dictionary side effects have regressions.

## Bounds and accuracy

Path parsing is iterative, including repeated close commands. A query accepts at
most 1,000,000 UTF-8 bytes of path source and 100,000 dash periods. Dash lists
are limited to 4,096 entries, one million characters and 64 nested parentheses.
Exceeding a budget throws `NotSupportedError`. Native curves use bounded
adaptive subdivision. For `path` elements with bounded cubic or quadratic commands,
length and point-at-length queries use float-normalized adaptive traversal. On
macOS ARM64 this also covers bounded elliptical arcs. Unverified inputs retain
the prior curve path. On that platform, path queries cap arc commands at 4,096.
Traversal caps subdivision work at one million steps and normalized source at two
million bytes.
Used shape lengths clamp to Blink's measured finite range of ±33,554,428.

The committed Chrome 158 cases allow 0.8% tolerance for curved lengths and 0.02
local units for selected arc points/bounds. Those are regression tolerances for
measured cases, not a global precision guarantee or exact Blink curve behavior.

## Controls and remaining work

[The probe](../crates/turbo-dom-browser-env/src/svg_geometry_probe.js) and
[Chrome 158 control](../crates/turbo-dom-browser-env/src/svg_geometry_chrome158.json)
cover real shapes, conversion, inherited paint, detached/hidden cases, malformed
paths and overflow. Native geometry tests also cover bounded parsing and empty
or zero-length paths. The [dash control](../crates/turbo-dom-browser-env/src/svg_dash_units_chrome158_v2.json)
covers font and percentage lengths, offsets, custom properties and path-length calibration. The
[viewBox control](../crates/turbo-dom-browser-env/src/svg_invalid_viewbox_chrome158_v3.json)
records invalid separators and whitespace. The [host viewport control](../crates/turbo-dom-browser-env/src/svg_host_viewport_chrome158_v4.json)
covers outer and nested SVG viewport sizes. The collector is
`crates/turbo-dom-browser-env/scripts/chrome158-surface-chrome-control.mjs`;
pass explicit `--chrome`, `--probe` and `--out` paths.

[Issue #650](https://github.com/miaskiewicz/turbo-dom/issues/650) tracks
text/group boxes, remaining CTM/screen transforms, SVGMatrix and animated lengths, exact
curve contracts and remaining units/CSS path/dash support. Layout, screen
coordinates and iframe transforms still need the embedder's geometry pipeline.
This work does not establish a cause or fix for the earlier unrecorded turbo-surf
animation crash.
