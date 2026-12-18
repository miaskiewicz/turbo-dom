# Private tree and attribute backing

The engine reads parent/owner/children, document backing and attribute rows from private state. Diagnostic views cannot mutate those stores. Read-only attribute snapshots stay frozen and cached until genuine mutation. Internal URL conversion runs before tree writes, with fresh ownership, reference and ancestry checks afterward. Atomic moves use private option/radio state, and CSS capture checks genuine node kind against admitted prototypes.

Conformance mode and creation-realm behavior are retained. The pinned attribute, foreign-selector, URL/reentry and atomic-move controls remain strict; XML namespace fixup preserves element and attribute bindings without changing Attr metadata.

## Validation

The reviewed source is DOM SHA `a309a8eed7bb54acd51062117e79028cac483bfa64d8ca538ae9874208c276b5`, based on release `8f5769ae7`. The local feature branch starts at `6b841eed5`, whose intervening changes are documentation/proof only. The source passed the normal coverage command with 2,216 tests: 2,213 pass, zero failures, one skip and two existing TODOs; 100% lines/functions and 97.40% branches. Independent functional rereview passed 140 focused checks plus the original atomic-move oracle and private backing probes. The feature commit runs the normal hook again.

Tests use parser SHA `332733f8156b6f763d053a00d6978070b23fdca13e224e09f53ad7d71ef058c4` and native CSS SHA `a41a76a746dae4c45a1dba08ef422a9c9c0948fbe23ea014dc337c3d37ef73be`. No native build or hook bypass is part of this source change.

## Performance limits

The exact matched comparison uses a fresh Node process for each root/workload, five samples and both root orders. Node 26.11.0 on darwin-arm64 uses the same pinned parser in both trees. Every pair asserts identical final output; raw results record the source and artifact hashes. The companion case runner accepts a checkout path and workload name, so it can replay each measurement separately.

| Workload | Candidate versus clean release |
| --- | --- |
| Attribute writes, 16 attributes | 40.1–40.5% faster |
| Append/remove | 0.2–3.8% faster |
| Moves | 0.2% faster to 1.3% slower |
| HTML serialization | 1.5–2.3% slower |
| Plain attribute predicate | 5.7–10.2% slower |
| Any-namespace predicate | 9.4–15.0% slower |

The predicate cost is retained explicitly. These narrow results do not prove application-wide speed. Earlier mixed-engine, multi-workload in-process measurements had receiver-map/JIT cross-talk and are not used to claim a mutation regression or acceptance.

The rejected bounded name-group index made repeated static predicates faster, but write-plus-read took about 30.9 ms per 100,000 operations versus 14.2 ms in release and 11.2 ms in the reviewed candidate. Its source and measurements are retained in the rejected archive; none of that index enters runtime source.

No release merge, full DOM battery or publication is claimed by this evidence.
