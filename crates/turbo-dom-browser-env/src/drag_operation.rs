//! The host side of the operation-owned HTML5 drag data store (turbo-dom#597, section A).
//!
//! An operation binds one [`DragData`] store (the pure accounting/quota/effect core) to a
//! physical document and to the genuine `File` values its items carry, under a thread-local
//! registry. The host creates an operation, associates a genuine branded `DataTransfer`
//! wrapper for one drag-event dispatch (an *epoch*), moves the stage access mode through the
//! drag, reads the host-owned verdict without any guest getter, and disposes the operation
//! when the drag ends. Disassociation bumps the epoch, so a wrapper (or item/list) saved
//! from an earlier dispatch can never regain access in a later event — the native dispatch
//! rejects a stale epoch on every access path.
//!
//! Only the host API (re-exported from `host_internals`) creates operations, so an ordinary
//! `new DataTransfer()` never enters this registry and stays entirely guest-side.
use super::drag_store::{DragAccess, DragData, DragError, DragLimits, DropEffect, EffectAllowed};
use super::{dom_id_of, with_tree, DOM_ID};
use std::cell::RefCell;

/// A host handle to one drag operation. Opaque; only valid for the isolate/thread and
/// document it was created on.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct DragOperationId(u64);

/// Why a host drag-operation call was refused.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DragOperationError {
    /// The initial data, or a validated write, exceeds the operation's limits.
    Quota,
    /// No live operation has this id (never created, or already disposed/retired).
    UnknownOperation,
    /// The target node/event/document is not the operation's own physical document.
    ForeignDocument,
    /// No native document is installed in the current context.
    Unavailable,
}

/// The host-owned verdict, read without invoking any guest getter or serialization hook.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DragVerdict {
    /// The quota/error latch: `true` once any write was refused for quota, even if the guest
    /// caught the surfaced error.
    pub failed: bool,
    pub item_count: usize,
    pub byte_count: usize,
    pub effect_allowed: EffectAllowed,
    pub drop_effect: DropEffect,
    /// The negotiated drag operation (default policy; the embedder may override).
    pub selected_effect: DropEffect,
}

/// The checked result of [`dispose_drag_operation`], so an embedder can retire an owner when
/// cleanup is uncertain.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DisposeOutcome {
    /// The operation existed, is owned by the current live document, and was released.
    Released,
    /// No such operation (already disposed/retired): disposal is idempotent.
    AlreadyGone,
    /// The operation exists but is NOT owned by the live document installed in the calling
    /// context (a foreign owner, or no live owning document at all). Disposal is refused and
    /// the operation is left intact for its real owner; document-wide teardown goes through
    /// [`retire_document`] / [`reset`], which release without any current-document check.
    Foreign,
}

struct Operation {
    store: DragData,
    doc_id: u64,
    /// The current association epoch. A wrapper created by [`associate_drag_event`] records
    /// this value; a later disassociation or re-association bumps it, invalidating the old
    /// wrapper. `0` means no wrapper is currently associated.
    epoch: u64,
    /// Genuine `File` values retained by token, so item reads preserve File identity.
    files: Vec<(u64, v8::Global<v8::Value>)>,
    next_file_token: u64,
}

#[derive(Default)]
struct Registry {
    next_id: u64,
    ops: std::collections::HashMap<u64, Operation>,
}

thread_local! {
    static REGISTRY: RefCell<Registry> = RefCell::new(Registry::default());
}

/// Release every operation (teardown). Called from `browser_env::reset`; dropping the File
/// globals here is safe because the isolate is still alive at reset time.
pub(crate) fn reset() {
    let _ = REGISTRY.try_with(|r| r.borrow_mut().ops.clear());
}

/// Release every operation owned by a retired document, without any guest callback.
pub(crate) fn retire_document(doc_id: u64) {
    let _ = REGISTRY.try_with(|r| r.borrow_mut().ops.retain(|_, op| op.doc_id != doc_id));
}

fn with_op<R>(id: DragOperationId, f: impl FnOnce(&mut Operation) -> R) -> Option<R> {
    REGISTRY.with(|r| r.borrow_mut().ops.get_mut(&id.0).map(f))
}

/// Run `f` against the operation ONLY when the live document installed in the calling context
/// is the operation's own owner — the exact ownership contract [`associate_drag_event`]
/// enforces, applied to every host read/mutation so a call entered while document A is active
/// can never touch document B's operation by id alone. Checked in the order `associate` uses:
///
/// 1. The id must name a live operation (else [`UnknownOperation`]) — disposed, retired or
///    never-created ids are refused everywhere, exactly as before this guard.
/// 2. A live native document must be installed in the calling context (else [`Unavailable`]):
///    the same liveness `create_drag_operation` requires to bind an owner, so an operation can
///    never be reached from a context that has no owning document of its own.
/// 3. That live document must be the operation's own owner (else [`ForeignDocument`]).
///
/// [`Unavailable`]: DragOperationError::Unavailable
/// [`UnknownOperation`]: DragOperationError::UnknownOperation
/// [`ForeignDocument`]: DragOperationError::ForeignDocument
fn with_owned_op<R>(
    id: DragOperationId,
    f: impl FnOnce(&mut Operation) -> R,
) -> Result<R, DragOperationError> {
    // `Some(doc)` is the live document installed in the calling context; `None` means no
    // native document is installed at all.
    let current_doc = with_tree(|_| DOM_ID.with(std::cell::Cell::get));
    REGISTRY.with(|r| {
        let mut reg = r.borrow_mut();
        let Some(op) = reg.ops.get_mut(&id.0) else {
            return Err(DragOperationError::UnknownOperation);
        };
        match current_doc {
            None => Err(DragOperationError::Unavailable),
            Some(doc) if op.doc_id != doc => Err(DragOperationError::ForeignDocument),
            Some(_) => Ok(f(op)),
        }
    })
}

/// Create a document-owned drag operation with initial string data, validated atomically
/// against `limits`. The store starts disassociated; the host sets the stage mode on
/// association. Binds to the document currently installed in the calling context.
pub fn create_drag_operation(
    initial: &[(String, String)],
    limits: DragLimits,
) -> Result<DragOperationId, DragOperationError> {
    let doc_id = DOM_ID.with(std::cell::Cell::get);
    if with_tree(|_| ()).is_none() {
        return Err(DragOperationError::Unavailable);
    }
    let store = DragData::create(initial, limits).map_err(|e| match e {
        DragError::OverQuota => DragOperationError::Quota,
        DragError::DuplicateType => DragOperationError::Quota,
    })?;
    Ok(REGISTRY.with(|r| {
        let mut reg = r.borrow_mut();
        reg.next_id += 1;
        let id = reg.next_id;
        reg.ops.insert(
            id,
            Operation {
                store,
                doc_id,
                epoch: 0,
                files: Vec::new(),
                next_file_token: 1,
            },
        );
        DragOperationId(id)
    }))
}

/// Set the operation's stage access mode (the issue's required stage policy).
pub fn set_drag_access(id: DragOperationId, access: DragAccess) -> Result<(), DragOperationError> {
    with_owned_op(id, |op| op.store.set_access(access))
}

/// Associate a genuine, branded `DataTransfer` wrapper with the operation for one drag-event
/// dispatch, sharing the operation store. Bumps the association epoch, so any wrapper from an
/// earlier dispatch is disabled. Returns the wrapper for the embedder to attach to a genuine
/// `DragEvent` (`new DragEvent(type, { dataTransfer })`) in this realm. The operation must be
/// the calling document's own (same physical document / realm).
pub fn associate_drag_event<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    id: DragOperationId,
) -> Result<v8::Local<'s, v8::Object>, DragOperationError> {
    let epoch = with_owned_op(id, |op| {
        op.epoch += 1;
        op.epoch
    })?;
    create_host_data_transfer(scope, id.0, epoch).ok_or(DragOperationError::Unavailable)
}

/// End the current event's association in the host's `finally` path. Bumps the epoch so saved
/// wrappers/items/lists can never regain access during a later event. Idempotent.
pub fn disassociate_drag_event(id: DragOperationId) -> Result<(), DragOperationError> {
    with_owned_op(id, |op| {
        op.epoch += 1;
        op.store.set_access(DragAccess::Disassociated);
    })
}

/// Set `effectAllowed` on the operation store (admitted only in read/write — `dragstart`).
pub fn set_drag_effect_allowed(
    id: DragOperationId,
    value: &str,
) -> Result<bool, DragOperationError> {
    with_owned_op(id, |op| op.store.set_effect_allowed(value))
}

/// Set `dropEffect` on the operation store (the embedder's negotiation input).
pub fn set_drag_drop_effect(id: DragOperationId, value: &str) -> Result<bool, DragOperationError> {
    with_owned_op(id, |op| op.store.set_drop_effect(value))
}

/// Read the host-owned verdict (quota/error latch and effect outcome) without invoking any
/// guest getter or serialization hook.
pub fn drag_verdict(id: DragOperationId) -> Result<DragVerdict, DragOperationError> {
    with_owned_op(id, |op| DragVerdict {
        failed: op.store.failed(),
        item_count: op.store.item_count(),
        byte_count: op.store.byte_count(),
        effect_allowed: op.store.effect_allowed(),
        drop_effect: op.store.drop_effect(),
        selected_effect: op.store.selected_effect(),
    })
}

/// Idempotently release operation-owned references (store, retained Files, wrapper epoch) for
/// the live document that owns the operation. Mirrors the ownership contract of the other host
/// calls: a dispose entered while another document is active (or with no live owning document
/// at all) is refused with [`DisposeOutcome::Foreign`] and leaves the operation intact for its
/// real owner — document-wide teardown is [`retire_document`] / [`reset`], which release every
/// operation of a document without a current-document check and without any guest callback.
/// Returns a checked outcome so the embedder can retire an owner when cleanup is uncertain.
pub fn dispose_drag_operation(id: DragOperationId) -> DisposeOutcome {
    // `Some(doc)` is the live document installed in the calling context; `None` means no
    // native document is installed. An already-gone id is idempotently gone either way; a live
    // operation is released only for its own live owner, and otherwise left intact (`Foreign`).
    let current_doc = with_tree(|_| DOM_ID.with(std::cell::Cell::get));
    REGISTRY.with(|r| {
        let mut reg = r.borrow_mut();
        match reg.ops.get(&id.0) {
            None => DisposeOutcome::AlreadyGone,
            Some(op) if current_doc != Some(op.doc_id) => DisposeOutcome::Foreign,
            Some(_) => {
                reg.ops.remove(&id.0);
                DisposeOutcome::Released
            }
        }
    })
}

// ---- native dispatch (called by file_inputs.rs for an associated DataTransfer) -----------

/// Outcome codes returned to the JS access paths (`file_inputs.js`). Kept in sync with the
/// `hostDrag` switch there.
pub(crate) mod code {
    pub const OK: i32 = 0;
    /// Refused because the stage mode / disassociation does not permit the write (silent in
    /// the standard DataTransfer access paths).
    pub const NOOP: i32 = 1;
    /// Over-quota: the store latched failure and the access path throws.
    pub const QUOTA: i32 = 2;
    /// Duplicate string type on `items.add(data, type)` (throws `NotSupportedError`).
    pub const DUPLICATE: i32 = 3;
}

/// Is the wrapper live for this access? The wrapper's epoch must be the operation's current
/// one (a stale epoch means it was disassociated or belongs to an earlier dispatch), AND the
/// operation must belong to the document currently installed in the calling realm. The
/// latter is defensive: a host wrapper is only ever created by [`associate_drag_event`] for
/// the current document and its per-realm brand record cannot be read from another realm, so
/// in legitimate use the ids already agree; the check refuses any access that does not.
fn live_epoch(op: &Operation, epoch: u64) -> bool {
    op.epoch != 0 && op.epoch == epoch && op.doc_id == DOM_ID.with(std::cell::Cell::get)
}

/// A string write (`setData` / `items.add(data,type)`). `replace` is `setData`'s behaviour
/// (replace same-type), otherwise `items.add`'s (reject duplicate).
pub(crate) fn native_write_string(id: u64, epoch: u64, replace: bool, ty: &str, data: &str) -> i32 {
    with_op(DragOperationId(id), |op| {
        if !live_epoch(op, epoch) || !op.store.access().can_write() {
            return code::NOOP;
        }
        let result = if replace {
            op.store.set_data(ty, data)
        } else {
            op.store.add_string(ty, data)
        };
        match result {
            Ok(()) => code::OK,
            Err(DragError::OverQuota) => code::QUOTA,
            Err(DragError::DuplicateType) => code::DUPLICATE,
        }
    })
    .unwrap_or(code::NOOP)
}

/// Read a string value (`getData`). Returns `None` without payload-read access.
pub(crate) fn native_get_data(id: u64, epoch: u64, ty: &str) -> Option<String> {
    with_op(DragOperationId(id), |op| {
        if live_epoch(op, epoch) && op.store.access().can_read_payload() {
            op.store.get_data(ty).map(str::to_string)
        } else {
            None
        }
    })
    .flatten()
}

/// `clearData(type?)`. No-op without write access.
pub(crate) fn native_clear_data(id: u64, epoch: u64, ty: Option<&str>) {
    with_op(DragOperationId(id), |op| {
        if live_epoch(op, epoch) && op.store.access().can_write() {
            match ty {
                Some(ty) => op.store.clear_data(ty),
                None => op.store.clear_strings(),
            }
        }
    });
}

/// `items.clear()` — removes every item. No-op without write access.
pub(crate) fn native_clear_all(id: u64, epoch: u64) {
    with_op(DragOperationId(id), |op| {
        if live_epoch(op, epoch) && op.store.access().can_write() {
            op.store.clear_all();
        }
    });
}

/// `items.remove(index)`. Returns [`code::OK`] when the write was permitted (the index is
/// then removed if in range, else it is a silent no-op per spec), or [`code::NOOP`] when the
/// store is not in read/write mode — the JS path then throws `InvalidStateError`.
pub(crate) fn native_remove(id: u64, epoch: u64, index: usize) -> i32 {
    with_op(DragOperationId(id), |op| {
        if live_epoch(op, epoch) && op.store.access().can_write() {
            op.store.remove(index);
            code::OK
        } else {
            code::NOOP
        }
    })
    .unwrap_or(code::NOOP)
}

/// `DataTransferItem.kind` at `index`, or empty string without enumeration access / out of
/// range.
pub(crate) fn native_item_kind(id: u64, epoch: u64, index: usize) -> String {
    with_op(DragOperationId(id), |op| {
        if live_epoch(op, epoch) && op.store.access().can_enumerate() {
            op.store.item_kind(index).unwrap_or("").to_string()
        } else {
            String::new()
        }
    })
    .unwrap_or_default()
}

/// `DataTransferItem.type` at `index`, or empty string without enumeration access / out of
/// range.
pub(crate) fn native_item_type(id: u64, epoch: u64, index: usize) -> String {
    with_op(DragOperationId(id), |op| {
        if live_epoch(op, epoch) && op.store.access().can_enumerate() {
            op.store.item_type(index).unwrap_or("").to_string()
        } else {
            String::new()
        }
    })
    .unwrap_or_default()
}

/// `DataTransferItem.getAsString`'s captured value at `index`. `None` without payload-read
/// access, for a File item, or an out-of-range index.
pub(crate) fn native_item_string(id: u64, epoch: u64, index: usize) -> Option<String> {
    with_op(DragOperationId(id), |op| {
        if live_epoch(op, epoch) && op.store.access().can_read_payload() {
            op.store.item_string(index).map(str::to_string)
        } else {
            None
        }
    })
    .flatten()
}

/// `DataTransferItem.getAsFile`'s genuine File value at `index`. `None` without payload-read
/// access, for a string item, or an out-of-range index.
pub(crate) fn native_item_file(id: u64, epoch: u64, index: usize) -> Option<v8::Global<v8::Value>> {
    with_op(DragOperationId(id), |op| {
        if !(live_epoch(op, epoch) && op.store.access().can_read_payload()) {
            return None;
        }
        let token = op.store.item_file_token(index)?;
        op.files
            .iter()
            .find(|(t, _)| *t == token)
            .map(|(_, g)| g.clone())
    })
    .flatten()
}

/// The `types` list, or empty without enumeration access.
pub(crate) fn native_types(id: u64, epoch: u64) -> Vec<String> {
    with_op(DragOperationId(id), |op| {
        if live_epoch(op, epoch) && op.store.access().can_enumerate() {
            op.store.types()
        } else {
            Vec::new()
        }
    })
    .unwrap_or_default()
}

/// The item count, or 0 without enumeration access.
pub(crate) fn native_length(id: u64, epoch: u64) -> usize {
    with_op(DragOperationId(id), |op| {
        if live_epoch(op, epoch) && op.store.access().can_enumerate() {
            op.store.item_count()
        } else {
            0
        }
    })
    .unwrap_or(0)
}

/// `dropEffect` / `effectAllowed` getter. `which` is `"drop"` or `"allowed"`.
pub(crate) fn native_effect_get(id: u64, epoch: u64, which: &str) -> String {
    with_op(DragOperationId(id), |op| {
        // Effects are readable whenever associated (even in protected stages, per the IDL).
        if !live_epoch(op, epoch) {
            return (if which == "drop" {
                "none"
            } else {
                "uninitialized"
            })
            .to_string();
        }
        if which == "drop" {
            op.store.drop_effect().as_str().to_string()
        } else {
            op.store.effect_allowed().as_str().to_string()
        }
    })
    .unwrap_or_else(|| {
        (if which == "drop" {
            "none"
        } else {
            "uninitialized"
        })
        .to_string()
    })
}

/// `dropEffect` / `effectAllowed` setter. `effectAllowed` is admitted only in read/write
/// (dragstart); `dropEffect` whenever associated. Invalid tokens are ignored.
pub(crate) fn native_effect_set(id: u64, epoch: u64, which: &str, value: &str) {
    with_op(DragOperationId(id), |op| {
        if !live_epoch(op, epoch) {
            return;
        }
        if which == "drop" {
            op.store.set_drop_effect(value);
        } else if op.store.access().can_write() {
            op.store.set_effect_allowed(value);
        }
    });
}

/// Register a genuine File value for an `items.add(file)` and charge it. Returns an outcome
/// code; the genuine File is retained for identity-preserving reads.
pub(crate) fn native_add_file(
    id: u64,
    epoch: u64,
    ty: &str,
    name: &str,
    size: usize,
    file: v8::Global<v8::Value>,
) -> i32 {
    with_op(DragOperationId(id), |op| {
        if !live_epoch(op, epoch) || !op.store.access().can_write() {
            return code::NOOP;
        }
        let token = op.next_file_token;
        match op.store.add_file(ty, name, size, token) {
            Ok(()) => {
                op.next_file_token += 1;
                op.files.push((token, file));
                code::OK
            }
            Err(DragError::OverQuota) => code::QUOTA,
            Err(DragError::DuplicateType) => code::NOOP,
        }
    })
    .unwrap_or(code::NOOP)
}

/// The genuine File values currently in the store, in order, for `files` / `getAsFile`.
/// Empty without payload-read access. Returned as `Global`s the caller localizes.
pub(crate) fn native_files(id: u64, epoch: u64) -> Vec<v8::Global<v8::Value>> {
    with_op(DragOperationId(id), |op| {
        if !(live_epoch(op, epoch) && op.store.access().can_read_payload()) {
            return Vec::new();
        }
        op.store
            .file_tokens()
            .iter()
            .filter_map(|token| {
                op.files
                    .iter()
                    .find(|(t, _)| t == token)
                    .map(|(_, g)| g.clone())
            })
            .collect()
    })
    .unwrap_or_default()
}

// ---- wrapper construction ----------------------------------------------------------------

/// Build a genuine branded `DataTransfer` whose private record points at the operation store
/// (`op`, `epoch`), via the realm's captured host factory (file_inputs.js). `None` if no
/// factory is captured in this context (no document / wrong realm).
fn create_host_data_transfer<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    op: u64,
    epoch: u64,
) -> Option<v8::Local<'s, v8::Object>> {
    super::file_inputs::create_host_data_transfer(scope, op, epoch)
}

/// Translate a node/document wrapper to its physical-document id, for host ownership checks.
#[allow(dead_code)]
pub(crate) fn owner_document_of(scope: &mut v8::PinScope, object: v8::Local<v8::Object>) -> u64 {
    dom_id_of(scope, object)
}
