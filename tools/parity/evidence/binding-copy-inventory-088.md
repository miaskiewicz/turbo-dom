# Binding move inventory: v0.8.8 additions

The CI `verify-copied.sh current` guard at release commit `5de28083` rejected
60 files that were authored or relocated into this crate after the one-time
`turbo-test@cb5c64ee7cb6` move. This correction explicitly records those paths in
`OWNED`, grouped by the implementing or oracle commit. It changes no runtime
source, original source revision, mechanical rewrite, semantic-edit comparison,
or unknown-file rejection. The historical verbatim mode remains unchanged.

This list establishes ownership/provenance, not browser parity or runtime
acceptance. Existing tests and source reviews remain the evidence for behavior.
Fixtures relocated by `cb89d966` retain their original bytes and pinned hashes;
listing them here does not authorize modifying their contents.

| Added crate path relative to `src/` | Addition commit |
| --- | --- |
| `document_stream.js` | da4890c2 feat(browser-env): implement native document streams |
| `document_stream.rs` | da4890c2 feat(browser-env): implement native document streams |
| `document_stream_chrome158.json` | da4890c2 feat(browser-env): implement native document streams |
| `document_stream_jsdom.json` | da4890c2 feat(browser-env): implement native document streams |
| `document_stream_probe.js` | da4890c2 feat(browser-env): implement native document streams |
| `document_stream_tests.rs` | da4890c2 feat(browser-env): implement native document streams |
| `form_pseudo_valid_setter_chrome158.json` | 40d20404 test: record Chrome validity setter control |
| `form_pseudo_valid_setter_collector.mjs` | 40d20404 test: record Chrome validity setter control |
| `form_pseudo_valid_setter_probe.js` | 40d20404 test: record Chrome validity setter control |
| `get_attribute_chrome158_0_8127_88.json` | f23ee2d6 test(oracle): record Chrome attribute controls |
| `get_attribute_stable_probe.js` | cb89d966 fix: keep browser oracle fixtures inside crate |
| `interest_array_poison_chrome158.json` | bb66a712 test: record Chrome interest prototype control |
| `interest_array_poison_chrome_control.mjs` | bb66a712 test: record Chrome interest prototype control |
| `interest_array_poison_engine_compare.rs` | f43f7ef4 fix: isolate pseudo projection from prototype setters |
| `interest_array_poison_probe.js` | bb66a712 test: record Chrome interest prototype control |
| `interest_blur_timing_chrome158.json` | 1ca1811c test: record Chrome interest lifecycle timing |
| `interest_blur_timing_chrome_control.mjs` | 1ca1811c test: record Chrome interest lifecycle timing |
| `interest_blur_timing_probe.js` | 1ca1811c test: record Chrome interest lifecycle timing |
| `interest_show_reentry_chrome158.json` | 1ca1811c test: record Chrome interest lifecycle timing |
| `interest_show_reentry_chrome_control.mjs` | 1ca1811c test: record Chrome interest lifecycle timing |
| `interest_show_reentry_compare.rs` | b7e92e78 fix: align interest lifecycle with Chrome |
| `interest_show_reentry_probe.js` | 1ca1811c test: record Chrome interest lifecycle timing |
| `interest_transition_poison_chrome158.json` | d4fe6de4 test: record Chrome interest transition controls |
| `interest_transition_poison_chrome_control.mjs` | d4fe6de4 test: record Chrome interest transition controls |
| `interest_transition_poison_engine_compare.rs` | b7e92e78 fix: align interest lifecycle with Chrome |
| `interest_transition_poison_probe.js` | d4fe6de4 test: record Chrome interest transition controls |
| `live_mutation_input.json` | cb89d966 fix: keep browser oracle fixtures inside crate |
| `live_mutation_probe.js` | cb89d966 fix: keep browser oracle fixtures inside crate |
| `native_entry_profile.rs` | 32b1e7b2 feat(browser-env): expose opt-in native entry counts |
| `node_type_chrome158_0_8127_88.json` | 8ec0ce8b test(oracle): record Chrome nodeType controls |
| `node_type_stable_chrome_probe.js` | cb89d966 fix: keep browser oracle fixtures inside crate |
| `pseudo_reaction_stable_chrome158.json` | 42f36248 test: record Chrome pseudo reaction ordering |
| `pseudo_reaction_stable_collector.mjs` | 42f36248 test: record Chrome pseudo reaction ordering |
| `pseudo_reaction_stable_probe.js` | 42f36248 test: record Chrome pseudo reaction ordering |
| `range_parser.rs` | da4890c2 feat(browser-env): implement native document streams |
| `select_fragment_chrome158.json` | cb89d966 fix: keep browser oracle fixtures inside crate |
| `select_fragment_stable_collector.mjs` | cb89d966 fix: keep browser oracle fixtures inside crate |
| `select_fragment_stable_probe.js` | cb89d966 fix: keep browser oracle fixtures inside crate |
| `selector_clone_chrome158.json` | 16ee90f8 test(oracle): record Chrome selector controls |
| `selector_clone_collector.mjs` | cb89d966 fix: keep browser oracle fixtures inside crate |
| `selector_clone_oracle_tests.rs` | a35d077b test(oracle): compare selector contracts with Chrome |
| `selector_clone_probe.js` | 16ee90f8 test(oracle): record Chrome selector controls |
| `selector_coercion_hostile_chrome158.json` | c275ac66 test: preserve Chrome selector coercion oracle |
| `selector_coercion_hostile_collector.mjs` | c275ac66 test: preserve Chrome selector coercion oracle |
| `selector_coercion_hostile_probe.js` | c275ac66 test: preserve Chrome selector coercion oracle |
| `selector_projection_attempt.rs` | 52db4ec4 fix: restart invalidated stateful selector projections |
| `selector_projection_reentry_draft_tests.rs` | 52db4ec4 fix: restart invalidated stateful selector projections |
| `selector_receiver_edge_chrome158.json` | d50a8906 test: preserve Chrome selector edge oracle |
| `selector_receiver_edge_probe.js` | d50a8906 test: preserve Chrome selector edge oracle |
| `selector_receiver_edge_recorded_collector.mjs` | d50a8906 test: preserve Chrome selector edge oracle |
| `selector_receiver_snapshot_regressions.rs` | 995d4c45 test(oracle): cover selector snapshot receiver privacy |
| `selector_receivers_chrome158.json` | f1f3f9b9 test(oracle): record selector receiver controls |
| `selector_receivers_collector.mjs` | cb89d966 fix: keep browser oracle fixtures inside crate |
| `selector_receivers_engine_compare.rs` | 505e7ac0 test(oracle): compare selector receiver contracts |
| `selector_receivers_probe.js` | cb89d966 fix: keep browser oracle fixtures inside crate |
| `tag_name_chrome158_0_8127_88.json` | abc8a8d1 test(oracle): record Chrome tagName controls |
| `tag_name_stable_chrome_probe.js` | cb89d966 fix: keep browser oracle fixtures inside crate |
| `timezone.rs` | 64a669cc feat(browser-env): expose isolate timezone seam |
| `utf16_parser_chrome158.json` | 98ab09bd test(oracle): capture Chrome 158 UTF-16 DOMParser |
| `window_getter_receivers_chrome158_0_8127_88.json` | 0a445dfb test(oracle): verify stable window getter parity |

## Reviewed focus/selector integration inventory

The follow-on inventory is restricted to five exact paths. Three test modules
were present in the separately reviewed integration graph `54781e4e`; two paths
are introduced by the final source-reviewed continuation commit
`906847c450452572e5637bdb1a3a41c2fe2e14c7`.

| Path | Addition commit | Scope |
| --- | --- | --- |
| `focus_removal_587_compare.rs` | `9e48851e` | Focus-removal oracle comparisons |
| `interest_reported_error_tests.rs` | `d3da2dd6` | Reported selector-error ordering |
| `focus_reentrant_mutation_compare.rs` | `11061e6c` | Reentrant mutation oracle comparisons |
| `mutation_child_lists.rs` | `906847c4` | Target-scoped observer child-list accumulation |
| `focus_mutation_continuation_compare.rs` | `906847c4` | Public continuation/observer oracles and native host-consumer controls |

The continuation's independent review and immutable commit precede its ownership
registration. Its oracle fixtures are under `tests/oracles/`, outside this
historical `src/` copy inventory. No wildcard or future module is authorized.
This ownership update does not replace the final merged runtime, snapshot or
coverage gates. The original 60-path receipt remains scoped to release
`5de28083`; the separate follow-on receipt records exact source revisions checked.

## Validation

The black-box script tests create isolated upstream and destination histories and
exercise the real shell gate: original and rewritten moves pass; an unlisted new
file, a missing moved file, and an unreviewed semantic edit fail. A reviewed
semantic edit still prints its diff. No test needs the V8 SDK or a network fetch.
The actual repository checks also use the pinned original turbo-test history;
see the accompanying execution receipt for their outcomes.
