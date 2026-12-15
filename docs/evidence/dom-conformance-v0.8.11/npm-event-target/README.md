# npm Event target dispatch timing

These local measurements compare release commit `6b5c3b6fb0b301488e07068f757e00c16e57a58f` with the private-field Event target candidate. The baseline `src/runtime/events.mjs` SHA-256 was `4f1e6f518c16f00e4bb86e625f8bc1ecdc52a3bdbe8628262f5376697519a4ff`; the candidate SHA-256 was `12f2135a7ed179d79847b1972471db63fbdc15fa2c877bd9f31e893b2d6b257e`. The machine was macOS arm64 with Node v26.11.0. Both used the same local parser payload.

Each run used 12 alternating baseline-first/candidate-first process pairs. Each process warmed 10,000 dispatches, then measured five samples of 200,000 dispatches to a DOM node with one listener that reads `event.target`. The first sample was excluded from each process median. Run 1 had baseline median 63.508 ms, candidate median 64.021 ms, and paired median delta +1.51%. Run 2 had baseline median 62.139 ms, candidate median 62.412 ms, and paired median delta −0.47%. Individual timings were noisy; these results do not prove a general performance guarantee.

`paired-run1.json` and `paired-run2.json` retain every sample. The saved scripts are the exact local scripts used and contain local checkout paths; adjust those paths to rerun elsewhere. This benchmark does not assess workloads without target reads, event creation, browser engines, or shadow-tree retargeting.
