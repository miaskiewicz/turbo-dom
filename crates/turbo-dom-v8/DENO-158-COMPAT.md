# Deno 0.412.5 and V8 158 compatibility probe

This is a producer-local probe. It does not alter turbo-surf or claim that its
runtime accepts V8 158. `scripts/probe_deno_158.py` verifies the published
`turbo-surf-deno-v8 0.4.1` archive SHA256
`babfa55d13caf3b4d7ac1830c64180e26ae1c8465343a2645616367f5d76e810`
and changes only its `turbo-dom-v8` requirement from `~150.4` to `~158.0`.
The Deno core archive is `turbo-surf-deno-core 0.412.5`, SHA256
`aec0d1bc4faf42bd3e909accb722be36071d003eb7a2922b4c7dadf400f08ef1`.
The probe also includes `turbo-surf-serde-v8 0.321.1`. The isolated Cargo
graph resolves one `turbo-dom-v8 158.0.0` through the facade.

The first `cargo check --offline --locked -j1` against the exact macOS arm64
SDK reached Deno core and reported 25 E0133 errors, all caused by
`Global::<T>::open` becoming `unsafe` in rusty_v8 158. The method's documented
contract requires its isolate to remain alive and accessible on the current
thread for the returned reference's lifetime, with a Locker held when shared.
It checks isolate ownership and access at runtime. The reviewed local patch
`patches/deno-core-global-open-158.patch` adds an explicit unsafe block at
each call, with the local safety invariant stated beside it.

| Source group | Calls | Handle and scope lifetime review |
|---|---:|---|
| `error.rs` | 2 | Callback globals are cloned from exception state and used synchronously in the active exception scope. |
| `modules/map/dynamic.rs` | 13 | Resolver globals are moved into local waiter/import records or kept rooted in module state; module and promise globals are read within the active module scope. No returned reference crosses an await. |
| `modules/map.rs` | 1 | The module handle is obtained from the live module map and read within the same scope. |
| `ops_builtin_v8.rs` | 1 | The Wasm streaming callback global is invoked synchronously in the op's active V8 scope. |
| `runtime/jsrealm.rs` | 1 | The realm owns its context global through teardown; the context is read before the realm or isolate is disposed. |
| `runtime/jsruntime.rs` | 7 | Function/callback globals are held by the runtime or borrowed from context state and used synchronously while the scope and owning state remain live. |

These source invariants justify the local call-site patch for a compile probe;
they do not replace runtime tests. In particular, Deno startup, dynamic
imports, callbacks, Wasm streaming, realm teardown, and rejection handling
must be exercised with the patched engine before a downstream release.
No unsafe API change is made to rusty_v8 itself.
