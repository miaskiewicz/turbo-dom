//! Host-owned HTML5 drag data store (turbo-dom#597, section A).
//!
//! This is the pure, V8-free core: the data store's items, byte/item accounting, the
//! host-visible failure latch, the stage access mode and the effect-negotiation state
//! machine. The [`drag_operation`] layer binds one store to a V8 isolate/realm/document and
//! to the genuine `File` values an item carries; the binding routes every genuine
//! `DataTransfer` / item-list / item / file-list access path through here so a guest handler
//! sees only standard branded interfaces while the host owns mode, quota and effects.
//!
//! Quota is charged **before retention** and every failed insertion is atomic: a write that
//! would exceed [`DragLimits`] leaves the store's items and byte/item totals exactly as they
//! were and latches [`DragData::failed`]. The latch persists even when the guest catches the
//! surfaced error, so the host observes it before continuing the drag. The caller charges a
//! File's size and its name/type bytes from captured brand accessors — never a guest's
//! `size`/`name`/`type` override — so a spoofed `File` property cannot evade accounting.

/// Operation limits. Surf's native drag requires 32 total string/File items and 1 MiB. These
/// apply to native drag stores, not to every `new DataTransfer()` an application constructs.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DragLimits {
    pub max_items: usize,
    pub max_bytes: usize,
}

impl Default for DragLimits {
    fn default() -> Self {
        Self {
            max_items: 32,
            max_bytes: 1 << 20,
        }
    }
}

/// The access the host enforces on the operation's associated wrappers for the current drag
/// event stage. One operation shares one store; the host moves it through these modes as it
/// dispatches each event (see the required stage policy in the issue).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DragAccess {
    /// `dragstart`: add / replace / remove admitted items and set allowed effects.
    ReadWrite,
    /// `drag` / `dragenter` / `dragleave` / `dragover` / `dragend`: type and kind
    /// enumeration where the standard permits it; no payload reads or writes.
    Protected,
    /// `drop`: read-only payload access and admitted effect behaviour.
    ReadOnly,
    /// Between dispatches and after completion: no access at all.
    Disassociated,
}

impl DragAccess {
    /// Whether an associated wrapper in this mode may mutate the store (add/replace/remove/
    /// clear). Only `dragstart`'s read/write mode writes; everything else is a silent no-op,
    /// exactly as the HTML drag data store defines for a non-read/write store.
    #[must_use]
    pub fn can_write(self) -> bool {
        matches!(self, DragAccess::ReadWrite)
    }

    /// Whether a wrapper in this mode may read item payloads (`getData`, `getAsFile`, the
    /// `getAsString` value). Protected and disassociated stages expose no payload.
    #[must_use]
    pub fn can_read_payload(self) -> bool {
        matches!(self, DragAccess::ReadWrite | DragAccess::ReadOnly)
    }

    /// Whether a wrapper in this mode may enumerate types/kinds and the item/file counts.
    /// Everything but the disassociated stage permits enumeration.
    #[must_use]
    pub fn can_enumerate(self) -> bool {
        !matches!(self, DragAccess::Disassociated)
    }
}

/// Why a drag-store write was refused.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DragError {
    /// The write would exceed the item count or byte limit. The store is unchanged and the
    /// failure latch is set.
    OverQuota,
    /// `items.add(data, type)` for a string type that already has an item (Chrome's
    /// `NotSupportedError`).
    DuplicateType,
}

/// One retained item's accounting identity: a string's normalized type + value, or a File's
/// type/name/size (charged from captured brand accessors).
#[derive(Clone, Debug, Eq, PartialEq)]
enum Item {
    String {
        ty: String,
        data: String,
    },
    /// `token` identifies the genuine `File` value the binding retains in parallel.
    File {
        ty: String,
        name: String,
        size: usize,
        token: u64,
    },
}

impl Item {
    fn bytes(&self) -> usize {
        match self {
            Item::String { ty, data } => ty.len() + data.len(),
            Item::File { ty, name, size, .. } => ty.len() + name.len() + *size,
        }
    }
}

/// A host-owned drag data store shared by one operation's event wrappers.
#[derive(Debug)]
pub struct DragData {
    items: Vec<Item>,
    bytes: usize,
    limits: DragLimits,
    failed: bool,
    access: DragAccess,
    effect_allowed: EffectAllowed,
    drop_effect: DropEffect,
}

impl DragData {
    /// Create a store with initial strings, validated **atomically**: if the whole initial
    /// set would exceed the limits, no store is created and the caller latches failure on its
    /// owner. The store starts disassociated; the host sets the stage mode on association.
    pub fn create(initial: &[(String, String)], limits: DragLimits) -> Result<DragData, DragError> {
        let mut store = DragData {
            items: Vec::new(),
            bytes: 0,
            limits,
            failed: false,
            access: DragAccess::Disassociated,
            effect_allowed: EffectAllowed::Uninitialized,
            drop_effect: DropEffect::None,
        };
        // Validate the whole initial set before retaining any of it.
        let mut projected_bytes = 0usize;
        if initial.len() > limits.max_items {
            return Err(DragError::OverQuota);
        }
        for (ty, data) in initial {
            projected_bytes = projected_bytes
                .checked_add(ty.len())
                .and_then(|b| b.checked_add(data.len()))
                .ok_or(DragError::OverQuota)?;
            if projected_bytes > limits.max_bytes {
                return Err(DragError::OverQuota);
            }
        }
        for (ty, data) in initial {
            store.items.push(Item::String {
                ty: ty.clone(),
                data: data.clone(),
            });
        }
        store.bytes = projected_bytes;
        Ok(store)
    }

    #[must_use]
    pub fn limits(&self) -> DragLimits {
        self.limits
    }

    #[must_use]
    pub fn access(&self) -> DragAccess {
        self.access
    }

    /// Set the stage access mode for the operation's wrappers.
    pub fn set_access(&mut self, access: DragAccess) {
        self.access = access;
    }

    /// The host-visible failure latch: `true` once any write was refused for quota. It is
    /// never cleared by a later successful write, so the host sees a failed operation even if
    /// the guest caught the error.
    #[must_use]
    pub fn failed(&self) -> bool {
        self.failed
    }

    #[must_use]
    pub fn item_count(&self) -> usize {
        self.items.len()
    }

    #[must_use]
    pub fn byte_count(&self) -> usize {
        self.bytes
    }

    /// Check an addition of `extra_items` items and `extra_bytes` bytes against the limits.
    /// On failure the caller must NOT retain anything and must latch failure.
    fn admits(&mut self, extra_items: usize, extra_bytes: usize) -> Result<(), DragError> {
        let items_ok = self
            .items
            .len()
            .checked_add(extra_items)
            .is_some_and(|total| total <= self.limits.max_items);
        let bytes_ok = self
            .bytes
            .checked_add(extra_bytes)
            .is_some_and(|total| total <= self.limits.max_bytes);
        if items_ok && bytes_ok {
            Ok(())
        } else {
            self.failed = true;
            Err(DragError::OverQuota)
        }
    }

    /// `setData(type, data)`: remove any existing string item of `type`, then add the new one.
    /// The removal frees its bytes first, so replacing a value never spuriously over-counts;
    /// the whole operation is quota-checked before retention and is atomic on failure (the
    /// prior item stays if the replacement does not fit).
    pub fn set_data(&mut self, ty: &str, data: &str) -> Result<(), DragError> {
        let freed = self
            .string_index(ty)
            .map(|idx| self.items[idx].bytes())
            .unwrap_or(0);
        let replacing = self.string_index(ty).is_some();
        let added_bytes = ty.len() + data.len();
        // Net change: +added -freed bytes; +0 or +1 items (0 when replacing).
        let extra_items = usize::from(!replacing);
        // Charge the net byte delta against the limit, guarding underflow.
        let projected = self.bytes - freed;
        if projected.checked_add(added_bytes).is_none_or(|t| {
            t > self.limits.max_bytes || self.items.len() + extra_items > self.limits.max_items
        }) {
            self.failed = true;
            return Err(DragError::OverQuota);
        }
        if let Some(idx) = self.string_index(ty) {
            self.bytes -= self.items[idx].bytes();
            self.items.remove(idx);
        }
        self.bytes = projected + added_bytes;
        self.items.push(Item::String {
            ty: ty.to_string(),
            data: data.to_string(),
        });
        Ok(())
    }

    /// `items.add(data, type)`: add a string item, rejecting a duplicate type (Chrome's
    /// `NotSupportedError`) and enforcing quota before retention.
    pub fn add_string(&mut self, ty: &str, data: &str) -> Result<(), DragError> {
        if self.string_index(ty).is_some() {
            return Err(DragError::DuplicateType);
        }
        self.admits(1, ty.len() + data.len())?;
        self.bytes += ty.len() + data.len();
        self.items.push(Item::String {
            ty: ty.to_string(),
            data: data.to_string(),
        });
        Ok(())
    }

    /// `items.add(file)`: add a File item, charged from the captured brand size + name/type
    /// bytes. `token` identifies the genuine File the binding retains in parallel.
    pub fn add_file(
        &mut self,
        ty: &str,
        name: &str,
        size: usize,
        token: u64,
    ) -> Result<(), DragError> {
        self.admits(1, ty.len() + name.len() + size)?;
        self.bytes += ty.len() + name.len() + size;
        self.items.push(Item::File {
            ty: ty.to_string(),
            name: name.to_string(),
            size,
            token,
        });
        Ok(())
    }

    fn string_index(&self, ty: &str) -> Option<usize> {
        self.items
            .iter()
            .position(|item| matches!(item, Item::String { ty: t, .. } if t == ty))
    }

    /// `getData(type)`: the first string item's value for `type`, or `None`.
    #[must_use]
    pub fn get_data(&self, ty: &str) -> Option<&str> {
        self.items.iter().find_map(|item| match item {
            Item::String { ty: t, data } if t == ty => Some(data.as_str()),
            _ => None,
        })
    }

    /// `clearData(type)`: remove the string item of `type`, freeing its bytes.
    pub fn clear_data(&mut self, ty: &str) {
        if let Some(idx) = self.string_index(ty) {
            self.bytes -= self.items[idx].bytes();
            self.items.remove(idx);
        }
    }

    /// `clearData()`: remove every string item (Files are retained, per the HTML store).
    pub fn clear_strings(&mut self) {
        let mut freed = 0;
        self.items.retain(|item| match item {
            Item::String { .. } => {
                freed += item.bytes();
                false
            }
            Item::File { .. } => true,
        });
        self.bytes -= freed;
    }

    /// `items.clear()`: remove every item.
    pub fn clear_all(&mut self) {
        self.items.clear();
        self.bytes = 0;
    }

    /// `items.remove(index)`: remove the item at `index` if present.
    pub fn remove(&mut self, index: usize) {
        if index < self.items.len() {
            self.bytes -= self.items[index].bytes();
            self.items.remove(index);
        }
    }

    /// The `types` list: each string item's type, then `"Files"` if any File item exists.
    #[must_use]
    pub fn types(&self) -> Vec<String> {
        let mut out: Vec<String> = self
            .items
            .iter()
            .filter_map(|item| match item {
                Item::String { ty, .. } => Some(ty.clone()),
                Item::File { .. } => None,
            })
            .collect();
        if self.items.iter().any(|i| matches!(i, Item::File { .. })) {
            out.push("Files".to_string());
        }
        out
    }

    /// The item kind at `index` (`"string"` or `"file"`), for `DataTransferItem.kind`.
    #[must_use]
    pub fn item_kind(&self, index: usize) -> Option<&'static str> {
        self.items.get(index).map(|item| match item {
            Item::String { .. } => "string",
            Item::File { .. } => "file",
        })
    }

    /// The item type at `index` (the normalized MIME type), for `DataTransferItem.type`.
    #[must_use]
    pub fn item_type(&self, index: usize) -> Option<&str> {
        self.items.get(index).map(|item| match item {
            Item::String { ty, .. } | Item::File { ty, .. } => ty.as_str(),
        })
    }

    /// The string value at `index`, for `DataTransferItem.getAsString`. `None` for a File item
    /// or an out-of-range index.
    #[must_use]
    pub fn item_string(&self, index: usize) -> Option<&str> {
        match self.items.get(index) {
            Some(Item::String { data, .. }) => Some(data.as_str()),
            _ => None,
        }
    }

    /// The File token at `index`, for `DataTransferItem.getAsFile`. `None` for a string item
    /// or an out-of-range index.
    #[must_use]
    pub fn item_file_token(&self, index: usize) -> Option<u64> {
        match self.items.get(index) {
            Some(Item::File { token, .. }) => Some(*token),
            _ => None,
        }
    }

    /// The File tokens in order, for the FileList.
    #[must_use]
    pub fn file_tokens(&self) -> Vec<u64> {
        self.items
            .iter()
            .filter_map(|item| match item {
                Item::File { token, .. } => Some(*token),
                Item::String { .. } => None,
            })
            .collect()
    }

    // ---- effects ----

    #[must_use]
    pub fn effect_allowed(&self) -> EffectAllowed {
        self.effect_allowed
    }

    #[must_use]
    pub fn drop_effect(&self) -> DropEffect {
        self.drop_effect
    }

    /// Set `effectAllowed`. An invalid token is ignored (the HTML setter keeps the old
    /// value), matching the DataTransfer IDL. Returns whether it was applied.
    pub fn set_effect_allowed(&mut self, value: &str) -> bool {
        match EffectAllowed::parse(value) {
            Some(effect) => {
                self.effect_allowed = effect;
                true
            }
            None => false,
        }
    }

    /// Set `dropEffect`. An invalid token is ignored; a valid one is stored (the host may
    /// still override via negotiation). Returns whether it was applied.
    pub fn set_drop_effect(&mut self, value: &str) -> bool {
        match DropEffect::parse(value) {
            Some(effect) => {
                self.drop_effect = effect;
                true
            }
            None => false,
        }
    }

    /// The negotiated drag operation: `dropEffect` when `effectAllowed` permits it, else
    /// `none` — the default policy the embedder may read and override.
    #[must_use]
    pub fn selected_effect(&self) -> DropEffect {
        if self.effect_allowed.permits(self.drop_effect) {
            self.drop_effect
        } else {
            DropEffect::None
        }
    }
}

/// `DataTransfer.effectAllowed` values.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EffectAllowed {
    Uninitialized,
    None,
    Copy,
    CopyLink,
    CopyMove,
    Link,
    LinkMove,
    Move,
    All,
}

impl EffectAllowed {
    #[must_use]
    pub fn parse(value: &str) -> Option<EffectAllowed> {
        Some(match value {
            "none" => EffectAllowed::None,
            "copy" => EffectAllowed::Copy,
            "copyLink" => EffectAllowed::CopyLink,
            "copyMove" => EffectAllowed::CopyMove,
            "link" => EffectAllowed::Link,
            "linkMove" => EffectAllowed::LinkMove,
            "move" => EffectAllowed::Move,
            "all" => EffectAllowed::All,
            "uninitialized" => EffectAllowed::Uninitialized,
            _ => return None,
        })
    }

    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            EffectAllowed::Uninitialized => "uninitialized",
            EffectAllowed::None => "none",
            EffectAllowed::Copy => "copy",
            EffectAllowed::CopyLink => "copyLink",
            EffectAllowed::CopyMove => "copyMove",
            EffectAllowed::Link => "link",
            EffectAllowed::LinkMove => "linkMove",
            EffectAllowed::Move => "move",
            EffectAllowed::All => "all",
        }
    }

    /// Whether `effect` is among the operations this `effectAllowed` permits. `uninitialized`
    /// permits everything (the initial state), `all` permits everything, `none` permits only
    /// a `none` drop.
    #[must_use]
    pub fn permits(self, effect: DropEffect) -> bool {
        match self {
            EffectAllowed::Uninitialized | EffectAllowed::All => true,
            EffectAllowed::None => effect == DropEffect::None,
            EffectAllowed::Copy => matches!(effect, DropEffect::Copy | DropEffect::None),
            EffectAllowed::Link => matches!(effect, DropEffect::Link | DropEffect::None),
            EffectAllowed::Move => matches!(effect, DropEffect::Move | DropEffect::None),
            EffectAllowed::CopyLink => {
                matches!(
                    effect,
                    DropEffect::Copy | DropEffect::Link | DropEffect::None
                )
            }
            EffectAllowed::CopyMove => {
                matches!(
                    effect,
                    DropEffect::Copy | DropEffect::Move | DropEffect::None
                )
            }
            EffectAllowed::LinkMove => {
                matches!(
                    effect,
                    DropEffect::Link | DropEffect::Move | DropEffect::None
                )
            }
        }
    }
}

/// `DataTransfer.dropEffect` values.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DropEffect {
    None,
    Copy,
    Link,
    Move,
}

impl DropEffect {
    #[must_use]
    pub fn parse(value: &str) -> Option<DropEffect> {
        Some(match value {
            "none" => DropEffect::None,
            "copy" => DropEffect::Copy,
            "link" => DropEffect::Link,
            "move" => DropEffect::Move,
            _ => return None,
        })
    }

    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            DropEffect::None => "none",
            DropEffect::Copy => "copy",
            DropEffect::Link => "link",
            DropEffect::Move => "move",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn access_gates_read_write_enumerate() {
        assert!(DragAccess::ReadWrite.can_write());
        assert!(!DragAccess::Protected.can_write());
        assert!(!DragAccess::ReadOnly.can_write());
        assert!(!DragAccess::Disassociated.can_write());
        assert!(DragAccess::ReadWrite.can_read_payload());
        assert!(DragAccess::ReadOnly.can_read_payload());
        assert!(!DragAccess::Protected.can_read_payload());
        assert!(!DragAccess::Disassociated.can_read_payload());
        assert!(DragAccess::Protected.can_enumerate());
        assert!(!DragAccess::Disassociated.can_enumerate());
    }

    #[test]
    fn set_data_replaces_same_type_and_tracks_bytes() {
        let mut store = DragData::create(&[], DragLimits::default()).unwrap();
        store.set_data("text/plain", "hello").unwrap();
        assert_eq!(store.item_count(), 1);
        assert_eq!(store.byte_count(), "text/plain".len() + "hello".len());
        assert_eq!(store.get_data("text/plain"), Some("hello"));
        // Replacement keeps one item and re-accounts bytes (no double-count).
        store.set_data("text/plain", "hi").unwrap();
        assert_eq!(store.item_count(), 1);
        assert_eq!(store.byte_count(), "text/plain".len() + "hi".len());
        assert_eq!(store.get_data("text/plain"), Some("hi"));
        store.clear_data("text/plain");
        assert_eq!(store.item_count(), 0);
        assert_eq!(store.byte_count(), 0);
    }

    #[test]
    fn add_string_rejects_duplicate_type() {
        let mut store = DragData::create(&[], DragLimits::default()).unwrap();
        store.add_string("text/plain", "a").unwrap();
        assert_eq!(
            store.add_string("text/plain", "b"),
            Err(DragError::DuplicateType)
        );
        assert_eq!(store.item_count(), 1);
    }

    #[test]
    fn item_quota_32_items_and_atomic_failure_latches() {
        let mut store = DragData::create(&[], DragLimits::default()).unwrap();
        for i in 0..32 {
            store.add_string(&format!("text/x-{i}"), "").unwrap();
        }
        assert_eq!(store.item_count(), 32);
        assert!(!store.failed());
        // The 33rd item is refused, the store is unchanged, and failure latches.
        assert_eq!(
            store.add_string("text/x-33", "over"),
            Err(DragError::OverQuota)
        );
        assert_eq!(store.item_count(), 32);
        assert!(store.failed(), "failure latch set on over-quota");
        // A later successful (within-limit) write never clears the latch.
        store.remove(0);
        store.add_string("text/x-0", "").unwrap();
        assert!(store.failed(), "latch persists across a caught error");
    }

    #[test]
    fn byte_quota_exact_1mib_and_one_over() {
        let limits = DragLimits {
            max_items: 1024,
            max_bytes: 1 << 20,
        };
        let mut store = DragData::create(&[], limits).unwrap();
        // Fill to exactly 1 MiB: type "d" (1 byte) + data of (1MiB - 1) bytes.
        let data = "x".repeat((1 << 20) - 1);
        store.add_string("d", &data).unwrap();
        assert_eq!(store.byte_count(), 1 << 20);
        assert!(!store.failed());
        // One byte over the limit fails atomically.
        assert_eq!(store.add_string("e", "x"), Err(DragError::OverQuota));
        assert!(store.failed());
        assert_eq!(store.byte_count(), 1 << 20);
    }

    #[test]
    fn create_validates_initial_data_atomically() {
        let limits = DragLimits {
            max_items: 2,
            max_bytes: 1 << 20,
        };
        assert_eq!(
            DragData::create(
                &[
                    ("a".into(), "".into()),
                    ("b".into(), "".into()),
                    ("c".into(), "".into()),
                ],
                limits
            )
            .unwrap_err(),
            DragError::OverQuota
        );
        let bytes = DragLimits {
            max_items: 32,
            max_bytes: 4,
        };
        assert_eq!(
            DragData::create(&[("ab".into(), "cde".into())], bytes).unwrap_err(),
            DragError::OverQuota
        );
        let ok = DragData::create(&[("ab".into(), "cd".into())], bytes).unwrap();
        assert_eq!(ok.byte_count(), 4);
    }

    #[test]
    fn file_bytes_charge_size_plus_name_and_type() {
        let mut store = DragData::create(&[], DragLimits::default()).unwrap();
        store.add_file("image/png", "a.png", 1000, 7).unwrap();
        assert_eq!(store.byte_count(), "image/png".len() + "a.png".len() + 1000);
        assert_eq!(store.file_tokens(), vec![7]);
        assert_eq!(store.types(), vec!["Files".to_string()]);
        store.add_string("text/plain", "t").unwrap();
        assert_eq!(
            store.types(),
            vec!["text/plain".to_string(), "Files".to_string()]
        );
    }

    #[test]
    fn multibyte_type_and_value_charge_utf8_bytes() {
        let mut store = DragData::create(&[], DragLimits::default()).unwrap();
        // "é" is 2 UTF-8 bytes; "😀" is 4.
        store.set_data("text/é", "😀").unwrap();
        assert_eq!(store.byte_count(), "text/é".len() + "😀".len());
        assert_eq!("text/é".len(), 7);
        assert_eq!("😀".len(), 4);
    }

    #[test]
    fn set_data_replacement_over_quota_keeps_prior_value() {
        let limits = DragLimits {
            max_items: 32,
            max_bytes: 10,
        };
        let mut store = DragData::create(&[], limits).unwrap();
        store.set_data("t", "123456789").unwrap(); // 1 + 9 = 10 bytes
        assert_eq!(store.byte_count(), 10);
        // Replacing with a larger value would exceed the limit; prior value stays.
        assert_eq!(store.set_data("t", "1234567890"), Err(DragError::OverQuota));
        assert_eq!(store.get_data("t"), Some("123456789"));
        assert_eq!(store.byte_count(), 10);
        assert!(store.failed());
    }

    #[test]
    fn per_index_item_accessors() {
        let mut store = DragData::create(&[], DragLimits::default()).unwrap();
        store.add_string("text/plain", "hello").unwrap();
        store.add_file("image/png", "a.png", 10, 42).unwrap();
        assert_eq!(store.item_kind(0), Some("string"));
        assert_eq!(store.item_kind(1), Some("file"));
        assert_eq!(store.item_kind(2), None);
        assert_eq!(store.item_type(0), Some("text/plain"));
        assert_eq!(store.item_type(1), Some("image/png"));
        assert_eq!(store.item_string(0), Some("hello"));
        assert_eq!(store.item_string(1), None);
        assert_eq!(store.item_file_token(1), Some(42));
        assert_eq!(store.item_file_token(0), None);
        assert_eq!(store.item_file_token(9), None);
    }

    #[test]
    fn effect_allowed_invalid_token_ignored() {
        let mut store = DragData::create(&[], DragLimits::default()).unwrap();
        assert_eq!(store.effect_allowed(), EffectAllowed::Uninitialized);
        assert!(store.set_effect_allowed("copyMove"));
        assert_eq!(store.effect_allowed(), EffectAllowed::CopyMove);
        assert!(!store.set_effect_allowed("bogus"));
        assert_eq!(
            store.effect_allowed(),
            EffectAllowed::CopyMove,
            "invalid kept old"
        );
        assert_eq!(store.effect_allowed().as_str(), "copyMove");
    }

    #[test]
    fn selected_effect_negotiates_drop_against_allowed() {
        let mut store = DragData::create(&[], DragLimits::default()).unwrap();
        store.set_effect_allowed("copy");
        store.set_drop_effect("move");
        // move is not permitted by copy → negotiated none.
        assert_eq!(store.selected_effect(), DropEffect::None);
        store.set_drop_effect("copy");
        assert_eq!(store.selected_effect(), DropEffect::Copy);
        store.set_effect_allowed("all");
        store.set_drop_effect("link");
        assert_eq!(store.selected_effect(), DropEffect::Link);
        store.set_effect_allowed("none");
        assert_eq!(store.selected_effect(), DropEffect::None);
        assert!(!store.set_drop_effect("all"));
        assert_eq!(
            store.drop_effect(),
            DropEffect::Link,
            "invalid dropEffect ignored"
        );
    }

    #[test]
    fn limits_getter_returns_configured_limits() {
        let limits = DragLimits {
            max_items: 7,
            max_bytes: 123,
        };
        let store = DragData::create(&[], limits).unwrap();
        assert_eq!(store.limits(), limits);
        assert_eq!(store.limits().max_items, 7);
        assert_eq!(store.limits().max_bytes, 123);
    }

    #[test]
    fn clear_strings_keeps_files_then_clear_all_empties() {
        let mut store = DragData::create(&[], DragLimits::default()).unwrap();
        store.add_string("text/plain", "hello").unwrap();
        store.add_string("text/html", "<b>x</b>").unwrap();
        store.add_file("image/png", "a.png", 100, 1).unwrap();
        let before = store.byte_count();
        assert_eq!(store.item_count(), 3);
        // clearData() drops every string item but keeps the File and its bytes.
        store.clear_strings();
        assert_eq!(store.item_count(), 1);
        assert_eq!(store.item_kind(0), Some("file"));
        assert_eq!(store.byte_count(), "image/png".len() + "a.png".len() + 100);
        assert!(before > store.byte_count());
        // items.clear() removes everything, including the File.
        store.clear_all();
        assert_eq!(store.item_count(), 0);
        assert_eq!(store.byte_count(), 0);
    }

    #[test]
    fn remove_file_item_frees_file_bytes_and_ignores_out_of_range() {
        let mut store = DragData::create(&[], DragLimits::default()).unwrap();
        store.add_file("image/png", "a.png", 50, 9).unwrap();
        store.add_string("text/plain", "x").unwrap();
        let full = store.byte_count();
        // Removing the File exercises Item::bytes() on the File arm.
        store.remove(0);
        assert_eq!(store.item_count(), 1);
        assert_eq!(
            store.byte_count(),
            full - ("image/png".len() + "a.png".len() + 50)
        );
        assert_eq!(store.item_kind(0), Some("string"));
        // An out-of-range index is a silent no-op.
        store.remove(5);
        assert_eq!(store.item_count(), 1);
    }

    #[test]
    fn effect_allowed_parse_as_str_round_trip_every_variant() {
        for token in [
            "uninitialized",
            "none",
            "copy",
            "copyLink",
            "copyMove",
            "link",
            "linkMove",
            "move",
            "all",
        ] {
            let parsed = EffectAllowed::parse(token).expect("valid token parses");
            assert_eq!(parsed.as_str(), token, "round-trips {token}");
        }
        assert_eq!(EffectAllowed::parse("bogus"), None);
    }

    #[test]
    fn drop_effect_parse_as_str_round_trip_every_variant() {
        for token in ["none", "copy", "link", "move"] {
            assert_eq!(
                DropEffect::parse(token).expect("valid token").as_str(),
                token
            );
        }
        assert_eq!(DropEffect::parse("bogus"), None);
    }

    #[test]
    fn effect_allowed_permits_matches_the_full_matrix() {
        use DropEffect::{Copy, Link, Move, None as DNone};
        // Each row: effectAllowed and whether it permits [none, copy, link, move].
        let cases = [
            ("uninitialized", [true, true, true, true]),
            ("all", [true, true, true, true]),
            ("none", [true, false, false, false]),
            ("copy", [true, true, false, false]),
            ("link", [true, false, true, false]),
            ("move", [true, false, false, true]),
            ("copyLink", [true, true, true, false]),
            ("copyMove", [true, true, false, true]),
            ("linkMove", [true, false, true, true]),
        ];
        for (allowed, perms) in cases {
            let ea = EffectAllowed::parse(allowed).unwrap();
            for (effect, expected) in [DNone, Copy, Link, Move].into_iter().zip(perms) {
                assert_eq!(ea.permits(effect), expected, "{allowed} permits {effect:?}");
            }
        }
    }
}
