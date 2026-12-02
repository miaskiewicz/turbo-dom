# Native property-interceptor experiment — 2026-12-02

One binary, one switch at a time; each candidate received three complete
ABBABAAB blocks, 24 measured full UI runs. All 48 retained runs passed the same
485 files / 7,526 tests with identical assertion-name inventory. Four workers,
fixed background-JIT policy, separate warmed caches and no measured callback
instrumentation. The runner is frozen turbo-test `35b102f582031bbac7fb8754be22bd418d97e55c`,
DOM base `478ea72d830317804b8da7a72006c196d833c96b`, V8 158, Rust 1.99.0.
The user explicitly approved this older coherent runner for this experiment.

| Change | Block | Wall change | Child CPU change |
|---|---:|---:|---:|
| No default named interceptor | 1 | -3.85% | -3.23% |
| No default named interceptor | 2 | -2.75% | -2.18% |
| No default named interceptor | 3 | -6.00% | -4.94% |
| Skip settled ownership scans | 1 | +0.36% | +0.15% |
| Skip settled ownership scans | 2 | -0.25% | -0.25% |
| Skip settled ownership scans | 3 | -0.56% | -0.45% |

Across the 24-run interceptor comparison, baseline/candidate mean wall is
23.8775 / 22.8592 seconds (-4.26%); child CPU is 121.6225 / 117.3642 seconds
(-3.50%). All three block means improve both metrics; 12/12 adjacent wall pairs
and 11/12 CPU pairs favor the candidate. Gain magnitude varies.
Ownership-scan means differ by only -0.17% wall / -0.19% CPU, with mixed paired
results. That extra shortcut is rejected and is not included in shipping source.

Four completed blocks were retained before a clock/sleep jump interrupted the
third interceptor block. Process/epoch wall read131.6s while monotonic read21.789s.
The entire partial eight-run block was rejected, including its earlier passing
runs, and replayed in full after fresh warmups. No outcome-based exclusions or
partial-block speed result was accepted. Original failed and completed records
remain separate in `/private/tmp/dom-core-cpu-round3`.

Foreign-compute and clock guards stayed active. VM, desktop, browser renderers
and some Spotlight activity were present and recorded; this is not a pristine
isolated-host claim. It does not measure npm CSS backends, isolate V8 upgrade
cost, or prove the gain on the latest combined turbo-test release or every app.
The separately requested published npm0.8.7/JS CSS versus local0.8.8/Rust CSS
comparison must use real Vitest and its own sealed packages and backend witnesses.

Shipping behavior removes only the generic diagnostic named-property interceptor
when logging is off. Ordinary lookup already returns undefined for missing names
and preserves own/inherited/Symbol/expando behavior. `TURBO_RUST_DOM_LOG=1` keeps
the diagnostic callbacks; select's indexed interceptor remains. Startup
rehydration creates fresh element templates. No trial environment switch and no
ownership shortcut ship. The focused regression checks missing reads, `in`, own
properties, inherited accessors, Symbols, deletion and actual logger admission.
Shipping checks on the accepted 6d575412 base passed with Rust1.98.0 and the
explicit hash-verified matching macOS158 archive/binding: normal1051passed/6ignored;
snapshot1051passed/6ignored; logging-enabled host controls32/32 in both modes;
strict all-target Clippy and package-scoped formatting passed. The added property
regression passed both diagnostic modes. No full release coverage or platform
sweep is inferred; unchanged final release gates still apply.

Raw metrics and background CPU peaks: [structured receipt](core-interceptor-2026-12-02.json).
