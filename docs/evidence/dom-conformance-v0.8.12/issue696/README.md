# #696: live HTML scripting parse policy

Live HTML loads previously parsed `noscript` with scripting disabled. That made nested markup real DOM nodes and put a nested script in native parser work. The fix passes the existing `ParseOptions.scripting` flag through the real tree builder. Script-enabled live documents now contain raw noscript text; the outside script still prepares and runs. Dynamically created script nodes under noscript retain normal host admission.

The measured native Rust source is `b8288b1d1724cc20d582a1842779659951910a70`, based on `a3ff9eb81580ac425b53c6abdc2df71b65d1e821`. Final receipt/tool edits keep those Rust bytes unchanged. The five production file hashes appear in SUMMARY.json and the raw coverage maps. No V8 fork, SDK or dependency change is involved.

## Host API

Six additive `Tree` APIs accept the existing `ParseOptions`:

```rust
Tree::parse_utf16_with_options(units, options)
Tree::parse_with_processing_instructions_and_options(html, options)
Tree::parse_utf16_with_processing_instructions_and_options(units, options)
Tree::parse_utf16_with_source_positions_and_processing_instructions_and_options(units, options)
Tree::parse_srcdoc_utf16_with_options(units, options)
Tree::parse_srcdoc_utf16_with_source_positions_and_options(units, options)
```

The flag controls parsing; it does not execute scripts. Existing inert APIs keep their defaults, including the npm PI scalar helper, DOMParser, detached HTML parsing and sanitizer paths. Legacy ordinary srcdoc parsing keeps its existing scripting-on default; legacy positioned srcdoc keeps its existing off default. Live srcdoc installation explicitly selects on in both paths and preserves no-quirks mode.

Browser-env uses three private parse helpers for live root, independent, staged auxiliary, UTF16/positioned and snapshot installs, plus active document-content replacement. The parsed tree enters the existing owner/lifetime path. PI policy, original UTF16 units, token/attribute locations, script order and setup guards remain intact. Core public controls cover valid scalar input, BOM transport, lone surrogates, the private escape value, PI-looking raw text, CRLF and non-BMP text before a real script and nonce. Retained-node replacement and real host preparation/run controls cover the binding side.

## Actual proof

The valid current-source RED used test commit `c0da8a2f4304cf3acdbaa5d887e2e825829b8b60`: two live tests failed on hidden script/element presence, while the inert DOMParser control passed. The first attempt's unclosed-paragraph fixture fault remains in the packet. It is not counted as another product fault.

Final functional and instrumented runs each selected7 core units and8 browser-env units, with0failed/0ignored. The embedded original html5lib battery keeps34 exact cases and their own flags:26 script-off and8 script-on, through two strict parsers,68 comparisons. Portable copies match the original repository import `a2742e12ab82ac5a777a9bbd2c6c2866bc21a4f7`; the upstream fixture revision was not recorded and is not inferred. Its verified MIT license and source/hash manifest are retained.

The exact original WPT `domparsing/DOMParser-parseFromString-html.html` at `e4262470e942d456c363f674c6b5eec749845aca` runs all10 original tests with the original harness/report in native Spec and Chrome158 modes. Native unit hosting has an explicit zero-delay task pump for these synchronous tests; this gives no timer-conformance claim. Fresh independent Chrome158.0.8127.88 also completed all10 tests with status0, text/html MIME, CSS1Compat, no page errors, and only the three fulfilled original resource requests.

The first Chrome observer registered its completion callback too late and timed out. Original `add_completion_callback` only appends; it does not replay a completed result. That attempt and exact collector remain separate. The reviewed R2 collector uses the original harness's supported early `window.completion_callback` hook. It changes no original test assertion or helper bytes. R2 raw SHA256 is `aae8b76115b91bf43fddd22b80b9c085a678c6b31bbaf40799b09c557d4c0036`; collector SHA256 is `deb68e0871efd879c150139a823c6b3c540b4f5b9da749bd39cdf753da94e506`.

Existing Surf158 proof is retained separately: old native R14 ran an extra static-noscript beacon; pinned Chrome did not. Template and dynamically created noscript controls agreed. This producer work does not claim a new Surf package pin or consumer integration pass.

## Source-specific unit measurement

Rust1.98/LLVM22 instrumented only actual `--test` compilations of core and browser-env. No global dependency coverage flags were used. Actual unit executables were copied to SHA-named0555 evidence files before run/export. Raw profiles, merged profiles, wrapper decisions, binary metadata, source maps and commands remain in the packet. Large immutable binaries remain at the recorded Root evidence paths.

| Production file | Executable lines | Mapped source arms |
| --- | ---: | ---: |
| rtdom/parser_units.rs |47/47|6/6|
| rtdom/parser_positions.rs |27/27|0 mapped|
| browser_env.rs |17/17|0 mapped|
| auxiliary_contexts.rs |4/4|0 mapped|
| crate_surface.rs |3/3|0 mapped|
| Total |98/98|6/6|

Scope includes actual changed lines and full bodies of all nine new functions, including reused old lines. Explicit cfg(test) registration intervals and separate test files are identified. All other unmapped changed lines were reviewed: imports, docs, attributes, the constant options value, wrapped arguments and delimiters. There is no hidden executable gap, production exclusion or floor change.

These are100% executable unit lines and100% **mapped source branch arms** for this production delta. LLVM22 supplies no separate arm for a builder's scripting boolean field, or for every implicit standard-library Result/Option step in `.ok().filter(...)`. The public input/mode controls test those outcomes separately; that is semantic evidence, not an invented source-arm measurement. No MC/DC or IR-region proxy is claimed. This is not whole-crate/global coverage.

Scoped core/browser-env all-target Clippy passed with `-D warnings` and no suppression. Owned Rust formatting, handwritten whitespace, collector formatting/syntax and changed-function complexity passed. Complexity measured63 selected functions/closures at the existing bound9; maximum7. Full stricter diagnostic metrics retain unrelated old functions separately.

## Receipt packet

`exact-proof.tar.gz` SHA256: `a4792c0d40c6ccfb22e138c8d1200b209b1f7e38a28218e0f3f677858cd697a5`.

`PACKET-FILES.json` maps all98 portable entries to exact source paths, lengths and SHA256 values. The packet includes the b828 source delta, original resources/licenses, valid/invalid RED attempts, both functional GREEN receipts, Clippy, complete coverage data, Chrome R1/R2 and fast gates. Native binary hashes and durable Root paths are included; the large binaries stay outside Git.

Scope is the #696 live HTML parse flag and its preserved inert contracts. General parser, sandbox execution policy, timer, full-platform/package and consumer release gates remain separate work.
