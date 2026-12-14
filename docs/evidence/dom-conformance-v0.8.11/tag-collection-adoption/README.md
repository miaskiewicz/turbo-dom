# Live tag collection adoption

The direct control `scripts/tag-collection-adoption-chrome-control.mjs` runs in Chrome for Testing 158.0.8127.88. It creates HTML- and null-namespace elements whose qualified names differ only by case, keeps an HTML `getElementsByTagName('A')` collection, and adopts the root into a same-origin XML iframe. Chrome keeps the old list's HTML matching, creates a distinct new XML list, and preserves both lists' modes after a child mutation. The native regression compares its result with `chrome-158.json`.

The control exercises the behavior from WPT `dom/nodes/Element-getElementsByTagName-change-document-HTMLNess.html`. It does not claim the iframe-dependent WPT itself ran in browser-env. Chrome binary SHA-256: `61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97`. Control SHA-256: `bb2483c69e2be70e16b0c46bf8a205e9e26d086e53358903f81f386185984467`. Result SHA-256: `a4d740765b5256304b6d5a20b527b10b59d4721a4e02e7155f42da7b593c0838`.
