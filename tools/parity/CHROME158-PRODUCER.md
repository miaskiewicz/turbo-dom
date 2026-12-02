# Offline producer checks for Chrome 158

`chrome158_producer_gate.py` runs existing tests, without opening a browser or
contacting a network. It checks the fixed macOS arm64 SDK and Chrome 158 fixture
hashes, verifies the generated fork, refuses checkout changes and an existing output directory, limits
Cargo to one job and offline dependencies, requires nonzero test counts and no
ignored tests, records each command and log hash, and checks the generated source
and both workspace and generated-crate lockfiles again. The ignored generated
lockfile hash is recorded rather than inferred from the commit. Run in a reviewed
Cargo configuration: external Cargo config and toolchain files are not attested
by this gate. It rejects source-build and custom Rust flag overrides.
The fixed SDK hashes are specific to this build; a new SDK must be reviewed and
the harness updated before use. Run on the final commit with a warmed offline
Cargo cache and a separate target directory:

```sh
sdk="$PWD/crates/turbo-dom-v8/.download/target-158-mac-arm64/release/gn_out"
export RUSTY_V8_ARCHIVE="$sdk/obj/librusty_v8.a"
export RUSTY_V8_ARCHIVE_SHA256=c0fb08bd40b347ae58583c420193c9a1ef990221c58592d53b796fd2584d1665
export RUSTY_V8_SRC_BINDING_PATH="$sdk/src_binding.rs"
export RUSTY_V8_SRC_BINDING_SHA256=d9bd6f77bfcfc6910c68c13c6894b55c4f11773888a4fd786045a6de1fa055c0
export CARGO_TARGET_DIR="$PWD/crates/turbo-dom-v8/.download/target-agent-158"
python3 tools/parity/chrome158_producer_gate.py --out .evidence/chrome158/producer-gate-NEW
```

The 16 `rtdom_core_chrome` tests include 198 parsed documents, 833 selectors,
and 14 DOM API controls including insertion, removal, attributes and
serialization. The window-getter test runs on the actual V8 SDK and checks the
new Stable control against the unchanged old control. The navigator test checks
the consistency and probe hash of a recorded Chrome 158 UA/header fixture; it
does not run a consumer network stack. `fullscreen_chrome` exercises producer
static geometry against the existing Chrome **156** control, not Chrome 158.
It is independent of V8 and is not an end-to-end screenshot or live layout check.
The report explicitly leaves Chrome 158 rendering and network parity open.

The existing image and PDF parity harness can run the html2pdf corpora without
Surf, but needs html2pdf addons rebuilt against the intended producer graph and
only html2pdf inputs from the pinned commit. Its `fetch-inputs.sh` also fetches
Surf inputs, so do not use that script when Surf access is excluded. See
`tools/parity/README.md` for corpus and comparison semantics. None of these
producer checks substitutes for an actual Chrome 158 rendered-output control.

The full mutation sweep is separate and expensive. On the final clean commit,
`python3 scripts/mutation_sweep.py matrix --mode full --target all` emits the
complete 25-shard matrix; execute each listed shard with `run --target TARGET
--mode full --shard N --shards TOTAL --output ROOT/TARGET-N` using a distinct
output directory per shard, then run `aggregate ROOT --target all`. Keep the existing plan, counts, budgets, negative
controls and survivors. A pilot or the sweep's own self-tests is not a full
mutation result. Coordinate one compiler job before starting it.

The producer does not own the consumer's HTTP/TLS transport or network actor.
Network acceptance needs the downstream owner to capture actual Chrome 158 and
the rebuilt consumer against the same isolated local endpoint, and compare
headers and UA profiles as well as TLS and HTTP/2 fingerprints. No recorded
transport capture or downstream pass is created by this gate.
