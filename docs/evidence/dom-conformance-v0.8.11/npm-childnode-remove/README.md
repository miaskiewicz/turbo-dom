# npm detached ChildNode removal WPT

The exact `DocumentType-remove.html` and `CharacterData-remove.html` fixtures
use the pinned `ChildNode-remove.js` helper. Both were run in npm and Chrome
for Testing 158.0.8127.88. All 16 subtest names match. Chrome passes all 16;
npm passes 12 and fails four sibling-list assertions because its live NodeList
exposes `hasOwnProperty` as a boolean. The failures remain visible. A direct
npm check reproduces the collection behavior outside the WPT VM.

The WPT checkout was `e4262470e942d456c363f674c6b5eec749845aca`.
`smoke.json` SHA-256 is
`62be72e1810477257c3d3ec0b27e975a3ae27608f2a260d487716975f953d3fe`.
It records the raw reports, source and helper hashes, Chrome executable hash,
and local source state. The parser addon hash identifies the binary used, not
its build source. This is a targeted run, not a full battery.
