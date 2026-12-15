# Source-pinned host inventory

`host-manifest.mjs` inventories the frozen 401 DOM source/variant pairs. It requires a fresh `battery-plan.mjs --wpt ROOT --preflight --full` output, the frozen selection, and a JSON artifact map. It rechecks current routes, recomputes resource preflight and file hashes, hashes each route worker and specified artifact, and records the clean implementation tree. It fails on missing routes, changed closure, source drift, artifact drift during collection, or a dirty tracked checkout. Every host entry remains `unproven`.

The artifact map has exactly these keys: `npmParser`, `npmCss`, `native`, `nativeDocument`, `nativeClassic`, `nativeAsync`, `chrome`, and `playwright`. Values are absolute paths to existing files, except `playwright`, which is the package directory. The inventory hashes that directory recursively and rejects symlinks. It hashes the current Node executable automatically. Binary-to-source provenance, npm dependency closure, `NODE_OPTIONS`, and other environment effects are **not verified** by these hashes. The npm binary paths are supplied candidates; this inventory does not prove which binding a worker actually loaded. The native and npm binaries must be built and independently attested before they can support a final-build claim.

```sh
node harness/dom-wpt/host-manifest.mjs --wpt ROOT --frozen FROZEN.json \
  --preflight PREFLIGHT.json --artifacts ARTIFACTS.json --output INVENTORY.json
node harness/dom-wpt/host-manifest.mjs --wpt ROOT --frozen FROZEN.json \
  --preflight PREFLIGHT.json --artifacts ARTIFACTS.json --verify INVENTORY.json
```

Verification re-derives the complete inventory and requires byte-for-byte equality. Run it from a clean checkout after the generator is committed; untracked runtime or harness code, JSON, WASM and native modules are refused. The preflight must name that same source commit. The input files are hashed in the inventory. Resource closure follows the existing preflight's tracked-resource model; dynamic browser loading and host semantics still need independent proof. A route group and a ready preflight do not certify a fixture, its assertions, or its host.
