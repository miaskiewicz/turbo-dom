# Migrating to turbo-dom v0.8.10

Consumer-facing changes on `release/0.8.10` relative to v0.8.9. The release is
additive and conformance-focused; most consumers need no action.

## No action for most consumers

- The Chrome 158 surface add-on is opt-in (`install_chrome158_surface`) and the
  default browser-env build is unchanged (Chrome 156). Not installing it changes
  nothing.
- The new browser-env standard interfaces (traversal, observers, `URL` /
  `URLSearchParams`, `TextEncoder` / `TextDecoder`, canvas objects, per-element
  SVG and CSS at-rule interfaces, `VisualViewport`, `HTMLModElement`) are
  additive — they appear where they were previously absent.
- The parser and rtdom performance changes are internal.

## One ABI note (npm): keep native, WASM and JS at one version

The SoA parse buffer widened its per-node attribute count from `u16` to `u32`
(38 bytes/node). The native addon, the WASM packages and the JS runtime buffer
reader all move to 0.8.10 together, so a normal `@miaskiewicz/turbo-dom` install
is consistent. Only a setup that pairs a 0.8.10 JS runtime with a pre-0.8.10
parser addon (or vice versa) would mis-read the buffer — pin a single version.
The Rust CSS artifact loader likewise requires an exact 0.8.10 artifact.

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
