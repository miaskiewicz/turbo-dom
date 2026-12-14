# npm Document.createAttribute WPT

The exact synchronous `dom/nodes/Document-createAttribute.html` fixture and
its two pinned helpers completed in npm and Chrome for Testing 158.0.8127.88.
Both produced the same 36 subtest names. Chrome passed all 36; npm failed all.
The two empty-name cases do not throw, and the other 34 cases first fail because
npm's returned Attr object has no `nodeValue`. Direct npm checks outside the
WPT VM reproduce both observations. Later assertions after the first failure
are not independently validated. DOMException checks use the same host
constructor exposed by the npm window to the WPT VM.

The WPT checkout was `e4262470e942d456c363f674c6b5eec749845aca`.
`smoke.json` SHA-256 is
`04b80c266f80725e1070f6755d4ec77cc6fcf0117d1f315335618335a4742561`.
The raw reports include source, helper and harness hashes, Chrome executable
hash and local source state. The parser addon hash identifies the binary used,
not its build source. This targeted run is not a full battery.
