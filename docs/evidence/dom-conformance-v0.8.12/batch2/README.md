# Codec batch: #685 and #690

The original native minimal ISO-2022-JP case was red. The former history path
replayed already-consumed escape bytes. The shared engine now distinguishes
Chrome's whole-chunk Unicode/ISO-2022-JP error handling from unread-byte recovery
in the other legacy decoders. No prefix history is retained. A long stream test
checks bounded state and a separate live decoder throughout recovery.

The pure Rust engine lives behind the core crate's optional `text-codec` feature.
Native browser-env and the native/WASM parser bindings use that same state.
npm supplies a lazily created, privately branded decoder class per Window.
Strict mode drops state after fatal errors; Chrome mode retains it. Other
nonfatal codecs delegate to the captured host after BufferSource conversion.
The original host classes and prototypes are unchanged.

Independent pinned Chrome records 31 original sequences plus 74 new recovery
controls and 20 input controls, including all 64 ISO escape partitions. The native tests replay both
profiles in Window and real native worker contexts. npm replays both profiles
with the real native and WASM bindings. Genuine cross-window borrowed calls,
forged receivers, shared/view offsets, detached inputs, option errors, host
absence and canonical CSS admission are tested.

A new WASM test caught generated label/string glue consulting guest-replaced
string methods. Labels now cross as bytes and output is returned as a JS value;
the generated helper no longer needs those string-copy paths. No host prototype
is patched to manufacture success. The generated WASM helper is still trusted
bootstrap infrastructure; this evidence does not assert immunity to arbitrary
loader or memory tampering.

The reusable WPT adapter runs four pinned Window variants / 57 subtests.
Each strict run requires 57 PASS. Each Chrome run requires 53 PASS plus exactly
four observed XFAIL signatures: three BOM resets and fixed shared input. XPASS, a different
error, timeout or inventory drift fails. Native and both npm parsers are covered.
Worker META variants are not counted as WPT passes. No Encoding test is added
to the DOM-only denominator. Raw results are in the sibling harness evidence.

`coverage.json` gives actual tool counts and limits. Core unit line and mapped
branch coverage is 100%; Node/V8 reports 100% lines/functions/mapped branches for
the npm decoder module. Rust regions are 261/262, with one unexecuted capacity
error propagation micro-region. The overflowing planner and real fallible
allocation failures are tested without exhausting the machine. FFI has real
Node/WASM boundary tests, not an invented Rust unit coverage percentage.

All builds use the existing V8 fork and the unchanged reviewed Chrome158 SDK.
This batch does not update a fork, publish artifacts, close GitHub issues or
claim completion of the other v0.8.12 work. Exact local source and artifact hashes
are recorded separately when the branch is frozen.

The input control also exposed detached and resizable-buffer differences. Both
runtimes now treat detached fixed input as empty and reject resizable/growable
backing before reading options. The native nonfatal UTF-8 fast path re-reads its
real byte length after option conversion, so detachment there cannot become
replacement text. Fixed shared input has its own independent documented profile
decision; strict follows AllowSharedBufferSource while pinned Chrome rejects it.
The original shared-buffer WPT and isolation headers remain unmodified.
