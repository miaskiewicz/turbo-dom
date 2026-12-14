# npm document clone with doctype WPT

The exact synchronous `dom/nodes/Node-cloneNode-document-with-doctype.html`
fixture completed in npm and Chrome for Testing 158.0.8127.88. Both produced
the same three passing subtests, covering documents made with the XML factory,
the HTML factory and an HTML DOMParser. There are no frame, async or exception
identity requirements.

The WPT checkout was `e4262470e942d456c363f674c6b5eec749845aca`.
`smoke.json` SHA-256 is
`ea27d99b29cd67f06d3691aeb5cfb09a4b6876d374f0cc2bd87bfe5e80125e21`.
The raw reports include source and harness hashes, the pinned Chrome executable
hash and local source state. The parser addon hash identifies the binary used,
not its build source. This targeted run is not a full battery.
