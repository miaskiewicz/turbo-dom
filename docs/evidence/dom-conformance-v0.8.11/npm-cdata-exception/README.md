# npm HTML CDATA exception WPT

The exact synchronous `dom/nodes/Document-createCDATASection.html` fixture
completed with its one named subtest passing in npm and Chrome for Testing
158.0.8127.88. It checks that an HTML document throws `NotSupportedError`.
The npm DOM uses the host `DOMException`, and the WPT VM receives that same
constructor from the npm window. A direct npm check outside the VM confirms
both the error name and constructor identity. This does not certify exception
identity for other constructors or other realms.

The WPT checkout was `e4262470e942d456c363f674c6b5eec749845aca`.
`smoke.json` SHA-256 is
`3daa006f19ee92977159322605755b9c4301e96f57c94f01176b6776a3d17f53`.
The raw reports include source and harness hashes, Chrome executable hash and
local source state. The parser addon hash identifies the binary used, not its
build source. This targeted run is not a full battery.
