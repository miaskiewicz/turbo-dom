# Native Range ownership cost

This change removes needless whole-graph ownership walks from ten detached-node
factories and CharacterData value writes. It keeps existing pending ownership
work, mutation recording, cache generations, callback reactions, owner pins,
GC sweeps, and the callback epilogue. Structural edits, Attr value writes,
cloning, adoption, and splitText retain their conservative path. No budget,
Range boundary rule, V8 fork, WPT script, assertion, or resource changed.

Each factory only adds a fresh detached node and its own metadata. `wrap` places
that wrapper in its ownership component before projection. A text/comment/CDATA/PI
value write cannot change an existing parent, Attr owner, or shadow host. Both
paths preserve an already-dirty graph rather than clearing it. Failed wrapper
publication still invalidates its cache entry and marks ownership dirty.

The new native tests measure zero old-wrapper visits for 1,000 factory outputs
and for 1,400 CharacterData writes. They check native owner documents, Range
boundaries, observer records, later Attr attachment, expandos over GC, pending
structural work during argument conversion, and both normal and startup-snapshot
paths. Whole-graph work still occurs for splitText and element child replacement.

The [receipts](measurements.json) retain the clean `ce2124306` baseline, candidate
patch and binary hashes, SDK hashes, all original input hashes, original budgets,
load averages, and result hashes. The [report archive](reports.tar.gz) contains
all original stdout/stderr and records for each measured full variant. Every
subtest passes, and all six candidate result arrays have the same canonical hash
as the baseline. Builds use the same verified Chrome 158 SDK and unoptimized
debug profile; each case starts a fresh process.

| Original case | Mode | Subtests | Budget | Baseline | Candidate |
| --- | --- | ---: | ---: | ---: | ---: |
| Range-mutations-deleteData | Chrome 158 | 564 | 55 s | 30.613 s | 20.185 s |
| Range-mutations-appendData | spec | 384 | 30 s | 17.114 s | 10.131 s |
| Range-mutations-deleteData | spec | 564 | 55 s | 31.196 s | 19.510 s |
| Range-mutations-insertData | spec | 382 | 30 s | 15.576 s | 10.143 s |
| Range-mutations-splitText | spec | 116 | 12 s | 2.448 s | 1.799 s |
| Range-set | spec | 10,920 | 12 s | 2.638 s | 2.578 s |

Text-only dirty tracking alone left Chrome deleteData at 30.665 s, so it did not
resolve the setup-heavy cost. The allocation seam is needed for the observed gain.
A separate smoke replay of the final allocation candidate completed the original
spec appendData case with the same 384 results in 11.024 s.

These are one sequential quiet replay per full variant, with other heavy agent
jobs held. They do not prove a throughput guarantee or a deterministic cause for
every historical timeout. The earlier stock 401 results remain unchanged. This
is targeted cost evidence, not a new full parity score.

The final full native unit gate passes: 1,736 passed, zero failed, ten ignored,
exit zero. Independent read-only review of `11e037c87` clears the source, artifact
identities, inputs/results, GC, reentry, and publication path. The [unfiltered
native gate log](native-unit.log.gz) preserves 23 console messages with the same
exact multiset as the prior clean release baseline. Their original test
attribution remains incomplete; no new console-message signature appeared.

The full gate took 226.42 s, with a host load average of 45.12 observed near its
end. That gate duration is not a controlled performance comparison. The table
above remains the separate quiet original-WPT comparison.
