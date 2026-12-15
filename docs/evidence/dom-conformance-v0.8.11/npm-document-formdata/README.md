# npm document FormData controls

The new form-entry path now uses form ownership in tree order. It reads associated input, textarea, select and button controls independently of `form.elements`, because that collection excludes image inputs. The move/form-owner changes supply the owner relation, including external `form` attributes and detached trees. This update does not claim complete HTML form serialization or broad document parity.

## Pinned observations

The regression probe is `test/fixtures/npm-formdata-form-probe.js`, SHA-256 `3278b3dadf8abca52d9ebf54b1cb9b065c3680dd329e28069ef800ef955e2f69`. Its frozen Chrome result is `test/fixtures/npm-formdata-form-chrome158.json`, SHA-256 `e58c36625f3f6f7aa8ae63073be8677b5e08218925a3ea4c4b1fad046f76d992`. The control checks Chrome `158.0.8127.88` and executable SHA-256 `61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97`, using `--use-mock-keychain` and `--password-store=basic`. The test requires the exact probe hash and compares its result with this control.

The control covers external form-owned controls and submitters, descendant controls reassociated to a different form, named and unnamed image coordinates, the first-legend exception to disabled fieldsets, hidden `_charset_`, explicit and inherited direction entries, the observed dirname behavior across the tested input states, and namespace filtering. It also checks native `formdata` event trust, event branding, bubbling, the prototype getter for `formData`, and rejection of nested construction during the event. The Chrome observation includes a dirname entry before a named submit input's value, even when that input is not the selected submitter. The candidate retains that bounded observed ordering.

## Runtime event state

`FormDataEvent` validates the provided FormData and keeps its value in a private field. Runtime dispatch marks the new event trusted in private event state. The trusted dispatch helper is available only to internal modules; neither the window nor the public runtime entry exports it. Guest-created events start untrusted. Invalid public dispatch receivers fail before event state changes, including while a trusted event is in flight. Public redispatch and `initEvent` clear trust, while a rejected in-flight redispatch leaves the current event's trust unchanged. Tests check these cases and reject attempts to write `isTrusted`.

The form-entry construction guard uses a private WeakSet and clears in `finally`. A nested constructor on the same form throws `InvalidStateError`; subsequent independent construction succeeds. A formdata listener can mutate the delivered FormData as in the pinned Chrome control. Entry construction uses private methods and a private list, so an overridden prototype or subclass `append` method is not invoked. The optional submitter is converted to an HTMLElement even when the form argument is undefined; button semantics and form ownership apply only when a form is supplied. The constructor length is zero, matching the pinned Chrome control.

## Limits and host evidence

The dirname path uses the existing runtime direction engine. This evidence covers explicit and inherited direction; it does not certify every Unicode `dir=auto` or edited-value case. File-list construction, form-associated custom elements, and the complete HTML entry-list algorithm are outside this bounded control. Existing File/Blob identity behavior is unchanged.

The separate createDocument worker change preserves the original resource hashes, runs the fixture in the npm runtime's Node realm, and proves a foreign TypeError is rejected by the actual WPT assertion. Its result keeps the classic-host provisional marker. A local replay returned 434 named subtests with a complete harness and eight remaining QName failures. This is not a browser-host equivalence claim or a claim that those remaining failures pass the standard.
