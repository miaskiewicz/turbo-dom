# Direct CSS result serialization: v0.8.9

Accepted by the owner on 2026-12-02 after three fixed ABBABAAB confirmation blocks. This avoids an intermediate serde_json::Value tree. It preserves exact JSON bytes under both default sorted-map and preserve_order feature graphs; provider calls and ordinary request encoding are unchanged.

| Confirmation block | Wall change | Child CPU change |
| --- | ---: | ---: |
|1|-0.6661%|-0.7910%|
|2|-0.2515%|-0.9050%|
|3|-0.3110%|-0.6897%|

Pooled24 full Vitest fixture runs: **0.4102% less wall time,0.7958% less child CPU**. All29 tests pass each run,696 measured assertions, same complete title/status inventory. Control means1.837556s wall/2.199167s child CPU; candidate1.830018s/2.181667s. The separate initial four-run screen is not pooled into confirmation.

All complete blocks retained; interrupted/CPU-contaminated prefixes rejected as whole blocks independent of performance. The same source build path, Rust1.98.0 flags, Node26.11.0, runtime, native parser and fixtures were frozen. CPU/clock guards cleared all measured confirmation rows; normal desktop/VM activity was present. A small directionally consistent result is not proof of broad performance parity or statistical certainty. It does not resolve the prior ~18% Rust-vs-publishedJS gap.

Native CSS SHA256 control2175fe3b1fac1d57c6ce50cfcbebc3538ff76fb677acded27b7dd01c9cc56664; candidateb38e6049084c367372cee8cc6fb89f414157d292ea678c3fdd0606bf5d045e93. Fixture inventory SHA25686295b9dbcebfdb3c4e39197d98269493f212e18703a5941a4e7f7c7528ac41a.

Raw logs, full24 rows, source patches and profiles are preserved in the owner's restart-safe Documents/Codex/turbo-dom-v0.8.9 folder. Other experiments remain independent; JS CSS remains available. Package versions stay0.8.8 during local0.8.9 development until release version preparation.
