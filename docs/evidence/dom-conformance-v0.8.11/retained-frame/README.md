# Retained frame document control

Chrome for Testing 158.0.8127.88 executable SHA-256 `61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97` ran `retained-frame-chrome.cjs`, SHA-256 `1dd01c27f16a00958b9dca510fc2fa1f581966aebc20cab93e69e8d143c043de`. The result SHA-256 is `270b2f7d790adaae66bd3b407f09db7876d95f2790ce112bd78a262fafa967dd`.

The retained document's `defaultView` becomes null when its frame is removed and remains null after `open`, `write`, and `close`. The saved child Document constructor and borrowed methods continue to work in this control.
