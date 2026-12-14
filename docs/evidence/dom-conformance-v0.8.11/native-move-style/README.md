# moveBefore style WPT host controls

These two source-pinned synchronous fixtures use named IDs. The native host supplies exact document ID getters. It runs the authored scripts after parsing the document, so native outcomes are provisional host evidence. The fixtures do not change these IDs. The selector-matching fixture reads `offsetTop`; the host does not claim a browser layout flush. The child-list fixture explicitly reads computed style before each move.

Chrome for Testing 158.0.8127.88 and native report the same ten subtest IDs and all pass. A negative run that replaces `Element.prototype.moveBefore` with a no-op fails all ten subtests. The native probe was built from product source at release `63580bbe`; tracked edits at build affected only the host cohort and adapter. The local handoff file was untracked; ignored artifacts were not inventoried. Build command:

```sh
source /private/tmp/turbo-surf-v0810-sdk/env.sh
CARGO_TARGET_DIR=/private/tmp/turbo-dom-core-characterdata-target cargo build --offline -p turbo-dom-browser-env --example wpt_document_probe
```

The native binary SHA-256 is `1c0acf427bfc6410337521ba2c99074ed835123e426bc8faec0a401274234689`. This is not a final release build. Chrome binary SHA-256 is `61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97`.

The selector-matching host records `layoutFlush: not-probed`, and validation requires it. A separate direct native control reads both parents’ computed colors three times before and after the move; all reads reflect the current tree.

Saved result SHA-256:

- `move-style-child-chrome.json`: `ed9ff6dda4083c96b261bd9f0154d1dd7fa38e0bb63f0ad240ba9efbc58517b2`
- `move-style-child-native.json`: `fb17f788813b19e306a769a39b7ac3dc856cb784f73d91596040951a79ce1b00`
- `move-style-match-chrome.json`: `30da95bfc56a348f7d34b6a398ad0b8ace47ac59909e332dfbb7b86ea56f347d`
- `move-style-match-native.json`: `b3c2aabb2c49d350266e07199f9c92f00650f6313e3c7389a551e36ea3307086`
