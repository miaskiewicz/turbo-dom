# TextDecoder shared input

`text-decoder-shared-input` selects the shared-input rule separately from fatal
stream recovery. The exact direct control is `text-decoder-shared-input`.

The [Encoding TextDecoder interface](https://encoding.spec.whatwg.org/#interface-textdecoder)
accepts `AllowSharedBufferSource`. Web IDL allows fixed shared buffers and views
in that typedef; resizable/growable backing requires an additional attribute the
interface does not have. Both modes reject those inputs before option getters.
Detached fixed ArrayBuffers and views decode as empty, including detachment in
a stream getter. No prototype property is used to infer the backing-store brand.

Pinned Chrome158 rejects even fixed shared input. Its independently measured
isolated context has real SharedArrayBuffer construction, genuine bytes and a
native decoder error. Chrome mode preserves that error; strict mode permits
fixed shared input. The [oracle](../../harness/dom-wpt/oracles/text-decoder-input-0812-shared-profile.json)
records 20 input controls and the six shared cases separately. Its explicit
strict expectations come from Encoding/Web IDL, not a fabricated Chrome pass.

The upstream `encoding/sharedarraybuffer.https.html` WPT is included with its
original isolation headers. Its Chrome failure is an expected failure; strict
mode requires the original assertion to pass. Native Window/worker unit tests
and npm native/WASM tests replay the input controls. No fake shared buffer or
guest prototype override is accepted as a native backing store.
