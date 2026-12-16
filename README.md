# turbo-dom

A DOM and rendering toolkit for JavaScript tests and native Rust apps.
The npm package supplies a DOM environment for Vitest and Jest, backed by a
native Rust HTML parser with a WASM fallback. Rust crates add the DOM, layout,
painting and a V8 browser environment.

Release **0.8.11** (unreleased). Package availability and platform validation are tracked by
the release workflow.
See [0.8.11 release notes](docs/RELEASE-v0.8.11.md) and the [changelog](CHANGELOG.md). Release validation is still in progress.

Used by [turbo-test](https://github.com/miaskiewicz/turbo-test),
[turbo-html2pdf](https://github.com/miaskiewicz/turbo-html2pdf) and
[turbo-surf](https://github.com/miaskiewicz/turbo-surf).

## Install for Vitest or Jest

```sh
npm install -D @miaskiewicz/turbo-dom
```

```ts
// vitest.config.ts
import { defineConfig } from 'vitest/config';
import { createRequire } from 'node:module';

const environment = createRequire(import.meta.url)
  .resolve('@miaskiewicz/turbo-dom/environment/vitest');

export default defineConfig({ test: { environment } });
```

```js
// jest.config.cjs
module.exports = { testEnvironment: '@miaskiewicz/turbo-dom/jest' };
```

The adapters install `window` and `document`. React Testing Library, user-event,
Radix UI and Headless UI are covered by the repository's compatibility fixtures.
Scoped Vitest environments use the resolved file path shown above.

## Use without a test runner

```js
import { createEnvironment } from '@miaskiewicz/turbo-dom/runtime';

const env = createEnvironment(
  '<!doctype html><body><main id="app">Hello</main></body>',
  { url: 'https://example.com/' },
);

const app = env.document.querySelector('#app');
app.textContent = 'Updated';
env.reset();
```

For parse-only use, the package exports `parse`, `parseBuffer` and
`parseFragment`. Parser selection is independent of the DOM/CSS backends.
Release packaging targets native parser/CSS addons for Linux x64 glibc/musl,
Linux arm64, macOS arm64 and Windows x64, with a WASM path for other hosts.
The 0.8.11 exact-source platform and distribution matrix is still pending; a
local macOS build does not verify the other targets. See [npm options and limits](docs/NPM-USAGE.md)
for explicit parser selection and browser/bare-V8 setup.

## DOM and CSS backends

<a id="dom-backend-selection"></a>
<a id="experimental-css-backend-selection-v088-development"></a>

**The npm DOM uses JavaScript wrappers and defaults to JavaScript CSS.** A
qualified optional native HTMLCollection host can supply real platform-object
wrappers; it does not select the Rust DOM. The native parser does not imply
a native DOM. `domBackend: 'rust'` has no Node host port and fails at setup.
The native V8 DOM used by embedders is the separate browser-env crate.

Since v0.8.10, Rust computed style is available while retaining the npm JS DOM:

```js
const env = createEnvironment(html, { cssBackend: 'rust' });
```

Vitest/Jest pass the same option through `environmentOptions.turboDom` and
`testEnvironmentOptions.turboDom`, respectively. Missing selected Rust CSS
capabilities fail explicitly. Rust CSS remains opt-in; performance parity is not
claimed. Advanced result/request protocols are documented in the
[npm guide](docs/NPM-USAGE.md#rust-css-protocols).

## Rust crates

| Crate | Purpose |
|---|---|
| [turbo-dom](crates/turbo-dom/README.md) | DOM tree, selectors, CSSOM and cascade |
| [turbo-dom-layout](crates/turbo-dom-layout/README.md) | Layout, fonts, images and CSSOM-View geometry |
| [turbo-dom-raster](crates/turbo-dom-raster/README.md) | Screenshots, regions, component scenes and retained repaint |
| [turbo-dom-browser-env](crates/turbo-dom-browser-env/README.md) | Native V8 DOM, forms, events and host APIs |
| [turbo-dom-v8](crates/turbo-dom-v8/README.md) | Independently versioned, generated V8 fork |

```toml
[dependencies]
turbo-dom = "0.8"
```

```rust
use turbo_dom::Dom;

let dom = Dom::parse("<main><p class=card>Hello</p></main>");
let cards = dom.tree.query_selector_all("p.card");
```

The v0.8.11 native graph retains Chrome 158/V8 15.8.62.31 with matching explicit
SDK/bindings. The published 150.4.2 fork is not a substitute. Packaging and source
identity are covered in [the build guide](docs/BUILDING.md) and
[dependency architecture](docs/CONSOLIDATION.md).

## New in v0.8.11

This release improves npm fragment ownership, screenshot viewport and media
handling, logical CSS sizing, event and codec behavior, and bounded SVG and
canvas paths. It adds scoped transformed fixed-owner layout and frame/layer
evidence. These have explicit limits and host evidence requirements; the
[release notes](docs/RELEASE-v0.8.11.md) link the remaining v0.9.0 work.
DOM work adds per-document [standard/Chrome policy](docs/DOM-CONFORMANCE-MODES.md),
private tree/attribute backing, real token-list and legacy/table interfaces,
clone/import fixes, and targeted traversal, collection and event corrections.
The default policy selects this build's recorded Chrome profile; `spec` selects
current-standard rules for the registered differences. Neither is full DOM parity.

`collectionBackend: 'auto'` uses the optional HTMLCollection payload only on its
exact admitted Node/macOS build with the built-in native parser. Other hosts,
WASM and injected parsers keep the JS path. Observable also activates only with
an actual native parser and matching genuine host; default WASM and unsupported
hosts keep their fallback. `observable:false` disables it.
The ABI147 Promise host requires known pointer-compression and sandbox flags
of zero before loading the Promise addon. The collection host additionally requires its
exact Node/V8 build and macOS arm64 target; its encoded macOS 13.5 minimum is
not an execution result for every supported OS. See [npm capability limits](docs/NPM-USAGE.md#optional-native-hosts)
and the [separate release inventories](PUBLISHING.md#optional-native-host-release-inventories).

The [sealed `1b6451543` five-run measurement](docs/evidence/dom-conformance-v0.8.11/full-mode-1b6451543/README.md)
completes 401 variants in Chrome and both candidate modes. Both npm and Rust
Chrome modes match all 47,048 raw oracle statuses, including 319 shared WPT
failures. Each spec run retains 46,856 PASS and 192 exact EXPECTED FAIL as raw
failures. Raw matching is not full host or browser parity: each qualified
comparison leaves 15 variants uncomparable and retains provisional hosts.

This result uses Node 26.11.0/macOS arm64 with admitted default native hosts and
the native Rust browser-env build on that machine. Other Node versions, WASM and
foreign platforms are outside that result. The green live gate used concurrency
two; its initial two Range deadline failures at unchanged limits remain in the
archive. Broader host/mutation, platform, package and consumer checks stay open;
see the [release checklist](docs/RELEASE-v0.8.11.md#work-checklist). Later collection
packaging and Promise build-configuration admission changes are outside that
frozen source; their local checks do not replace the exact-head release gates.
Use the [evidence index](docs/DOM-CONFORMANCE-EVIDENCE.md) for retained proofs
and archived interim summaries, and the [reusable harness](harness/dom-wpt/README.md)
for current test commands.

## New in v0.8.11

The release adds explicit standard/recorded-Chrome DOM policy, genuine bounded
npm collections and private tree state, logical CSS sizing, source-proven fixed-owner
flex/grid profiles and native layer/text/frame/clip evidence. Raster receipts cover
selected alpha and sampled opaque overwrites under explicit profiles. Browser-env
adds guarded event conversions, bounded OffscreenCanvas/VideoFrame sources and
admitted data-URL PNG pixels with lifecycle checks. General visibility, media
providers and unsupported layout/paint profiles remain outside those contracts.

The [451-source interim WPT packet](docs/evidence/dom-conformance-v0.8.11/post-guard-08859b401/README.md)
belongs to `08859b401`; the earlier 401-variant packet belongs to `1b6451543`.
Neither validates later source or the final release candidate. See the
[release notes](docs/RELEASE-v0.8.11.md), [migration guide](docs/MIGRATION-v0.8.11.md)
and individual crate guides for exact limits and pending release checks.

## Earlier v0.8.10 changes

- **Chrome 158 surface add-on (#618):** an opt-in browser-env profile exposing
  the DOM/canvas members new in Chrome 158, ordered by a key-order profile
  overlay; the default prototype-order profile remains Chrome 156. Shared fixes
  apply in both profiles.
- **Browser-env standard interfaces:** `NodeIterator`/`TreeWalker`/`NodeFilter`,
  `ResizeObserver`/`IntersectionObserver`, `URL`/`URLSearchParams`,
  `Path2D`/`CanvasGradient`/`CanvasPattern`, `TextEncoder`/`TextDecoder`, the
  per-element SVG and CSS at-rule interfaces, `VisualViewport` and
  `HTMLModElement` — each verified against a real Chrome 158 control.
- **Parser hardening:** iterative deep clone and node count (no stack overflow on
  deeply nested input), and the attribute count widened past 65535.
- **rtdom performance:** a shared `getComputedStyle` map, version-cached
  `getElementById`, and allocation-free sibling/`is_html`/`create_element` paths.
- **Conformance, matched to Chrome 158:** `customElements.define` grammar and
  error types, `hsl()` clamping, `:required`/`:optional`, event dispatch, and the
  observer/location/TextDecoder/SVG-constant fixes.

Native browser-env also gains real local SVG shape geometry (#647), corrected
CSS rule assignment forwarding and Event constructor contracts (#649). See the
[geometry contract](docs/SVG-GEOMETRY.md) for supported queries and remaining work. Bare no-layout realms
also expose numeric zero-valued client/scroll metrics and a 16 ms animation-frame
fallback; hosts retain their real layout and frame providers. Traversal callbacks
now preserve Chrome's receiver and conversion-reentry rules (#655).

The [changelog](CHANGELOG.md) records the detailed fixes; the
[archived release record](tools/parity/README.md#historical-checkpoint-notes) retains its original validation notes,
and the [migration note](docs/MIGRATION-v0.8.10.md) covers packed-parser and Rust field-type changes and
the behaviors now matched to Chrome.

## Limits

The npm DOM has synthetic geometry rather than a full layout engine. Its default
JS computed style is a partial cascade; optional Rust CSS does not add native
layout to Node. Native layout/painting live in the Rust crates. Component capture
retains full-page context, and retained repaint still prepares full style/layout.
Unsupported features and resource limits remain explicit. See
[npm limits](docs/NPM-USAGE.md#limits) and the crate-specific API contracts.

## Benchmarks

Native V8 DOM, npm CSS, parsing and layout measure different paths. Use the
[current performance guide](docs/PERFORMANCE.md) for exact workloads, release
identities, wall/CPU results and qualifications. Historical microbenchmarks do
not establish present-day application speed or Rust/JS CSS parity.

## Feature flags

Bundled fonts and hyphenation are on by default for layout; codecs, GPU/text
backends and host/profiling interfaces have separate flags. See the
[full feature matrix](docs/BUILDING.md#feature-flags).

## Development

```sh
npm install
npm run build && npm run build:css
npm run test:cov
```

[Building and gates](docs/BUILDING.md) covers Rust/WASM/native setup, all test
matrices and manual CI. [Agent instructions](docs/AGENTS.md) cover reviewed helper
scripts. [PUBLISHING.md](PUBLISHING.md) is the release checklist; tagging and
publishing require explicit approval.

## License

[MIT](LICENSE).
