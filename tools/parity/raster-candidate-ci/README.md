# Temporary partial raster candidate CI

This branch assembles the reviewed crop/diff and component-scene candidates on
release commit `5de280838572cbd5d67fd4d1e5c83d910377da67`. It is not a release merge.

The existing registered `ci.yml` accepts `raster_candidate_only: true` **only for
an explicit manual dispatch**. That mode runs the existing Linux raster job and
its exact default, AVIF and JXL coverage rows. It skips every other job family.
Workflow calls and pull requests cannot activate this mode; an ordinary dispatch
keeps the complete original job set and nine coverage rows. The selector defaults
false and is deliberately absent from `workflow_call` inputs.

A green partial run establishes neither full CI nor release acceptance. Its run
and job names, summary and receipts explicitly say partial. This temporary selector
is intended for the candidate branch; it does not activate a publisher, change
SDK pins or alter any release gate.

Coverage uses the same LLVM engine, Rust 1.98.0, llvm-tools-preview, tarpaulin
0.37.5, include pattern and 100% floors. AVIF retains 2,400 seconds; default and
JXL retain 600 seconds. Partial coverage additionally locks Cargo resolution and
uses one Cargo job/test thread. The original ordinary coverage command is kept
intact under the inverse manual-only condition. The existing raster commands are
unchanged; their partial preflight checks locked metadata and limits concurrency.

Each coverage artifact retains the raw tarpaulin log, JSON report and source/tool
receipt, including the exact GitHub-dispatched source SHA and an explicit false
`fullCiAcceptanceEstablished`. Invalid source identity fails before tests.

Offline structural controls (Ruby's standard YAML/JSON/Minitest):

```sh
ruby tools/parity/raster-candidate-ci/test_scope.rb
python3 -m unittest discover -s tools/parity/raster-candidate-ci -p 'test_*.py'
```

No local native build, CI dispatch or publication is needed for these controls.
