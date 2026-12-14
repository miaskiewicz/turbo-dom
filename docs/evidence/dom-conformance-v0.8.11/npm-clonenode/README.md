# npm Node.cloneNode WPT

The exact `dom/nodes/Node-cloneNode.html` fixture completed in npm and Chrome
for Testing 158.0.8127.88. Both produced the same 135 subtest names. Chrome
passed all; npm passed 126 and failed nine. Six legacy HTML element interface
constructors are missing, as are `Attr.cloneNode` and
`Document.createAttributeNS`; a custom-prototype check is blocked by the missing
`HTMLUnknownElement`. A direct npm check outside the WPT VM confirmed these
missing APIs. Later assertions in failing subtests are not independently
validated.

The fixture creates iframe, image and other elements only as detached clone
specimens. It does not set resource URLs, connect them, use frames, or rely on
parser-time scripts or asynchronous tasks. The exact source pin is required.

The WPT checkout was `e4262470e942d456c363f674c6b5eec749845aca`.
`smoke.json` SHA-256 is
`02552320dcef05ed6c38fa62933fba02b8ea1a237e3592d41c28a13cb5a61cb1`.
The raw reports include source and harness hashes, the pinned Chrome executable
hash and local source state. The parser addon hash identifies the binary used,
not its build source. This targeted run is not a full battery.
