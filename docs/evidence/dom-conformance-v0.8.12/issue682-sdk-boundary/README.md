# #682 supported-API architecture review

No more compiler, runtime, coverage, SDK or source changes were made for this
review. The failed candidate is not shipping code. #671 commit/ref92b5f2444
and its accepted evidence remain intact on their preserved branch.

## What the actual attempt proves

Independent pinned Chrome158 controls contain220core rows plus5separate retired
Window diagnostics. Current production equivalence was checked between the
verified60573aa binary source and341a3e7c3: only documentation differed. Baseline
both profiles differ from Chrome on72core rows. The attempted native delegation
fixes every one of those72, including ordinary/Proxy receiver descriptors and
foreign realm writes. It introduces18previously passing regressions in each
profile:8direct supported Reflect/self-receiver return values, plus10unsupported
index/property observations. HTMLOptionsCollection and all5retired diagnostics
remain matched. All225outputs, exceptions and diffs are retained.

The actual normal-window and startup-snapshot unit tests both fail at independent
control2: direct Reflect.set on a readonly native HTMLCollection returns false,
where Chrome returns true without changing its readonly value. The full225row
example runs completed, so this is not first-failure masking. The original Promise
wrapper syntax failure and the first test-only Debug-bound compile error are
preserved separately and are not called runtime regressions.

This is decisive against shipping this candidate. No expectations, exclusions,
Readonly descriptors, ordinary receiver checks or private brands were weakened.
No coverage claim is made for red code.

## Current supported API boundary

`PropertyCallbackArguments` has holder/data/should_throw_on_error. Its holder is
the collection on the prototype chain, not the actual receiver. The generated
C shim only exports PropertyCallbackInfo Holder/Data/GetIsolate/GetReturnValue.
FunctionCallbackArguments.this is a function callback API, not a property setter
receiver accessor. Object.set_with_receiver requires a receiver already known;
it does not recover the one missing from an intercepted operation.

The matching public V8 15.8.62.31 PropertyCallbackInfo declaration also has no
This/Receiver method. Its Holder documentation still mentions the old This API,
which is not a callable declaration. A fresh C wrapper cannot expose an absent
public method just by changing Rust bindings. Private stack slot guesses and
caller/operation-mode heuristics remain prohibited.

https://github.com/v8/v8/blob/15.8.62.31/include/v8-function-callback.h

The existing named lookup/query split is real and supported. This attempt used
that precedent for narrowly opted-in readonly indexed collections. It proves V8
can carry the real inherited receiver through ordinary set when the interceptor
returns kNo. It does not preserve the direct object's readonly quiet success;
normal and snapshot results independently show that failure. No unmeasured
callback order is asserted beyond the observed operation/result differences.

Private collection records are useful for cross-context brands and snapshots.
They identify an object through a per-isolate V8 Private key; they do not supply
an operation's actual receiver. Their existence therefore does not fill the
missing setter input.

## Other strategy families

- A simple Proxy wrapper supplies a receiver but changes native getter/method
  brands. Authenticated aliases would need their own cross-context, GC and
  snapshot design. More decisively, document.all must remain a genuine native
  undetectable/callable object. A JS Proxy cannot reproduce its HTMLDDA typeof/
  Boolean/nullish semantics through set/get traps. Private record aliases do not
  repair that observable object-kind difference.
- Ordinary JS/accessor setters receive `this`, but their return value does not
  control Reflect.set's boolean result and they do not receive the outer
  should-throw mode. Materialized accessors also differ from the required live
  readonly data descriptors. A wholesale native representation redesign might
  offer other hooks, but no such fully working design is established here.
- Another existing public native API could only count as a solution after it
  demonstrates both actual receiver identity and exact operation results while
  preserving the native object/descriptor contracts. No supported current API
  providing that combination was found in the bounded review. It is not safe to
  advertise an untested alternative as an available no-fork route.

For this current interceptor representation, a supported receiver supplied to
the property setter alongside its existing should-throw input would remove the
unresolved direct-versus-inherited ambiguity. It would permit the direct
collection to keep its quiet/strict behavior and the inherited receiver to use
ordinary define semantics. Adding that capability requires an engine-supported
callback hook/ABI in the SDK, or an already implemented alternative receiver-aware
native object strategy. The present matching Rust/C/public-V8 API does not expose
that hook. None was added and no SDK/fork changed.

## Milestone recommendation

Do not merge the failed production patch, mark #682 fixed, or count its original
WPT rows toward new expansion credit. Treat #682 as an OPEN investigation blocked
on the current native receiver capability, with the72-fixed/18-regressed receipt.
This supports a practical current-SDK blocker, not a mathematical theorem that
all imaginable implementations require a new V8 fork.

Under the user's “v0.8.12 unless a new fork is required” steering, the parent must
not label it definitively fork-only from this failed design. It can remain OPEN
in v0.8.12 investigation; release completion cannot claim it resolved. Completing
this native path needs a supported receiver hook or a separately proven safe
architecture. If the release must freeze with the present SDK, #682 needs an
explicit deferred/blocker decision rather than weakened acceptance.

## Parent disposition after review

The release is constrained to the unchanged current SDK by the user's explicit
no-new-V8-fork rule. The parent therefore returned #682 OPEN to v0.9.0 after
rejecting this measured regressing prototype. This is the practical native-SDK
blocker decision described above, not a claim that every possible architecture
has been ruled out. No failed source was merged or counted complete.
