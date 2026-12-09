# #616: conservative clean read lifecycle

The five existing browser-env Fast API reads can skip reaction-frame creation,
mutation/media delivery and ownership reconciliation after proving no work is
pending. This is a Rust-only change. It uses the same pinned V8 15.8.62.31 SDK and
adds no C++ patch, new fast getter, external reference or callback ABI.

The proof reads native state directly, rather than maintaining a second dirty
bit at every mutation producer. It checks GC/sweep epochs and deferred ownership
pins/calls, the current radio-owner scan's document/version, pending media steps,
active custom-element reaction frames, ownership dirty flags and undelivered tree
mutation batches in every registered document. A saved document with checked
radios forces the full path: the existing scan cache certifies only one current
document/version. Even an empty enclosing reaction frame forces the full path.

CallbackScope, TryCatch, termination checks and local document pins remain.
A clean read does not create deferred wrapper Globals because it cannot move a
wrapper between ownership components. After the body, caught exceptions,
caught/active termination, GC or newly pending work restore the full epilogue.
The original exception is retained while that epilogue runs. Only the five
non-reentrant read bodies may use this helper; a mutator or callback-producing
body needs the full lifecycle.

The guarded reads are hasAttribute, hasChildNodes, cssom_epoch, style_state_epoch
and cssom_structure_epoch. The proof scans saved documents, so it is O(documents)
per read. It deliberately trades some opportunities for a directly checkable
correctness condition. The benchmark includes 1, 8 and 32 no-radio documents;
it does not certify performance on every application or on foreign-radio worlds.
Queued JavaScript observer notification microtasks are still left to the host's
microtask checkpoint, as with the original native read boundary.

## Validation

The first test failed with 100 native lifecycle flushes for 100 optimized clean
reads; the implementation reduces that to zero. Seven focused tests cover an active
observer with no records, current/foreign pending batches after a host ownership
flush, adoption, deferred-only pins, large-tree deferred calls, media-only steps, nested reaction frames,
current and saved foreign-radio owners, GC during the read body, ordinary thrown
errors, and termination retained by an older catch after a newer host catch
cancels the isolate. Existing fast-call brand, stale wrapper, GC/reaction,
extra-argument, computed-style reachability and termination controls also run.

The changed-production branch gate compares against `a186b5a7`. It combines LLVM
Rust data with Istanbul JS data. The perf cohort uses raw production JS with LLVM
still enabled: Istanbul changes V8 optimization/reachability, so it is unsuitable
for asserting entry into a Fast API callback. Every other Chrome cohort retains
Istanbul instrumentation. The gate excludes test code, including the EOF test
modules in document_stream.rs and mutations.rs.

The final gate passes **44/44 changed production branches (100%)** since the
stated base. The full host-internals browser library passes **1,191 tests with
7 ignored**. Strict library/example Clippy and version sync pass. The
[source-hashed receipt](fast-api-clean-616.json) retains the exact controls and
benchmark rows.

## Production-linked timing

`fast_read_bench` links the normal library, with no cfg(test) counters or Istanbul.
Paired processes toggle V8 --turbo-fast-api-calls / --no-turbo-fast-api-calls while
using the same executable, optimized JavaScript wrapper and input. Startup,
document creation, 10,000 read warmups and three 100,000-call loop warmups are
outside timing. The named runReads(count) loop is explicitly optimized before
timing; both the read and loop are checked optimized, with the loop checked again
after timing. The timed script is a precompiled call to that already-hot loop.
Seven ABBA pairs per document count reduce order bias.

The V8 15.8 optimization check uses kOptimized bit 3, not the historical bit 4;
[the pinned enum](https://github.com/v8/v8/blob/15.8.62/src/runtime/runtime.h#L1148)
names bit 4 Maglev. The smoke runs report status 41 (optimized TurboFan).

```sh
# First supply the four hash-verified SDK variables used by normal builds.
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/.evidence/fast-read-target}"
mkdir -p .evidence
CARGO_PROFILE_RELEASE_LTO=false cargo build -p turbo-dom-browser-env \
  --release --example fast_read_bench
python3 scripts/benchmark-clean-fast-reads.py \
  --binary "$CARGO_TARGET_DIR/release/examples/fast_read_bench" \
  --out .evidence/clean-fast-reads.json \
  --build-description 'release opt-level=3, LTO disabled; normal library, no test instrumentation'
scripts/parity-coverage.sh a186b5a7 .evidence
```

## Matched old-code comparison

The primary performance result compares **old-fast at a186b5a7** to
**candidate-fast**, with Fast API enabled in both. The baseline is a detached
persistent checkout with no tracked changes; only the byte-identical benchmark
example was copied into it. Both use the same verified SDK, opt-level 3 with LTO
disabled, and the same hot-loop procedure. Immutable copies of both executables
are hashed in the receipt.

Seven ABBA pairs at each size give median paired elapsed-time reductions of
**17.249% for 1 document** and **11.184% for 32 documents**. All 14 pairs favor
the patch. Median round times are 111.07 vs 134.00 ns/read for 1 document and
154.42 vs 175.24 ns/read for 32 documents (candidate vs baseline). The read and
loop statuses are 41 throughout. Host snapshots show background VM/OS activity;
they do not prove an idle host for the entire run.

After preparing the same benchmark source, SDK and generated crates in the
baseline checkout, preserve its binary separately and run:

```sh
python3 scripts/benchmark-clean-fast-reads.py \
  --binary /persistent/candidate-fast-read \
  --baseline-binary /persistent/baseline-fast-read \
  --documents 1 32 --out .evidence/matched-fast-reads.json \
  --build-description 'matched source and SDK; release opt-level=3, LTO disabled'
```

The secondary same-binary fast-enabled/disabled comparison shows a 56–63% gap;
**that is not this patch's gain**. Different warmup/optimization methodology also
prevents attributing that total gap from the historical 0.5–1.4% feasibility
numbers. Use the matched old-fast/candidate-fast result for attribution.

This is a local steady-state microbenchmark, not an end-to-end application
speedup. The checked subset has no queued work and no saved document with checked
radios. Dirty and uncertain cases keep the full boundary. Earlier cold-loop or
test-binary exploratory timing is not the final performance receipt.
