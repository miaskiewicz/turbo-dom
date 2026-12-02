# turbo-dom

A DOM and rendering toolkit for JavaScript tests and native Rust apps.
The npm package supplies a DOM environment for Vitest and Jest, backed by a
native Rust HTML parser with a WASM fallback. Rust crates add the DOM, layout,
painting and a V8 browser environment.

Release **0.8.8** is prepared on `release/0.8.8`. Publication is pending the
release workflow; the version bump alone does not establish registry availability.
See [what is new](docs/FEATURES-v0.8.8.md) and [release status](docs/RELEASE-v0.8.8.md).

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
Native addons cover Linux x64 glibc/musl, Linux arm64, macOS arm64 and Windows
x64; other platforms can use WASM. See [npm options and limits](docs/NPM-USAGE.md)
for explicit parser selection and browser/bare-V8 setup.

## DOM and CSS backends

<a id="dom-backend-selection"></a>
<a id="experimental-css-backend-selection-v088-development"></a>

**JavaScript is the npm DOM and CSS default.** The native parser does not imply
a native DOM. `domBackend: 'rust'` has no Node host port and fails at setup.
The native V8 DOM used by embedders is the separate browser-env crate.

The v0.8.8 candidate offers Rust computed style while retaining the npm JS DOM:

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

The v0.8.8 native graph uses Chrome 158/V8 15.8.62.31 with matching explicit
SDK/bindings. The published 150.4.2 fork is not a substitute. Packaging and source
identity are covered in [the build guide](docs/BUILDING.md) and
[dependency architecture](docs/CONSOLIDATION.md).

## New in the v0.8.8 candidate

- **npm compatibility:** URL/base lifecycle, NodeFilter, label activation,
  checkVisibility and parser compatibility modes.
- **Native browser environment:** V8 158, host completion/timezone hooks,
  safe Fast API paths, document streams, focus-removal and selector reentry fixes.
- **Native rendering:** bounded page-region paint, context-preserving component
  scenes, exact visual comparison and transactional retained repaint tiles.

[The feature guide](docs/FEATURES-v0.8.8.md) maps every release milestone ticket to
its API, scope and supporting docs. The [changelog](CHANGELOG.md) records detailed
fixes; [release notes](docs/RELEASE-v0.8.8.md) separate merged work from final gates.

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
