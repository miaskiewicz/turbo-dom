# Inactive screen orientation unlock

Screen Orientation's [common safety checks](https://www.w3.org/TR/screen-orientation/#common-safety-checks)
require `unlock()` to throw `InvalidStateError` for an inactive associated Document.
The direct control `screen-orientation-unlock-activity` in real Chrome 158.0.8127.88 retains the orientation object, removes its
iframe, and observes `lock()` rejecting `InvalidStateError` but `unlock()` returning
normally. The Chrome profile keeps that no-op; the spec profile runs the activity
guard for unlock as well. Forged receiver checks apply in both profiles.

This decision only covers the native binding's inactive-document unlock check.
It does not add physical display or orientation-locking hardware support. The
bare runtime exposes a zero-area virtual screen with 24-bit color and a natural
landscape orientation; valid orientation locks reject `NotSupportedError` while
active. The exact direct control is retained in
[`screen-inactive-chrome-158.json`](../../harness/dom-wpt/oracles/screen-inactive-chrome-158.json).

The native activity guard uses the registered frame graph: owner document,
parent serial/generation, connection through ancestors and browsing-context
liveness. Retaining a ScreenOrientation cannot keep a removed child or removed
ancestor frame active. Private interface records also preserve the real owner
when methods are borrowed across realms; prototype-only fakes have no brand.

This bounded guard does not implement orientation-specific sandbox permission
or visibility security checks. It adds no hidden-page/device state pipeline;
those broader common-safety cases remain outside this decision and proof.
