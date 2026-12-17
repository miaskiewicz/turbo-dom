# DOM conformance evidence

Use the [reusable DOM WPT harness](../harness/dom-wpt/README.md) to run tests. Use the [current release checklist](RELEASE-v0.8.11.md) for what remains open. Historical milestone summaries are not current instructions or browser certification.

## Final measurement and current limits

| Evidence | Scope |
| --- | --- |
| [Completed 451-variant packet](../harness/dom-wpt/evidence/v0.8.11-6d5ab1f1f/README.md) | Frozen `6d5ab1f1f`, 451 complete variants in five lanes; raw default matching, 436 matched/15 uncomparable conservative comparison per engine, and 192 reviewed strict expected failures remain distinct. Corrected final coverage is still pending. |
| [Earlier source-matched five-run packet](evidence/dom-conformance-v0.8.11/full-mode-1b6451543/README.md) | Frozen 401 selection, pinned Chrome, both candidate modes; raw and qualified results remain distinct. |
| [Current-standard classification](evidence/dom-conformance-v0.8.11/strict-wpt-expected-failures/README.md) | Exact expected failures stay raw failures. |
| [Qualified native collections](evidence/dom-conformance-v0.8.11/npm-native-collections/README.md) | Node/platform payload admission and JS fallback limits. |
| [Default Observable host](evidence/dom-conformance-v0.8.11/npm-observable-default-host/README.md) | Supported native host only; other backends/platforms remain separate. |
| [Local release consumers](evidence/dom-conformance-v0.8.11/npm-local-release-consumers/README.md) | Local package/consumer observations, not remote CI or publication. |

## Current bounded proofs

| Evidence | Scope |
| --- | --- |
| [PI assertion guard](evidence/dom-conformance-v0.8.11/npm-pi-assertion-guard/README.md) | Exact PI fixture and real assertion-delivery faults. |
| [Twelve-slot mutation replay](evidence/dom-conformance-v0.8.11/npm-historical-12-c566/README.md) | Ten caught, zero escaped, two unexecuted; separate XML late controls do not relabel old slots. |
| [Native assertion startup](evidence/dom-conformance-v0.8.11/native-assertion-startup/README.md) | Source-bound native helper, named-property and registration admission. |
| [Private npm tree](evidence/dom-conformance-v0.8.11/npm-private-tree-v15/README.md) | Private authority, bounded behavior and retained cost evidence. |
| [Native Range ownership](evidence/dom-conformance-v0.8.11/native-range-ownership/README.md) | Lifetime, GC/reentry and bounded unchanged-WPT performance evidence. |
| [Clonable shadow roots](evidence/dom-conformance-v0.8.11/npm-range-clonable-shadow/README.md) | Exact clone/import and original Range cases; no broad GC/performance claim. |
| [XPath provider](evidence/dom-conformance-v0.8.11/npm-xpath-engine/README.md) | Bounded reusable engine, private provider errors and explicit admission gaps. |
| [Document and FormData](evidence/dom-conformance-v0.8.11/npm-document-formdata/README.md) | Entry order/ownership, formdata events and construction reentry. |

Other retained proof READMEs are either current narrow controls, executable registry references, or byte-pinned sealed summaries. Their individual source and platform limits still apply.

## Historical artifacts

The [bc12 full baseline](evidence/dom-conformance-v0.8.11/full-mode-bc12ae6ec/README.md) and [original mutation sweep](evidence/dom-conformance-v0.8.11/mutation-sweep-bc12ae6ec/README.md) remain unchanged. Other historical raw packets, JSON results, fixtures, control programs and verifiers remain at their original paths. A missing interim README does not mean its raw evidence was deleted.

## Retired interim summaries

190 superseded Markdown summaries were removed from the live documentation tree. Their exact UTF-8 bytes, original paths, SHA-256 values and replacement targets are retained as [archive data](../evidence/retired-markdown/dom-conformance-v0.8.11.json.gz). These archived notes are historical data, not current instructions. The old partial-host ledger still resolves its summary text through a pinned archive rather than requiring 48 obsolete live READMEs.

No existing JSON evidence, test fixture, executable, manifest or verifier was rewritten by this consolidation. The 25 SHA-bound proof READMEs retain their exact bytes. Full host fidelity and broader mutation coverage remain open; the archive creates no new validation claim.
