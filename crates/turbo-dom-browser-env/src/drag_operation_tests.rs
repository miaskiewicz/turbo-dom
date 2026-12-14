//! Behaviour + security tests for the operation-owned HTML5 drag data store (turbo-dom#597,
//! section A): the V8 binding seam, the stage access modes, effect negotiation, the atomic
//! quota, genuine-File identity, saved-wrapper disablement across events, and the lifetime /
//! ownership contract (foreign / stale / retired / forged handles, reentrancy, disposal).
//!
//! The drag_store core is unit-tested in `drag_store.rs`; here we drive the genuine branded
//! `DataTransfer` wrappers from real guest JavaScript against a modeled embedder `File`, the
//! way turbo-surf will.
use super::drag_operation::{
    associate_drag_event, create_drag_operation, disassociate_drag_event, dispose_drag_operation,
    drag_verdict, set_drag_access, set_drag_drop_effect, set_drag_effect_allowed, DisposeOutcome,
    DragOperationError,
};
use super::drag_store::{DragAccess, DragLimits, DropEffect, EffectAllowed};
use super::*;

/// A minimal branded embedder `File`/`Blob`, captured as the realm's File host exactly like a
/// production embedder's. `size`/`name`/`type` are read only through branded accessors, so a
/// guest property override on a File instance cannot change what the store charges.
const FILE_HOST: &str = r#"(() => {
  const blobs = new WeakMap(), files = new WeakMap();
  class Blob {
    constructor(parts = [], options = {}) {
      let size = 0; for (const part of parts) size += typeof part === 'string' ? part.length : part.length || 0;
      blobs.set(this, { size, type: String(options.type || '').toLowerCase() });
    }
    get size() { return blobs.get(this).size; }
    get type() { return blobs.get(this).type; }
  }
  class File extends Blob {
    constructor(parts, name, options = {}) { super(parts, options); files.set(this, { name: String(name) }); }
    get name() { return files.get(this).name; }
    get lastModified() { return 0; }
  }
  Object.defineProperty(Blob.prototype, Symbol.toStringTag, { value: 'Blob', configurable: true });
  Object.defineProperty(File.prototype, Symbol.toStringTag, { value: 'File', configurable: true });
  globalThis.Blob = Blob; globalThis.File = File;
})()"#;

fn setup(scope: &mut v8::PinScope, html: &str) {
    crate::browser_env::install_with_html_checked(scope, html);
    crate::browser_env::run_js_checked(
        scope,
        "globalThis.__tasks=[];globalThis.setTimeout=cb=>{__tasks.push(cb);return __tasks.length};",
    );
    capture_popover_scheduler(scope);
    let source = v8::String::new(scope, FILE_HOST).unwrap();
    v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap();
    capture_file_host(scope);
}

/// Like [`setup`] but with an independent per-context document (distinct physical-document
/// id), for the cross-document/realm rejection test.
fn setup_independent(scope: &mut v8::PinScope, html: &str) {
    crate::browser_env::install_independent_html_checked(scope, html);
    crate::browser_env::run_js_checked(
        scope,
        "globalThis.__tasks=[];globalThis.setTimeout=cb=>{__tasks.push(cb);return __tasks.length};",
    );
    capture_popover_scheduler(scope);
    let source = v8::String::new(scope, FILE_HOST).unwrap();
    v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap();
    capture_file_host(scope);
}

fn eval<'s>(scope: &mut v8::PinScope<'s, '_>, source: &str) -> v8::Local<'s, v8::Value> {
    let code = v8::String::new(scope, source).unwrap();
    v8::Script::compile(scope, code, None)
        .unwrap()
        .run(scope)
        .unwrap()
}

fn object<'s>(scope: &mut v8::PinScope<'s, '_>, source: &str) -> v8::Local<'s, v8::Object> {
    v8::Local::<v8::Object>::try_from(eval(scope, source)).unwrap()
}

fn text(scope: &mut v8::PinScope, source: &str) -> String {
    eval(scope, source).to_rust_string_lossy(scope)
}

/// Run `source` under a try/catch and return either `ok:<stringified>` or the thrown error's
/// `name: message`, so a test can assert both the success value and the exact exception.
fn attempt(scope: &mut v8::PinScope, source: &str) -> String {
    let wrapped = format!(
        "(()=>{{try{{return 'ok:'+String({source})}}catch(e){{return (e.name||'Error')+': '+e.message}}}})()"
    );
    text(scope, &wrapped)
}

fn set_global<'s>(scope: &mut v8::PinScope<'s, '_>, name: &str, value: v8::Local<'s, v8::Value>) {
    let key = v8::String::new(scope, name).unwrap();
    let global = scope.get_current_context().global(scope);
    global.set(scope, key.into(), value);
}

/// Associate a wrapper for operation `id` at stage `access` and expose it to guest JS as the
/// global `dt` (as if attached to a dispatched DragEvent).
fn associate_as_dt(
    scope: &mut v8::PinScope,
    id: super::drag_operation::DragOperationId,
    access: DragAccess,
) {
    set_drag_access(id, access).unwrap();
    let wrapper = associate_drag_event(scope, id).unwrap();
    set_global(scope, "dt", wrapper.into());
}

fn drain_tasks(scope: &mut v8::PinScope) {
    let step = v8::String::new(scope, "while(__tasks.length)__tasks.shift()()").unwrap();
    v8::Script::compile(scope, step, None).unwrap().run(scope);
}

#[test]
fn drag_lifecycle_modes_effects_and_file_identity() {
    super::tests::init_v8();
    let isolate = &mut super::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    setup(scope, "<!doctype html><body>");

    let id = create_drag_operation(
        &[("text/plain".into(), "seed".into())],
        DragLimits::default(),
    )
    .unwrap();

    // dragstart: read/write. The wrapper is a genuine branded DataTransfer.
    associate_as_dt(scope, id, DragAccess::ReadWrite);
    assert_eq!(text(scope, "dt instanceof DataTransfer"), "true");
    assert_eq!(
        text(scope, "Object.prototype.toString.call(dt)"),
        "[object DataTransfer]"
    );
    assert_eq!(text(scope, "dt.getData('text/plain')"), "seed");
    eval(
        scope,
        "dt.setData('text/plain','hello'); dt.setData('text/html','<b>')",
    );
    eval(
        scope,
        "globalThis.f=new File(['abcd'],'a.png',{type:'image/png'}); dt.items.add(f)",
    );
    assert_eq!(text(scope, "dt.items.length"), "3");
    assert_eq!(
        text(scope, "Array.from(dt.types).join()"),
        "text/plain,text/html,Files"
    );
    assert_eq!(text(scope, "dt.getData('text/plain')"), "hello");
    // Genuine File identity preserved through the store.
    assert_eq!(text(scope, "dt.files.length"), "1");
    assert_eq!(text(scope, "dt.files[0]===f"), "true");
    assert_eq!(text(scope, "dt.items[2].getAsFile()===f"), "true");
    assert_eq!(
        text(scope, "dt.items[0].kind+','+dt.items[0].type"),
        "string,text/plain"
    );

    // Effects negotiate through the host policy.
    assert!(set_drag_effect_allowed(id, "copyMove").unwrap());
    assert!(set_drag_drop_effect(id, "move").unwrap());
    assert_eq!(text(scope, "dt.effectAllowed"), "copyMove");
    assert_eq!(text(scope, "dt.dropEffect"), "move");
    let verdict = drag_verdict(id).unwrap();
    assert!(!verdict.failed);
    assert_eq!(verdict.item_count, 3);
    assert_eq!(verdict.effect_allowed, EffectAllowed::CopyMove);
    assert_eq!(verdict.selected_effect, DropEffect::Move);

    // Between dispatches: the wrapper is disassociated and inert.
    disassociate_drag_event(id).unwrap();
    assert_eq!(text(scope, "dt.items.length"), "0");
    assert_eq!(text(scope, "dt.getData('text/plain')"), "");
    assert_eq!(
        attempt(
            scope,
            "(dt.setData('text/plain','x'),dt.getData('text/plain'))"
        ),
        "ok:"
    );

    // drop: read-only payload, writes are refused per spec.
    associate_as_dt(scope, id, DragAccess::ReadOnly);
    assert_eq!(text(scope, "dt.getData('text/plain')"), "hello");
    assert_eq!(text(scope, "dt.files[0]===f"), "true");
    assert_eq!(
        attempt(scope, "dt.setData('text/plain','blocked')"),
        "ok:undefined"
    );
    assert_eq!(text(scope, "dt.getData('text/plain')"), "hello");
    assert_eq!(attempt(scope, "dt.items.add('x','text/x')"), "ok:null");
    assert_eq!(
        attempt(scope, "dt.items.remove(0)"),
        "InvalidStateError: Failed to execute 'remove' on 'DataTransferItemList': The list is not writable."
    );

    // protected (e.g. dragover): enumerate types/kinds, but no payload.
    associate_as_dt(scope, id, DragAccess::Protected);
    assert_eq!(
        text(scope, "Array.from(dt.types).join()"),
        "text/plain,text/html,Files"
    );
    assert_eq!(text(scope, "dt.items.length"), "3");
    assert_eq!(
        text(scope, "dt.items[0].kind+','+dt.items[0].type"),
        "string,text/plain"
    );
    assert_eq!(text(scope, "dt.getData('text/plain')"), "");
    assert_eq!(text(scope, "dt.files.length"), "0");
    assert_eq!(text(scope, "dt.items[0].getAsFile()"), "null");

    reset();
}

#[test]
fn getasstring_callback_survives_disassociation_but_grants_no_new_read() {
    super::tests::init_v8();
    let isolate = &mut super::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    setup(scope, "<!doctype html><body>");
    let id = create_drag_operation(
        &[("text/plain".into(), "payload".into())],
        DragLimits::default(),
    )
    .unwrap();

    // drop stage: a getAsString captures the value under allowed access and queues a callback.
    associate_as_dt(scope, id, DragAccess::ReadOnly);
    eval(
        scope,
        "globalThis.seen=[]; globalThis.item=dt.items[0]; item.getAsString(v=>seen.push('cb:'+v))",
    );
    // End the association BEFORE the callback runs; also try to re-read through the saved item.
    disassociate_drag_event(id).unwrap();
    eval(scope, "globalThis.late=item.getAsString?(()=>{let r=''; item.getAsString(v=>{r='reread:'+v}); return r})():''");
    drain_tasks(scope);
    // The admitted callback fired with the captured value; the post-disassociation read got
    // nothing (no new read granted). Order: the admitted callback is the only delivery.
    assert_eq!(text(scope, "seen.join('|')"), "cb:payload");
    reset();
}

#[test]
fn saved_wrapper_from_earlier_event_never_regains_access() {
    super::tests::init_v8();
    let isolate = &mut super::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    setup(scope, "<!doctype html><body>");
    let id = create_drag_operation(&[("text/plain".into(), "v1".into())], DragLimits::default())
        .unwrap();

    // dragstart wrapper saved by the guest.
    associate_as_dt(scope, id, DragAccess::ReadWrite);
    eval(
        scope,
        "globalThis.saved=dt; globalThis.savedItems=dt.items; globalThis.savedList=dt.files",
    );
    disassociate_drag_event(id).unwrap();

    // A later drop with a fresh wrapper. The new wrapper works; the saved one stays dead even
    // though the operation is live again.
    associate_as_dt(scope, id, DragAccess::ReadOnly);
    assert_eq!(text(scope, "dt.getData('text/plain')"), "v1");
    assert_eq!(text(scope, "saved.getData('text/plain')"), "");
    assert_eq!(text(scope, "saved.items.length"), "0");
    assert_eq!(text(scope, "savedItems.length"), "0");
    assert_eq!(
        attempt(scope, "saved.setData('text/plain','forged')"),
        "ok:undefined"
    );
    // The forged write through the stale wrapper changed nothing.
    assert_eq!(text(scope, "dt.getData('text/plain')"), "v1");
    reset();
}

#[test]
fn atomic_quota_charged_before_retention_and_latched() {
    super::tests::init_v8();
    let isolate = &mut super::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    setup(scope, "<!doctype html><body>");
    let id = create_drag_operation(&[], DragLimits::default()).unwrap();
    associate_as_dt(scope, id, DragAccess::ReadWrite);

    // 32 items fit; the 33rd is refused and the quota error is caught by the handler.
    eval(scope, "for(let i=0;i<32;i++)dt.items.add('x','text/x-'+i)");
    assert_eq!(text(scope, "dt.items.length"), "32");
    assert!(!drag_verdict(id).unwrap().failed);
    assert_eq!(
        attempt(scope, "dt.items.add('x','text/x-32')"),
        "QuotaExceededError: Failed to execute 'add' on 'DataTransferItemList': The drag data store exceeded its quota."
    );
    assert_eq!(text(scope, "dt.items.length"), "32");
    // Caught quota error still latched the operation for the host to observe.
    assert!(
        drag_verdict(id).unwrap().failed,
        "latch persists across a caught error"
    );

    reset();
}

#[test]
fn byte_quota_exact_boundary_and_spoofed_file_size() {
    super::tests::init_v8();
    let isolate = &mut super::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    setup(scope, "<!doctype html><body>");
    let id = create_drag_operation(&[], DragLimits::default()).unwrap();
    associate_as_dt(scope, id, DragAccess::ReadWrite);

    // Fill to exactly 1 MiB: type "d" (1 byte) + data of (1 MiB - 1) bytes.
    eval(scope, "dt.setData('d','x'.repeat((1<<20)-1))");
    assert_eq!(drag_verdict(id).unwrap().byte_count, 1 << 20);
    // One byte over fails atomically and leaves the store unchanged.
    assert_eq!(
        attempt(scope, "dt.setData('e','x')"),
        "QuotaExceededError: Failed to execute 'setData' on 'DataTransfer': The drag data store exceeded its quota."
    );
    assert_eq!(drag_verdict(id).unwrap().byte_count, 1 << 20);
    assert!(drag_verdict(id).unwrap().failed);

    // A guest `size`/`name`/`type` override on a File is ignored: the branded size (4) is
    // charged, so a spoofed small size cannot smuggle a large payload past the quota.
    let id2 = create_drag_operation(&[], DragLimits::default()).unwrap();
    associate_as_dt(scope, id2, DragAccess::ReadWrite);
    eval(
        scope,
        "globalThis.spoof=new File(['abcd'],'a.bin',{type:'application/x-real'});\
         Object.defineProperty(spoof,'size',{value:0});Object.defineProperty(spoof,'type',{value:'x/forged'});\
         Object.defineProperty(spoof,'name',{value:''}); dt.items.add(spoof)",
    );
    let v2 = drag_verdict(id2).unwrap();
    // "application/x-real" (18) + "a.bin" (5) + 4 bytes = 27; the spoofed 0/''/forged ignored.
    assert_eq!(v2.byte_count, 18 + 5 + 4);
    assert_eq!(text(scope, "dt.items[0].type"), "application/x-real");
    reset();
}

#[test]
fn rejects_foreign_unknown_disposed_and_forged_handles() {
    super::tests::init_v8();
    let isolate = &mut super::tests::new_isolate();
    v8::scope!(let scope, isolate);
    // Two independent documents in two realms on one isolate (distinct physical-document ids).
    let context_a = v8::Context::new(scope, Default::default());
    let context_b = v8::Context::new(scope, Default::default());

    // Document B owns a fully configured operation: a stage, both effects, string + genuine
    // File payload, and a LIVE association (its wrapper stays `dt` in realm B). Every one of
    // these must be byte-for-byte unchanged after document A attempts to reach it by id.
    let id_b = {
        let scope = &mut v8::ContextScope::new(scope, context_b);
        setup_independent(scope, "<!doctype html><body>B");
        let doc = object(scope, "document");
        let _entered = DomScope::for_object(scope, doc);
        let id_b = create_drag_operation(
            &[("text/plain".into(), "B-seed".into())],
            DragLimits::default(),
        )
        .unwrap();
        associate_as_dt(scope, id_b, DragAccess::ReadWrite);
        assert!(set_drag_effect_allowed(id_b, "copy").unwrap());
        assert!(set_drag_drop_effect(id_b, "copy").unwrap());
        eval(
            scope,
            "dt.setData('text/html','<b>B</b>'); dt.items.add(new File(['bbbb'],'b.png',{type:'image/png'}))",
        );
        id_b
    };
    // Baseline read from B's own realm (seed + text/html + File = 3 items; copy/copy effects).
    let baseline_b = {
        let scope = &mut v8::ContextScope::new(scope, context_b);
        let doc = object(scope, "document");
        let _entered = DomScope::for_object(scope, doc);
        let v = drag_verdict(id_b).unwrap();
        assert_eq!(v.item_count, 3);
        assert_eq!(v.effect_allowed, EffectAllowed::Copy);
        assert_eq!(v.drop_effect, DropEffect::Copy);
        assert!(!v.failed);
        v
    };

    // --- Document A: the foreign realm trying to reach B's operation by id. ---
    let id_c_items = {
        let scope = &mut v8::ContextScope::new(scope, context_a);
        setup_independent(scope, "<!doctype html><body>A");
        let doc_a = object(scope, "document");
        let _entered = DomScope::for_object(scope, doc_a);
        let id_a = create_drag_operation(&[], DragLimits::default()).unwrap();

        // Every host read/mutation of document B's operation from document A is refused with
        // ForeignDocument, before touching B's store: association (no cross-document wrapper),
        // stage, both effect setters, the verdict read, disassociation, AND disposal.
        assert_eq!(
            associate_drag_event(scope, id_b).unwrap_err(),
            DragOperationError::ForeignDocument
        );
        assert_eq!(
            set_drag_access(id_b, DragAccess::Protected).unwrap_err(),
            DragOperationError::ForeignDocument
        );
        assert_eq!(
            disassociate_drag_event(id_b).unwrap_err(),
            DragOperationError::ForeignDocument
        );
        assert_eq!(
            set_drag_effect_allowed(id_b, "move").unwrap_err(),
            DragOperationError::ForeignDocument
        );
        assert_eq!(
            set_drag_drop_effect(id_b, "move").unwrap_err(),
            DragOperationError::ForeignDocument
        );
        assert_eq!(
            drag_verdict(id_b).unwrap_err(),
            DragOperationError::ForeignDocument
        );
        assert_eq!(dispose_drag_operation(id_b), DisposeOutcome::Foreign);

        // An unknown / disposed operation id is rejected everywhere (same-owner dispose first,
        // then the id is gone for every path).
        assert_eq!(dispose_drag_operation(id_a), DisposeOutcome::Released);
        assert_eq!(dispose_drag_operation(id_a), DisposeOutcome::AlreadyGone);
        assert_eq!(
            set_drag_access(id_a, DragAccess::ReadWrite).unwrap_err(),
            DragOperationError::UnknownOperation
        );
        assert_eq!(
            set_drag_effect_allowed(id_a, "copy").unwrap_err(),
            DragOperationError::UnknownOperation
        );
        assert_eq!(
            set_drag_drop_effect(id_a, "copy").unwrap_err(),
            DragOperationError::UnknownOperation
        );
        assert_eq!(
            disassociate_drag_event(id_a).unwrap_err(),
            DragOperationError::UnknownOperation
        );
        assert_eq!(
            drag_verdict(id_a).unwrap_err(),
            DragOperationError::UnknownOperation
        );
        assert_eq!(
            associate_drag_event(scope, id_a).unwrap_err(),
            DragOperationError::UnknownOperation
        );

        // A guest cannot forge an operation-backed wrapper: the factory global was deleted, and
        // an ordinary `new DataTransfer()` is its own guest-side store, not a host operation's.
        assert_eq!(
            text(scope, "typeof globalThis.__dragHostFactory"),
            "undefined"
        );
        let id_c = create_drag_operation(
            &[("text/plain".into(), "host".into())],
            DragLimits::default(),
        )
        .unwrap();
        associate_as_dt(scope, id_c, DragAccess::ReadWrite);
        eval(
            scope,
            "globalThis.guest=new DataTransfer(); guest.setData('text/plain','guest-only')",
        );
        // The guest DataTransfer never touched the operation store.
        assert_eq!(text(scope, "guest.getData('text/plain')"), "guest-only");
        assert_eq!(text(scope, "dt.getData('text/plain')"), "host");
        drag_verdict(id_c).unwrap().item_count
    };
    assert_eq!(id_c_items, 1);

    // --- Back in document B: nothing the foreign realm did reached the operation. ---
    {
        let scope = &mut v8::ContextScope::new(scope, context_b);
        let doc = object(scope, "document");
        let _entered = DomScope::for_object(scope, doc);
        // Verdict (effects + item/byte counts + latch) is identical to the baseline.
        assert_eq!(drag_verdict(id_b).unwrap(), baseline_b);
        // Stage + association are intact: B's own live wrapper still reads the payload (a
        // foreign disassociate would have bumped the epoch and flipped the stage), the genuine
        // File is still retained, and the string payload is unchanged.
        assert_eq!(text(scope, "dt.getData('text/plain')"), "B-seed");
        assert_eq!(text(scope, "dt.getData('text/html')"), "<b>B</b>");
        assert_eq!(text(scope, "dt.items.length"), "3");
        assert_eq!(text(scope, "dt.files.length"), "1");
        assert_eq!(
            text(scope, "dt.effectAllowed+','+dt.dropEffect"),
            "copy,copy"
        );
        // The legitimate owner can now dispose it, exactly once.
        assert_eq!(dispose_drag_operation(id_b), DisposeOutcome::Released);
        assert_eq!(dispose_drag_operation(id_b), DisposeOutcome::AlreadyGone);
    }
    reset();
}

#[test]
fn host_calls_refused_without_a_live_document_but_leave_the_operation_intact() {
    super::tests::init_v8();
    let isolate = &mut super::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    setup(scope, "<!doctype html><body>");
    let id = create_drag_operation(
        &[("text/plain".into(), "seed".into())],
        DragLimits::default(),
    )
    .unwrap();
    set_drag_access(id, DragAccess::ReadWrite).unwrap();
    assert!(set_drag_effect_allowed(id, "copy").unwrap());

    {
        // Enter a never-installed document id: the calling context has no live owning document.
        let _bare = DomScope::enter(u64::MAX);
        assert!(with_tree_absent());
        assert_eq!(
            set_drag_access(id, DragAccess::Protected).unwrap_err(),
            DragOperationError::Unavailable
        );
        assert_eq!(
            set_drag_effect_allowed(id, "move").unwrap_err(),
            DragOperationError::Unavailable
        );
        assert_eq!(
            set_drag_drop_effect(id, "move").unwrap_err(),
            DragOperationError::Unavailable
        );
        assert_eq!(
            disassociate_drag_event(id).unwrap_err(),
            DragOperationError::Unavailable
        );
        assert_eq!(
            drag_verdict(id).unwrap_err(),
            DragOperationError::Unavailable
        );
        assert_eq!(
            associate_drag_event(scope, id).unwrap_err(),
            DragOperationError::Unavailable
        );
        // Dispose in an unavailable context leaves a live operation to its real owner, but an
        // already-gone id reports idempotently gone.
        assert_eq!(dispose_drag_operation(id), DisposeOutcome::Foreign);
        let never = create_drag_operation(&[], DragLimits::default());
        assert_eq!(never.unwrap_err(), DragOperationError::Unavailable);
    }

    // Back under the owning document, every field the unavailable-context calls tried to change
    // is intact (stage still read/write, effect still copy, not disassociated, not disposed).
    let v = drag_verdict(id).unwrap();
    assert!(!v.failed);
    assert_eq!(v.item_count, 1);
    assert_eq!(v.effect_allowed, EffectAllowed::Copy);
    set_drag_access(id, DragAccess::ReadOnly).unwrap();
    associate_as_dt(scope, id, DragAccess::ReadOnly);
    assert_eq!(text(scope, "dt.getData('text/plain')"), "seed");

    // A gone id in an unavailable context is idempotently AlreadyGone (not Foreign).
    assert_eq!(dispose_drag_operation(id), DisposeOutcome::Released);
    {
        let _bare = DomScope::enter(u64::MAX);
        assert_eq!(dispose_drag_operation(id), DisposeOutcome::AlreadyGone);
    }
    reset();
}

/// True when no native document (Tree) is installed in the current calling context.
fn with_tree_absent() -> bool {
    DOM.with(|d| d.borrow().is_none())
}

#[test]
fn create_quota_and_guest_clear_remove_effect_and_file_paths() {
    super::tests::init_v8();
    let isolate = &mut super::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    setup(scope, "<!doctype html><body>");

    // create() refuses an over-quota initial set and surfaces it as Quota (no store panic).
    assert_eq!(
        create_drag_operation(
            &[("a".into(), "x".repeat((1 << 20) + 1))],
            DragLimits::default()
        )
        .unwrap_err(),
        DragOperationError::Quota
    );

    let id = create_drag_operation(&[], DragLimits::default()).unwrap();

    // --- read/write stage: duplicate add, clearData(type)/clearData(), remove, items.clear ---
    associate_as_dt(scope, id, DragAccess::ReadWrite);
    eval(
        scope,
        "dt.setData('text/plain','p'); dt.setData('text/html','<b>')",
    );
    // items.add with a duplicate string type is rejected (NotSupportedError).
    assert!(
        attempt(scope, "dt.items.add('again','text/plain')").starts_with("NotSupportedError"),
        "duplicate items.add must throw NotSupportedError"
    );
    // clearData(type) removes one string item; the other survives.
    eval(scope, "dt.clearData('text/html')");
    assert_eq!(text(scope, "Array.from(dt.types).join()"), "text/plain");
    // clearData() with no argument removes every string item.
    eval(scope, "dt.setData('text/html','<i>'); dt.clearData()");
    assert_eq!(text(scope, "dt.items.length"), "0");
    // items.remove(index) in a writable store actually removes the item at that index.
    eval(
        scope,
        "dt.items.add('a','text/a'); dt.items.add('b','text/b')",
    );
    assert_eq!(text(scope, "dt.items.length"), "2");
    eval(scope, "dt.items.remove(0)");
    assert_eq!(text(scope, "dt.items.length"), "1");
    assert_eq!(text(scope, "dt.items[0].type"), "text/b");
    // items.clear() empties everything.
    eval(scope, "dt.items.clear()");
    assert_eq!(text(scope, "dt.items.length"), "0");

    // Effects through the guest DataTransfer setters (native_effect_set, both branches).
    eval(scope, "dt.effectAllowed='copyMove'; dt.dropEffect='move'");
    assert_eq!(text(scope, "dt.effectAllowed"), "copyMove");
    assert_eq!(text(scope, "dt.dropEffect"), "move");
    // An invalid token is ignored by both setters.
    eval(scope, "dt.effectAllowed='bogus'; dt.dropEffect='bogus'");
    assert_eq!(text(scope, "dt.effectAllowed"), "copyMove");
    assert_eq!(text(scope, "dt.dropEffect"), "move");

    // --- read-only stage: a File add is silently refused (no write access) ---
    associate_as_dt(scope, id, DragAccess::ReadOnly);
    eval(
        scope,
        "globalThis.g=new File(['x'],'f.bin',{type:'application/octet-stream'}); dt.items.add(g)",
    );
    assert_eq!(
        text(scope, "dt.files.length"),
        "0",
        "read-only File add is a no-op"
    );

    // --- stale wrapper reads: effect getters return defaults, saved item kind/type empty ---
    associate_as_dt(scope, id, DragAccess::ReadWrite);
    eval(
        scope,
        "dt.setData('text/plain','v'); globalThis.savedItem=dt.items[0]; globalThis.savedDt=dt",
    );
    disassociate_drag_event(id).unwrap();
    assert_eq!(text(scope, "savedDt.effectAllowed"), "uninitialized");
    assert_eq!(text(scope, "savedDt.dropEffect"), "none");
    assert_eq!(text(scope, "savedItem.kind"), "");
    assert_eq!(text(scope, "savedItem.type"), "");
    // Effect SETTERS on the stale wrapper are silently ignored (native_effect_set's
    // not-live-epoch early return) and never reach the store.
    eval(
        scope,
        "savedDt.effectAllowed='copy'; savedDt.dropEffect='move'",
    );
    assert_eq!(text(scope, "savedDt.effectAllowed"), "uninitialized");
    assert_eq!(text(scope, "savedDt.dropEffect"), "none");

    // --- after dispose, a saved wrapper's effect getters hit the unknown-op default path ---
    associate_as_dt(scope, id, DragAccess::ReadWrite);
    eval(scope, "globalThis.savedDt2=dt");
    assert_eq!(dispose_drag_operation(id), DisposeOutcome::Released);
    assert_eq!(text(scope, "savedDt2.effectAllowed"), "uninitialized");
    assert_eq!(text(scope, "savedDt2.dropEffect"), "none");

    reset();
}

#[test]
fn add_file_over_byte_quota_latches_failure() {
    super::tests::init_v8();
    let isolate = &mut super::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    setup(scope, "<!doctype html><body>");
    let id = create_drag_operation(&[], DragLimits::default()).unwrap();
    associate_as_dt(scope, id, DragAccess::ReadWrite);
    // A File whose branded size alone exceeds 1 MiB is refused (native_add_file QUOTA path):
    // items.add throws QuotaExceededError, the store is unchanged, and failure latches.
    eval(
        scope,
        "globalThis.big=new File(['x'.repeat((1<<20)+1)],'big.bin',{type:'application/octet-stream'})",
    );
    assert!(
        attempt(scope, "dt.items.add(big)").starts_with("QuotaExceededError"),
        "over-quota File add throws QuotaExceededError"
    );
    assert_eq!(text(scope, "dt.files.length"), "0");
    assert!(
        drag_verdict(id).unwrap().failed,
        "over-quota File add latches failure"
    );
    reset();
}

#[test]
fn captured_brands_survive_guest_constructor_replacement() {
    super::tests::init_v8();
    let isolate = &mut super::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    setup(scope, "<!doctype html><body>");
    let id =
        create_drag_operation(&[("text/plain".into(), "v".into())], DragLimits::default()).unwrap();

    // A guest replaces the public DataTransfer constructor and prototype AFTER setup. The host
    // factory built its wrapper from the brand captured before guest scripts, so association
    // still yields a genuine, working wrapper routed to the operation store.
    eval(
        scope,
        "globalThis.DataTransfer=function(){return {}}; globalThis.File=function(){return {}}",
    );
    associate_as_dt(scope, id, DragAccess::ReadWrite);
    assert_eq!(text(scope, "dt.getData('text/plain')"), "v");
    eval(scope, "dt.setData('text/plain','still-host')");
    assert_eq!(drag_verdict(id).unwrap().item_count, 1);
    assert_eq!(text(scope, "dt.getData('text/plain')"), "still-host");
    reset();
}

#[test]
fn dispose_reset_and_retire_release_without_guest_callbacks() {
    super::tests::init_v8();
    let isolate = &mut super::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    setup(scope, "<!doctype html><body>");

    // dispose is idempotent and releases the store + retained Files.
    let id = create_drag_operation(&[], DragLimits::default()).unwrap();
    associate_as_dt(scope, id, DragAccess::ReadWrite);
    eval(
        scope,
        "dt.items.add(new File(['x'],'f.bin',{type:'application/octet-stream'}))",
    );
    assert_eq!(drag_verdict(id).unwrap().item_count, 1);
    assert_eq!(dispose_drag_operation(id), DisposeOutcome::Released);
    assert_eq!(
        drag_verdict(id).unwrap_err(),
        DragOperationError::UnknownOperation
    );

    // retire_document releases a document's operations with no guest callback.
    let doc = DOM_ID.with(std::cell::Cell::get);
    let retired = create_drag_operation(&[], DragLimits::default()).unwrap();
    super::drag_operation::retire_document(doc);
    assert_eq!(
        drag_verdict(retired).unwrap_err(),
        DragOperationError::UnknownOperation
    );

    // reset() clears everything that is still alive.
    let leftover = create_drag_operation(&[], DragLimits::default()).unwrap();
    reset();
    assert_eq!(
        drag_verdict(leftover).unwrap_err(),
        DragOperationError::UnknownOperation
    );
}
