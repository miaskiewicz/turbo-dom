# Owned global Node identity after Web IDL

Base: `11316ef830a6d770f597691ee71891b64a3e3ecd`. Node 26.11.0, pinned WPT
`e4262470e942d456c363f674c6b5eec749845aca`.

The Web IDL repair gives each document its own Node constructor. The owned-global
host still required the raw module constructor, so all three owned fixtures
failed before execution. The guard now compares Window.Node with the exact
constructor held by the document private realm. Raw Node and EventTarget
prototype checks remain. A replaced public Node constructor is rejected.

The lost-report negative control now wraps the genuine Event.type getter.
The former constructor setter no longer runs because Event state is private.
The control still requires two observed error events and two visible WPT failures.

Run:

```sh
WPT_TEST_ROOT=/private/tmp/wpt-e4262470 WPT_HOST_CONTROL_OUTPUT=/private/tmp/wpt-idl-controls node --test harness/dom-wpt/npm-owned-global-host.test.mjs test/owned-global-window.test.mjs
```

Result: 15 passed, zero failed/skipped. Compressed raw host controls are in
`controls.json.gz`. All three original fixtures run unchanged in both modes:

| Fixture | Chrome 158 statuses | Spec statuses |
| --- | --- | --- |
| window-extends-event-target | 0,0,0 | 0,0,0 |
| event-global-set-before-handleEvent-lookup | 0 | 0 |
| EventListener-handleEvent-not-callable-after-caught-exception | 1,1 | 0,0 |

The Chrome failures remain failures. This does not change runtime behavior or
claim full WPT conformance. All nine assertion suppression controls, provider
changes, false Window/EventTarget/Node labels, private authority cleanup,
terminal declaration corruption and blocked process exit are rejected. The
strict-mode lost-report and foreign-error controls remain visible WPT failures.
