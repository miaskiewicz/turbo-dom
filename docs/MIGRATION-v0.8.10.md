# Migrating to turbo-dom v0.8.10

Consumer-facing changes on `release/0.8.10` relative to v0.8.9. The release is
additive and conformance-focused; most consumers need no action.

## No action for most consumers

- The Chrome 158 surface add-on is opt-in (`install_chrome158_surface`) and the
  default prototype-order profile remains Chrome 156. Shared conformance fixes
  apply in both profiles.
- The new browser-env standard interfaces (traversal, observers, `URL` /
  `URLSearchParams`, `TextEncoder` / `TextDecoder`, canvas objects, per-element
  SVG and CSS at-rule interfaces, `VisualViewport`, `HTMLModElement`) are
  additive — they appear where they were previously absent.
- Most parser and rtdom performance changes are internal; the explicit SoA field-type change below needs attention for direct Rust users.

## One ABI note (npm): keep native, WASM and JS at one version

The SoA parse buffer widened its per-node attribute count from `u16` to `u32`
(38 bytes/node). The native addon, the WASM packages and the JS runtime buffer
reader all move to 0.8.10 together, so a normal `@miaskiewicz/turbo-dom` install
is consistent. Only a setup that pairs a 0.8.10 JS runtime with a pre-0.8.10
parser addon (or vice versa) would mis-read the buffer — pin a single version.
The Rust CSS artifact loader likewise requires an exact 0.8.10 artifact.

## Rust SoA field type

`turbo_dom::core::Soa.attr_count` is now `Vec<u32>` rather than `Vec<u16>`.
Code constructing, destructuring or assigning that field must use `u32` counts.
Conversions to indexes must retain their normal bounds checks. No public item
was removed, but this field-type widening is a Rust source compatibility change.

## Behavior now matching Chrome (previously lenient)

These are conformance fixes; code that relied on the prior, non-Chrome behavior
may observe a change:

- `customElements.define()` now rejects an invalid custom-element name
  (`SyntaxError`), a reused constructor or already-used name
  (`NotSupportedError`), and a non-constructor — arrow / async / generator /
  bound-without-prototype (`TypeError`) — with Chrome's messages.
- `ResizeObserver` / `IntersectionObserver` `observe()` throw a `TypeError` for a
  non-Element target, and a wrong receiver throws `Illegal invocation`, as Chrome
  does.
- `TextDecoder.decode()` on a detached buffer returns `""` (was a throw).
- `window.location.port` is normalized (the scheme's default port is dropped and
  leading zeros are stripped) and the scheme is lowercased.
- `hsl()` saturation and lightness are clamped to `[0%, 100%]`.

No Rust crate public API was removed or renamed.

## Native SVG geometry and CSS rule behavior

Shape geometry now computes real local values rather than placeholders.
`getPointAtLength()` requires an argument; non-finite numeric inputs throw.
Detached non-path shapes reject length queries, while detached paths can compute
length. SVGPoint/SVGRect expose prototype accessors rather than own data fields.
Use their named fields rather than object spread or JSON serialization. See
[the geometry contract](SVG-GEOMETRY.md) for supported shapes and limits.

CSSStyleRule.cssRules is readonly. CSS style/media assignments now use the
forwarded target property, including its conversion and setter behavior.
`reportError` can be called but cannot be constructed.

CSS property assignments that leave the parsed declaration unchanged no longer
queue style-attribute records. This includes equivalent numeric spelling and
shorthand expansions. Explicit `style.cssText = ...` and
`setAttribute("style", ...)` still emit, including equal-string writes.

## Bare no-layout metrics and traversal callbacks

Missing client/scroll metrics now read as numeric zero in bare native realms.
Hosts that supply layout should keep overriding these configurable descriptors.
The default frame fallback is paced at 16 ms; a host-supplied frame provider is
preserved. Invalid callbacks now throw synchronously.

TreeWalker/NodeIterator function filters receive undefined as their callback
receiver (sloppy functions use their own realm's global object). Their active flag
stays set through result conversion, so reentry from `valueOf` throws
InvalidStateError. Callable HTMLDDA filters are accepted.
