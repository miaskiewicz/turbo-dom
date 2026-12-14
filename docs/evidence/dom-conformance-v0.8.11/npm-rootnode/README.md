# npm getRootNode WPT

The exact synchronous `dom/nodes/rootNode.html` fixture completed in npm and
Chrome for Testing 158.0.8127.88. Both produced the same five passing subtests,
covering a shadow tree, detached nodes, document and fragment roots, including
processing instructions. It needs no helper beyond the pinned test harness and
no parser-time script.

The WPT checkout was `e4262470e942d456c363f674c6b5eec749845aca`.
`smoke.json` SHA-256 is
`f81bdbdc18fb1586666bb6411be3dbae39a7b9139b346cb2d86a9f69033c817b`.
The raw reports include source and harness hashes, the pinned Chrome executable
hash and local source state. The parser addon hash identifies the binary used,
not its build source. This targeted run is not a full battery.
