# Local npm consumer and parser release checks

The exact release package scripts ran in an isolated branch from 0086c1875, with no source/test/configuration changes, dependency installation, native/WASM rebuild, remote CI or publishing. Each command exited 0:

| Script | Result |
|---|---|
| npm run test:jest | 2 suites, 3 tests pass; zero failures |
| npm run test:vitest | 9 files, 32 tests pass; zero failures |
| npm run conformance | 57/57 files clean; 1,782 pass, zero failures/errors; 9 existing skips; 100% of evaluated fixtures |

Both consumer scripts also passed the unchanged native and nodejs-WASM CSS payload ABI/version prerequisite. These runs used Node 26.11.0 on Darwin arm64, Jest 29.7.0 and Vitest 4.1.11. The manifest records the installed React/RTL/user-event versions, source/fixture hashes and available reused payload hashes. That payload inventory is not a claim that every optional payload was loaded or rebuilt. Parser conformance is the native harness's exact retained html5lib corpus and skip policy; no additional WASM-parser, foreign-platform or runner-version claim is made.

Jest emitted a nonfatal haste-map warning because generated pkg/package.json and pkg-css-web/package.json both use the package name turbo-dom-parser. Its two suites and three tests still passed. The warning remains in the raw log; it was not hidden, and no unrelated configuration or package metadata was changed to silence it.

A process-scoped caffeinate -i assertion covered the three sequential commands. The closed UTF-8 archive retains the exact runner, all raw command output and their invocation/status summary. Source identity was checked unchanged before this docs-only receipt. Existing supported-host artifacts were reused to avoid conflicting native builds with packaging work. No product failure required a fix.
