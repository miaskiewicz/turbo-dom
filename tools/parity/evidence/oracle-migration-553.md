# Chrome 158 oracle/parser migration acceptance (#553)

This inventory distinguishes the selected baseline from historical controls and
from a complete release acceptance run. Source base for the final adapter
extension: `e8706262`. The historical receipts below remain historical results;
new adapter results must name the exact source commit and artifact hashes.

## Selected identity and unchanged expectations

- Official Chrome for Testing Stable metadata checked on 2026-11-30:
  `https://googlechromelabs.github.io/chrome-for-testing/last-known-good-versions-with-downloads.json`,
  metadata timestamp `2026-11-30T13:15:01.032Z`, Stable `158.0.8127.88`,
  revision `1727472`, including mac-arm64. This agrees with the reviewed pin.
  No browser recording was made during this source review. Independently check
  desktop announcements and metadata again before a new recording.
- Canonical identity remains `scripts/agent/chrome-oracle-pin.json`:
  Chrome `158.0.8127.88`, V8 `15.8.62.31`, executable SHA256
  `61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97`.
- `record-chrome-control.sh` requires a reviewed source hash, explicit Chrome
  path, exact pinned executable/version and a new output path. Historical
  `CHROME156` cache support is explicitly historical. Existing 155/156/159
  fixtures keep their true labels and assertions; they are regression evidence,
  not fresh 158 recordings.
- The 198 core HTML cases have identical Chrome 156 and 158 results. Only five
  selector acceptance fields changed in that recording, with their exact
  source-hashed diff in `chrome158-rtdom-core-diff.json`. The adapter extension
  changes no expected value and adds no skip.
- The one historical html5lib select `<input><option>` skip was separately
  authorized by the user. Its exact-match guard and seven independent Chrome
  structures remain; it does not authorize another exception.

## Parser surface inventory

| Surface | Inputs and assertions | Executable acceptance |
| --- | --- | --- |
| V8 scripts | Eight source-hashed positive/early-error cases | `v8_syntax_chrome158::script_and_wasm_parsing_match_pinned_chrome_158` |
| V8 modules | Four source-hashed module acceptance/error cases | `v8_syntax_chrome158::module_parse_acceptance_matches_pinned_chrome_158` |
| V8 Wasm | Three valid/invalid binary cases, exact error/export results | Same script/Wasm test; separate from HTML parser assertions |
| rtdom HTML, both paths | 198 inputs: 115 documents and 83 fragments, 17 fragment contexts; exact topology/namespaces/attributes/text/comments/template/doctype dumps and document quirks | `rtdom_core_chrome::documents_match_chrome_through_both_parsers` |
| Raw npm NAPI + WASM | Every same 198 input on each explicitly hashed artifact; shared html5lib structural dump, zero exceptions | `tools/parity/parser_chrome158_backends.test.mjs` (396 per-input tests) |
| npm DOMParser + innerHTML | Same 198 inputs with each explicitly injected parser artifact; original 156 tests retained | Same tool (two aggregate tests, including all 198 results each) |
| Native V8 DOMParser + innerHTML | Same 198 inert inputs, exact structure and document compatMode, no navigation/DSD exception | `native_dom_adapters_tests::complete_html_parser_matrix_matches_chrome158` |
| Original UTF-16 transport | Lone-surrogate/non-BMP code units, parsed tree/fragment/serialization/textarea/script/doctype | `utf16_contract_tests::original_html_parser_units_and_marker_entities_match_fresh_chrome` |
| Select insertion change | Seven fresh Chrome structures/serializations, string and UTF-16 rtdom; native normal/snapshot; NAPI/WASM | Existing `select_fragment_chrome158`, `select_fragment`, and `select_fragment_backends.test.mjs` |
| Full html5lib corpus | Existing conformance thresholds, exact authorized select exception; no new exclusions | `npm run conformance`; `npm run conformance:rtdom`; all existing Rust conformance tests |

The 198-case matrix includes malformed tokenizer states, foster parenting,
select/selectedcontent, template content, SVG/MathML integration and namespaced
attributes, references, comments, doctypes/quirks and context-sensitive raw/RCDATA
and foreign-content fragments. It is a concrete finite matrix, not universal HTML
parity. Original UTF-16 transport has its own fixture because these scalar-string
HTML rows cannot establish lone-surrogate preservation at a JS-to-Rust boundary.
The native/WASM raw string APIs are tested as their published scalar APIs; no new
surrogate capability is inferred.

Core control SHA256:
`83b75c741fbe54a5e0af34aa824c133218c1d8d826d4c55b6ab16f4591eb11e3`.
The crate-local copy is byte-identical and guarded by
`scripts/test_chrome_oracle_source_copies.py`; no runtime test reads outside the
published browser-env crate.

## Adapter failure classification and correction

The first expanded run on `183887ff` passed all 396 raw NAPI/WASM structural
checks and failed the two aggregate npm checks. Exact replay of that unchanged
runtime against both original artifacts found **zero structural differences**
and **98 compatibility-mode differences per backend**: npm always returned
`CSS1Compat`, while the unchanged Chrome 158 control returned `BackCompat`.
The per-field diff is [parser-compat-mode-553-diff.json](parser-compat-mode-553-diff.json).
This is a pre-existing npm producer bug exposed by stronger adapter coverage,
not evidence of a Chrome/V8 behavior change. No expected value was changed.

The correction retains html5ever's actual mode on the parsed SoA, exposes an
additive metadata property through NAPI/WASM, preserves it during unpacking,
and stores it privately on Document. Clone/template/reset preserve the
appropriate parsed state; removing a doctype does not reconstruct the mode.
Legacy custom parser bindings without metadata retain their previous default.
Captured own-data descriptor reads avoid invoking inherited or own metadata
accessors; a private class field adds no mutable own-property capture seam.

Fresh NAPI and both web/Node WASM artifacts were rebuilt offline on the same
source with existing toolchains and cached wasm-bindgen 0.2.122; no V8 SDK was
built. The stronger 398-test raw/npm matrix (including native/WASM metadata)
and three lifecycle/legacy/accessor controls pass. Parser Rust core: 17/17.
Native V8 DOMParser/innerHTML: all 198 rows pass in normal, snapshot and attach
startup modes. Exact build/artifact/log hashes are retained under the isolated
worktree's `.evidence/parser-matrix-553/`; the normal commit hook passed 1,278/1,278 tests with 100% line/function
coverage and 97.34% branches. Strict parser all-target Clippy passed with no
allowances. The summarized artifact/result receipt is
[parser-matrix-553-result.json](parser-matrix-553-result.json); final merged-source
receipts remain separate.

## Final merged-graph acceptance still required

Do not turn earlier scoped passes into a final merged-graph receipt. After
integration of #480 and the #587/#588 fixes, freeze the resulting commit and run:

1. All parser rows above on freshly built native/WASM artifacts. Set
   `PARSER_NAPI_ADDON`, `PARSER_NAPI_SHA256`, `PARSER_WASM_GLUE`,
   `PARSER_WASM_GLUE_SHA256`, `PARSER_WASM_BINARY`, `PARSER_WASM_SHA256`, then
   `node --test tools/parity/parser_chrome158_backends.test.mjs`.
2. Browser-env normal, host/test-support and snapshot variants; fork identity,
   callback, timezone, teardown and negative budget/provenance controls.
3. Full Rust workspace/default/all-feature tests and strict Clippy/fmt/CC9,
   npm native/WASM tests, original conformance, copied-source/version/single-V8
   guards, existing allocation/resource tests and unchanged coverage floors.
4. Rebuilt coherent consumer artifacts and their owner-recorded acceptance.

Record exact command, source commit, dirty diff if any, feature/startup mode,
SDK/binding/toolchain/artifact hashes, raw log hash, exit status and inventory.
Any failure stays visible and receives a causal Chrome comparison or producer
fix. An older-source pass does not close a newer-source failure.

#480 owns supported-platform SDK generation/distribution and publisher gates.
The full 25-shard mutation sweep is explicitly deferred to prerelease; the
selected 140 outcomes are 108 caught, 31 mutation-induced compile failures and
one conditionally equivalent survivor across documented graphs, not a full
sweep or single-graph pass. #587/#588 production work is owned independently.
No Windows, universal parity, full platform matrix or publication claim follows
from this finite parser extension.
