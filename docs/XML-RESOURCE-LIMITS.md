# XML attribute expansion policy

The v0.8.12 decision for #290 is to retain and document the existing bound.
There is no new guest-visible switch or unbounded host opt-in. This is an
intentional resource-policy deviation, not a claim of full Chrome XML parity.

Specified attribute values and internal-subset ATTLIST defaults share a logical
UTF-8 expansion budget of `10 * source_bytes + 1_000_000`. Arithmetic saturates
rather than wrapping. Spending beyond the remaining budget stops parsing with
`Entity too big`; a later attribute cannot restart an exhausted counter. This
limits aggregate attribute expansion, not just each attribute separately.

The limit is not a whole-process RSS cap or a global XML output-length limit.
In fresh controls, both runtimes and Chrome158 accept three million characters
of repeated entity text. Other XML parser depth/individual-entity limits remain
independent. Nothing here asserts unlimited text expansion or external-resource
fetch support.

Fresh Chrome for Testing158.0.8127.88 accepts the three-million-byte attribute and
default fixtures. Both Rust and npm instead return the recorded resource error.
The controls preserve that mismatch in both strict and Chrome modes; it is not
counted as six conformance passes. Four smaller/text controls match Chrome,
and the two attribute/default controls retain the deliberate rejection.

Rust units prove the exact UTF-8 byte boundary, successful zero-byte charges,
persistent exhaustion, and public parses immediately on either side of the
document's attribute budget: a100,000-byte entity referenced20times succeeds;
21times fails, for specified attributes and defaults. npm native/WASM controls
and the actual Rust browser binding exercise the same public behavior.

The original WPT `domparsing/DOMParser-parseFromString-xml-internal-subset.html`
still passes its entity-resolution, doctype-ID and serialization assertions in
all adapters and both modes. It is replayed without rewriting its assertions.
This small standard case is distinct from the documented oversized deviation.

Source: `crates/turbo-dom/src/rtdom/xml_documents.rs`. Fresh raw oracle:
`harness/dom-wpt/oracles/xml-entity-limits-0812-chrome158.json`. Replay fixtures
and acceptance scope are in `docs/evidence/dom-conformance-v0.8.12/batch7/`.
