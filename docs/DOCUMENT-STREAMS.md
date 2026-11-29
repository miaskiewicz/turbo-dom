# Native document streams

The `turbo-dom-browser-env` binding implements guest `Document.open()`, `write()`,
`writeln()` and `close()` for native HTML documents, including
`document.implementation.createHTMLDocument()` and the standalone iframe realm.
This is independent of the npm JavaScript runtime and its CSS backend setting.

```js
const doc = document.implementation.createHTMLDocument('');
doc.open();
doc.write('<main id="example">first');
const retained = doc.getElementById('example');
doc.write('<b>second</b></main>');
doc.close();
console.assert(retained === doc.getElementById('example'));
```

Each document owns a persistent UTF-16 tokenizer and HTML tree builder. Successive
writes continue the insertion point; they do not reparse accumulated source or
replace previously created nodes. Split tokens, CRLF and lone UTF-16 surrogates
retain DOMString semantics. A write after close implicitly opens a new stream.
`open()` removes old content and clears document/window and shadow-including
node listeners while keeping retained node wrappers associated with their owner.
`close()` completes parsing and dispatches the supported readiness events;
reentrant opening cannot complete or discard the replacement stream.

Native collection pins the parser's actual live references, including detached
open elements, until parsing releases them. Parsed mutations update live
collections and MutationObservers. Private, V8-owned previous-child anchors preserve
live Range boundaries across parser reparenting and subsequent mutations and
reads. The Chrome controls cover adoption, clone/collapse, failed setters and
selection synchronization. Ranges without parser anchors retain their existing
mutation rules. Host content replacement retires
an active guest parser; it does not masquerade as guest `document.open()`.

## Explicit capability boundaries

This revision supports incremental HTML construction, not a complete browser
navigation and parser scheduler. It throws `NotSupportedError` before inserting:

- Any `script` start tag in a live browsing-context stream, including data-script
  types and foreign-namespace script tags. Scripts in inert created HTML documents
  are parsed and remain inert. Inline parser execution, external script fetching
  and nested parser-script writes are not implemented here.
- A `template` start tag, a hyphenated element name or a tag with an `is` attribute.
  Template-content ownership and custom-element construction/reaction pauses
  require a separate integration. This also rejects foreign hyphenated names such
  as MathML `annotation-xml`. These checks deliberately cover more than
  executable scripts or registered custom elements.

A supported prefix in the same rejected write remains parsed and observable;
the offending element and unread suffix are not inserted. The parser is retired
on that error. Further writes implicitly open a fresh stream.

Cross-document adoption of a subtree containing an active parser reference also
fails before mutation. Same-document detachment remains supported, as does
cross-document adoption after close. The three-argument, window-opening overload
of `document.open()` is explicitly unsupported. XML documents reject these HTML
stream operations with `InvalidStateError`.

## Embedder readiness and iframe scope

The standalone iframe uses a real native document and a distinct V8 realm;
its document, methods and `defaultView` keep that identity across writes and
frame detachment. Its existing host timer, cross-document computed-style and live media-list
bridges are retained. A supplied native
window passed to the existing iframe factory keeps its genuine document instead
of being replaced by the legacy facade. A supplied plain window still follows
that existing legacy path; this does not create native stream support for it.
No turbo-surf navigation/service acceptance is inferred from these controls.

Ordinary author-defined own `readyState` properties remain authoritative.
An embedder that owns an own readiness descriptor can explicitly call
`host_internals::register_document_stream_readiness(scope, document)` before
opening guest streams. This composes stream phases with the captured host getter
without invoking it during registration. After host content replacement, reads
again delegate to that getter. Later author redefinitions are not overwritten.
Registration rejects nonconfigurable descriptors without changing the document.

The source-hashed Chrome 158 control and native regression tests cover the
supported behavior. The recorded jsdom 29.1.1 comparison is secondary evidence: it differs on
successive-write identity, split tokens, listener clearing and readiness, and
reports unsupported Range/animation portions separately. It does not override
Chrome expectations. Script behavior observed in Chrome is retained
in the control but is explicitly outside the native supported comparison.
