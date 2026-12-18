# Null namespace in an HTML document

Captured on 2026-12-16 with headed Chrome for Testing 158.0.8127.88,
a fresh profile, a local HTTP HTML page, and direct CDP. The executable SHA-256
was `61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97`.
The JSON records the probe and collector hashes, browser/V8 versions, launch
flags, document content type, namespace URI, and all query/match results.

Run with the pinned executable and a fresh output path:

```sh
TURBO_SURF_CHROME_PATH='/path/to/Google Chrome for Testing' node collect.mjs new-control.json
```

The probe uses `document.createElementNS(null, 'input')` in `text/html`.
Chrome folds attribute names for these nodes, including `[TYPE=hidden]`.
Attribute values remain case sensitive unless the `i` flag is present.
XML document controls are separate: their attribute names remain exact.
