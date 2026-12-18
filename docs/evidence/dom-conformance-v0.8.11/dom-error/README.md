# legacy-domerror

The [DOM Standard historical section](https://dom.spec.whatwg.org/#historical) lists DOMError as removed. The exact `Historical DOM features must be removed: DOMError` subtest in `dom/historical.html`, variant `/dom/historical.html`, expects that global to be absent. Chrome for Testing 158.0.8127.88 exposes a constructible interface instead. Browser-env deliberately supplies that interface to match Chrome.

The direct pinned control is `harness/dom-wpt/oracles/dom-error-chrome-158.json`, collected by `scripts/dom-error-chrome-control.mjs`. It records the global descriptor, constructor, branded getters, argument conversion and errors, and prototype surface. The WPT subtest stays a failure against the standard. This record does not claim complete parity for untested behavior or hosts.
