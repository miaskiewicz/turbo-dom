//! V8 callback boundaries are distinct from an embedder's task boundary.
use std::ffi::c_void;
use std::sync::Once;
use std::sync::atomic::{AtomicUsize, Ordering};

static PLATFORM: Once = Once::new();
static CALLS: AtomicUsize = AtomicUsize::new(0);

fn initialize_v8() {
  PLATFORM.call_once(|| {
    v8::V8::initialize_platform(
      v8::new_unprotected_default_platform(0, false).make_shared(),
    );
    v8::V8::initialize();
  });
}

unsafe extern "C" fn call_completed(_: v8::UnsafeRawIsolatePtr) {
  CALLS.fetch_add(1, Ordering::SeqCst);
}

unsafe extern "C" fn microtasks_completed(
  _: v8::UnsafeRawIsolatePtr,
  data: *mut c_void,
) {
  let count = unsafe { &*(data as *const AtomicUsize) };
  count.fetch_add(1, Ordering::SeqCst);
}

#[test]
fn call_completion_precedes_explicit_microtask_checkpoint() {
  initialize_v8();
  CALLS.store(0, Ordering::SeqCst);
  let checkpoints = AtomicUsize::new(0);
  let data = (&raw const checkpoints).cast_mut().cast::<c_void>();
  let mut isolate = v8::Isolate::new(Default::default());
  isolate.set_microtasks_policy(v8::MicrotasksPolicy::Explicit);
  isolate.add_call_completed_callback(call_completed);
  isolate.add_microtasks_completed_callback(microtasks_completed, data);

  {
    let scope = std::pin::pin!(v8::HandleScope::new(&mut isolate));
    let scope = &mut scope.init();
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    let source = v8::String::new(
      scope,
      "globalThis.completed = false; Promise.resolve().then(() => { completed = true });",
    )
    .unwrap();
    let script = v8::Script::compile(scope, source, None).unwrap();
    script.run(scope).unwrap();
    assert_eq!(CALLS.load(Ordering::SeqCst), 1);
    assert_eq!(checkpoints.load(Ordering::SeqCst), 0);

    scope.perform_microtask_checkpoint();
    assert_eq!(checkpoints.load(Ordering::SeqCst), 1);
    let source = v8::String::new(scope, "completed").unwrap();
    let script = v8::Script::compile(scope, source, None).unwrap();
    assert!(script.run(scope).unwrap().is_true());
    assert_eq!(CALLS.load(Ordering::SeqCst), 2);

    // V8 also reports an attempted checkpoint with an empty queue.
    scope.perform_microtask_checkpoint();
    assert_eq!(checkpoints.load(Ordering::SeqCst), 2);
  }

  isolate.remove_call_completed_callback(call_completed);
  isolate.remove_microtasks_completed_callback(microtasks_completed, data);
  isolate.perform_microtask_checkpoint();
  assert_eq!(checkpoints.load(Ordering::SeqCst), 2);
}
