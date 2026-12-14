# Constructed Window specimen audit (#648)

The local audit compared Chrome for Testing **158.0.8127.88** (executable
SHA-256 `61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97`)
with a clean archive of turbo-surf `0a05c021`, locally built with this branch's
0.8.11 DOM-family crates and the existing V8 158 SDK. It used the same empty
HTML document in each runtime. This is a bounded sample, not a full Window audit.

Constructed `StorageEvent` fields, prototype parent name and own keys matched.
A translated `DOMMatrix` mapped `(2,3)` to `(9,12)` in both. `WritableStream`
construction, `locked`, and the existence of `getWriter` matched. The sampled
CompositionEvent, ClipboardEvent and ImageData fields/own keys also matched.
These checks do not prove complete behavior, async stream semantics or cross-frame
coverage for those interfaces.

The new `window-crawl.mjs probe --specimens` mode compares explicit constructed
CompositionEvent, ClipboardEvent, StorageEvent, DOMMatrix, WritableStream and
ImageData objects plus simple behavior values.
An initial depth-five production run of the event and ImageData specimens had
22 raw graph differences and 48 unmeasured paths;
both graphs were incomplete. The expanded six-specimen run had 22 raw paths
and 51 unmeasured paths, with no new differences under the three added host
specimens. Both runs used the build before the ImageData getter fix; they must
not be presented as a post-fix scan. A rebuild with the ImageData getter fix
reduced the same six-specimen comparison to 7 raw differences; 51 paths remained
unmeasured and both graphs incomplete. Remaining measured paths were the UIEvent
profile order, ImageData constructor source and the stale Event parent/constant
cascade. Raw paths can be repeated effects of one defect.

A separate async WritableStream specimen observed `start`, `write:x`, `close`,
a locked writer and an unlocked stream after release in both engines. This
covers one success path; error and cancellation paths remain unmeasured.

## Remaining surf host finding

In the clean surf host, `Object.getPrototypeOf(ClipboardEvent) === Event` was
false, while the instance prototype did inherit `Event.prototype`. The inherited
old constructor's event constants remained configurable; the current global
`Event` constants were non-configurable. The expected constructor parent is the
realm's `Event`. Surf's host bootstrap replaces global constructors and reparents
`UIEvent`, `StorageEvent`, `SubmitEvent` and `FormDataEvent`, but not
`ClipboardEvent`; see turbo-surf `rust/crates/turbo-surf-render/src/runtime.rs`
around the constructor replacement loop. This is a host integration gap. Do not
change DOM constructor behavior or the user's surf checkout to conceal it.
Other native subclasses should be audited for the same stale parent.
A candidate adding `ClipboardEvent` to that surf reparent list was tested only
in the clean temporary surf copy: parent identity became true and inherited
constant descriptors became non-configurable. The small specimen comparison
still matched Chrome. This candidate is not a merged surf fix; it needs host
regression tests, including fresh and rehydrated realms.

The crawl's UIEvent own-key order difference matches the deliberately selected
Chrome-156 base profile versus Chrome 158; it is not evidence that the default
profile should be overwritten. ImageData instance descriptors for both supported
pixel formats match the pinned Chrome 158 control. Separate Chrome controls cover
its getter function shape, receiver brands and nonconstructibility.

## Further work identified during the audit

CompositionEvent accepts genuine InputDeviceCapabilities records, including values
from another realm. The implementation preserves an existing host provider and
rejects fake prototypes; a pinned Chrome control checks these behaviors. The
shared UIEvent initialization preserves sourceCapabilities for a sampled set of
derived constructors and validates host-provided values in their creation realm.
Host-provider getter discovery walks at most 256 prototype links and fails closed
on exceptions or a nearer non-getter property. Other constructor dictionary
members and providers still need coverage.

Run a wider production crawl for StorageEvent, DOMMatrix and WritableStream,
including constructed instances, actual stream write/close/error behavior,
foreign realms, polluted intrinsics, and getters with invalid receivers. Audit
Event constructor source and call/newTarget/subclass semantics before changing
its function shape. Confirm active host branches, navigation and startup snapshot
rehydration. Extend specimen coverage incrementally with explicit control and
failure cases; do not treat diagnostic stand-ins as production defects.
The later sections below record controls completed since this recommendation.
Further production host lifecycle and cross-realm validation belongs to the
linked turbo-surf issue; the DOM package does not provide these host APIs.

## Deeper release-branch follow-up

A depth-eight run of the same six selected specimens used the release-based
0.8.11 DOM, the ImageData constructor bridge, and the candidate surf parent fix
in a clean temporary copy. Each graph recorded 298 objects and 848 properties.
Both were complete under that crawl policy, with zero unmeasured paths. The only
raw difference was the default Chrome-156 UIEvent key order noted above. This
is not a full Window or behavioral conformance claim; unsupported feature inputs,
other specimens and async error paths remain outside the selected cohort.

The ImageData constructor control separately checks call-without-new, missing
arguments, subclassing, `Reflect.construct` with a different newTarget, function
metadata and prototype attributes. A two-context startup-snapshot test checks
subclass and newTarget behavior after rehydration. Surf's current runtime creates
its own V8 context and does not configure a startup snapshot, so this is DOM
snapshot evidence rather than a surf startup-snapshot claim.

A later depth-eight comparison added InputDeviceCapabilities as a seventh
specimen, including its CompositionEvent identity. With the local surf parent
repair and release DOM fixes, each engine yielded 305 objects, 864 properties,
zero unmeasured paths and one raw difference: the deliberate Chrome-156 UIEvent
key order. This remains a bounded specimen graph, not a full Window audit.

A pinned Chrome control and clean surf integration test also cover StorageEvent
string conversion, `initStorageEvent` and bad receivers; DOMMatrix inverse,
multiplication, bad receivers, invalid input and subclassing; and WritableStream
write failure, `closed` rejection, failed close and lock release. These checks
are recorded in the local surf consumer feature branch; they are not yet a
published or merged surf release.

## Further host controls

On the local surf feature branch, pinned Chrome 158 and surf agree for Event
constructor source, call-without-new, missing arguments, subclass and alternate
`newTarget`; cross-realm StorageEvent getters and `initStorageEvent` with Proxy
rejection; and WritableStream abort, rejected `closed` and subsequent `write`,
and lock release. Tests retain those controls in the surf consumer branch.

The local surf geometry change adds a private owner-realm state adapter. Pinned
Chrome controls cover foreign matrix, point and quad receivers, readonly clone,
Proxy brands, foreign `newTarget`, and a retained matrix after frame removal.
A forced-GC test also checks that a retained matrix works after frame removal
and can be collected after release. Thirteen geometry suites passed locally.
Surf configures no V8 startup snapshot, so this is not snapshot-rehydration
coverage. These surf changes are local and await independent review; they are
not a published surf release.

## Release-branch constructor follow-up

Pinned Chrome 158 controls now cover Event call-without-new, type conversion
order, subclasses and alternate `newTarget`; MessageEvent rejects non-dictionary
primitive initializers. ClipboardEvent converts the type before validating its
initializer. CompositionEvent and shared UI event numeric fields use Web IDL
number conversion, including rejection of boxed BigInt values. The DOM startup
snapshot test exercises these constructor rules and dispatch across two
rehydrated realms. These controls do not replace the deferred surf host audit.

MessageEvent dictionary controls also cover ignored unknown keys, getter order,
Window and MessagePort brands across realms, iterator behavior and a frozen
copy of ports. Genuine ServiceWorker sources remain an unsupported host case.

## DOM forwarding and ImageData follow-up

Pinned Chrome 158 controls cover shadowed `style` targets for CSSStyleRule,
CSSNestedDeclarations, CSSKeyframeRule, CSSPageRule and CSSMarginRule. Their
setters validate the receiver, then look up its current `style` property and
forward the raw value to `cssText`. The control also checks invalid receivers,
throwing getters and proxies, readonly targets and a poisoned `Reflect.set`.
CSSFontFaceRule has no style setter in a separate pinned Chrome control.

Separate fresh-instance checks cover both ImageData pixel formats: the unorm8
instance has a configurable own `data` value; float16 inherits its getter. For
both, an own shadow does not change the prototype getter's backing data, and
deleting the shadow exposes that data again. The existing Chrome-156 profile
remains unchanged.

A pinned Chrome 158 iframe control and two V8 contexts also agree on foreign
ImageData instance and typed-array brands, borrowed data getters in both realm
directions, backing-array identity, and proxy/fake receiver rejection. A second
cross-realm control covers float16 getters, typed-array brand, own keys and
element width. This is a constructed specimen check; it does not cover every
host lifecycle.

A separate MessageEvent initializer control checks that unknown dictionary keys
are ignored, getters for known defaulted fields run once in Chrome's order, and
an initializer Proxy is not enumerated. Another pinned control covers `ports`
sequence iteration, copied frozen ports, and genuine Window and MessagePort
source brands, including cross-realm, closed and transferred ports. Genuine ServiceWorker sources remain unsupported by the DOM-only implementation;
the host-owned source brand needs a separate follow-up.
