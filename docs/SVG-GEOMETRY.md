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
A percentage without that basis, including nested SVG without a viewBox, or a
unit that cannot be resolved, throws `NotSupportedError` for stroke hit queries.
Nested SVG viewport sizes still need a user-space host seam. CSS path
`d:path(...)` supports bounded custom-property substitution, including inherited
values, fallbacks and cycles. Registered properties or animated custom properties
that cannot be resolved safely throw `NotSupportedError`; full stylesheet layer
rollback remains open.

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
adaptive subdivision.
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
records invalid separators and whitespace. The [host viewport control](../crates/turbo-dom-browser-env/src/svg_host_viewport_chrome158_v2.json)
covers outer SVGs without a valid or nonzero viewBox. The collector is
`crates/turbo-dom-browser-env/scripts/chrome158-surface-chrome-control.mjs`;
pass explicit `--chrome`, `--probe` and `--out` paths.

[Issue #650](https://github.com/miaskiewicz/turbo-dom/issues/650) tracks
text/group boxes, CTM/screen transforms, SVGMatrix and animated lengths, exact
curve contracts and remaining units/CSS path/dash support. Layout, screen
coordinates and iframe transforms still need the embedder's geometry pipeline.
This work does not establish a cause or fix for the earlier unrecorded turbo-surf
animation crash.
