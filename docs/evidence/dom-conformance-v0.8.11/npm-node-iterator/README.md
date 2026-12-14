# npm NodeIterator

`test/node-iterator.test.mjs` compares traversal, filter rejection, recursive
filters, filter-triggered removal, normal removal and child replacement with
Chrome for Testing 158.0.8127.88. The focused values match the pinned browser.
The DOM WPT `dom/traversal/NodeIterator-removal.html` completed with all 25
subtest IDs matching Chrome and all 25 passing in npm and Chrome. The npm
worker is provisional because it uses a prepared document.

The npm DOM shares interface prototypes between windows. Realm-specific
constructor and prototype identity is not covered by this change.
