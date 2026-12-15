# Selector and static collection correction

Pinned WPT `e4262470e942d456c363f674c6b5eec749845aca`, original source and resource hashes retained in `wpt-replay.json`. Four original sources run in both modes: className-14, querySelector host pseudo, XML capitalization, and querySelectorAll scope change. All fourteen original assertion rows pass, and all eight harness completion statuses are zero. Raw workers omit an `outcome` field; the replay's initial convenience exit check wrongly required it, so its process exited one despite successful original records. No assertion, source, resource, or host guard changed.

The retained Chrome fixture records 158.0.8127.88, executable SHA-256, control source SHA-256, and actual browser results. The normal regression test checks all fields in both modes. It checks static NodeList identity/contents, XML case, HTML foreign-element case, featureless shadow host matching, and ASCII-only quirks class matching. Tests also cover cloned scope roots and fake fragment hosts.

The two getElementsByTagName indexed-assignment WPT differences remain unresolved. Chrome throws on strict indexed assignment but returns true from Reflect.set while ignoring the write. A normal JavaScript Proxy cannot reproduce both by returning a single [[Set]] boolean. Existing Chrome-mode behavior is preserved. No call-stack or caller-mode shim was added. Table API failures are a separate follow-up.

Standards checked: [DOM static query results](https://dom.spec.whatwg.org/#dom-parentnode-queryselectorall), [class matching](https://dom.spec.whatwg.org/#concept-getelementsbyclassname), [featureless hosts](https://drafts.csswg.org/css-scoping/#host-selector). Current standards and pinned Chrome use the same rules for the four corrected variants.
