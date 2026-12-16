# DOM next 50 candidate suite

This reviewed work list adds 50 distinct source/URL pairs to dom-401 at pinned
WPT revision `e4262470e942d456c363f674c6b5eec749845aca`. It is a candidate
selection, not a passing release suite. No results or expected passes live here.

`selection.json` fixes the additional 50. `combined-selection.json` fixes the
451-case union, preserving all 401 release cases. `groups.json` assigns the
new cases to five areas. Every new source has one official testharness variant;
none duplicates a source or URL in dom-401.

The 20 core cases cover node identity and parent links, connected state,
normalization, construction and namespaces, child replacement and selectors.
The 10 observer cases cover the main mutation types, record contents, callback
arguments and timing, disconnect and document scope. The 9 range cases cover
editing operations and boundary updates after text changes. The 9 event cases
cover listener invocation, redispatch, propagation, activation and passive
listener defaults. The 2 abort cases cover timeout and abort reason construction.

These cases target commonly used DOM contracts and interactions among tree,
mutation, ranges and events. Render/scroll/input-device cases and redundant URL
variants were deferred: they add substantial host requirements while exercising
less core tree behavior. Some selected fixtures still need multi-document,
frame or async support; those needs must be implemented faithfully and tested,
not removed from the fixtures.

Promotion requires fresh execution of this exact selection in Chrome, npm
Chrome and spec profiles, and Rust browser-env Chrome and spec profiles. Keep
raw failures, strict expected failures, unsupported routes and harness errors
visible. A successful preflight alone does not establish conformance.
