//! Browser environment shim (P3) — the V8 BINDING + browser globals over turbo-dom's pure-Rust `rtdom` (the `turbo-dom` crate,
//! imported as `turbo_dom_parser`) to V8 via native rusty-v8 callbacks, so tests get `window`/`document`/Element with
//! NO JS DOM (no `installGlobals`, no `.node` parser, no node_modules turbo-dom).
//!
//! Model: the DOM lives in Rust as one `Tree` per context (handle-based — each node is a `u32`
//! `Handle`). A JS DOM node is a V8 object with the handle in internal field 0; methods/accessors
//! are native callbacks that read the handle, call `Tree`, and wrap result handles back into node
//! objects. A `handle → V8 object` cache preserves identity (`el === el`).
//!
//! This is the P3.2 vertical slice: document/createElement/createTextNode, appendChild/insertBefore/
//! removeChild, get/setAttribute, id/className/tagName/textContent, querySelector(All)/getElementById.
//! Events, cssom/style, classList, forms etc. grew in P3.3 and later. Always on (`enabled()`).

#[path = "text_codecs.rs"]
mod text_codecs;

#[macro_use]
#[path = "context_rehydrate.rs"]
mod context_rehydrate;
pub(crate) use context_rehydrate::rehydrate_context;
#[cfg(feature = "host-internals")]
#[path = "animation_ownership.rs"]
pub(crate) mod animation_ownership;
#[path = "animation_rendering.rs"]
mod animation_rendering;
#[path = "animation_tokens.rs"]
mod animation_tokens;
#[path = "animations.rs"]
mod animations;
#[path = "css_selector_syntax.rs"]
mod css_selector_syntax;
#[path = "cssom_parser.rs"]
mod cssom_parser;
#[path = "dom_isolation.rs"]
mod dom_isolation;
#[path = "dom_ownership.rs"]
mod dom_ownership;
#[path = "drag_operation.rs"]
pub(crate) mod drag_operation;
#[path = "drag_store.rs"]
pub(crate) mod drag_store;
#[path = "element_internals.rs"]
mod element_internals;
#[path = "element_members.rs"]
mod element_members;
#[path = "external_refs.rs"]
pub(crate) mod external_refs;
// Numeric implementations retain their existing target qualification. Ordinary
// child-module paths let compiler input evidence identify the selected body.
#[path = "svg_geometry.rs"]
mod svg_geometry;
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
mod svg_geometry_mac_arm64;
#[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
mod svg_geometry_unsupported;
#[path = "template_data.rs"]
mod template_data;
pub use dom_isolation::{activate_isolate, reset_isolate, NativeDomScope};
#[path = "storage_ownership.rs"]
mod storage_ownership;
pub use storage_ownership::{collect_native_storage, NativeNodePin, NativeStorageReport};

#[cfg(feature = "host-internals")]
#[path = "auxiliary_contexts.rs"]
pub(super) mod auxiliary_contexts;
#[cfg(feature = "host-internals")]
#[path = "auxiliary_window_proxy.rs"]
pub(super) mod auxiliary_window_proxy;
#[path = "collection_records.rs"]
mod collection_records;
#[path = "control_labels.rs"]
mod control_labels;
#[path = "css_policy.rs"]
mod css_policy;
#[path = "custom_elements.rs"]
mod custom_elements;
#[path = "event_brands.rs"]
mod event_brands;
#[path = "event_handlers.rs"]
mod event_handlers;
#[path = "event_listeners.rs"]
mod event_listeners;
#[path = "form_checked_state.rs"]
mod form_checked_state;
#[path = "script_state.rs"]
mod script_state;
#[path = "trusted_types.rs"]
mod trusted_types;
pub use script_state::{
    parser_scripts, prepare_script, script_document, script_state, set_document_resource_active,
    PreparedScript, ScriptState,
};

#[path = "image_bitmap_transfer.rs"]
mod image_bitmap_transfer;
#[path = "message_channel.rs"]
mod message_channel;
#[path = "mutation_observers.rs"]
mod mutation_observers;
pub use event_brands::{
    is_native_abort_object, is_native_event, is_native_event_target, native_event_record,
    native_event_target_has_listener, register_native_event_target,
    set_native_event_target_observer, NativeEventTargetObserver,
};
pub use event_listeners::capture_window_event_interfaces;
pub use mutation_observers::{install_mutation_consumer, remove_mutation_consumer};

/// Capture the trusted host timer after the runtime has installed its scheduler.
/// This also starts initial parsed inline PNG requests.
/// Guest code cannot install or replace this private lifecycle capability.
pub fn capture_popover_scheduler(scope: &mut v8::PinScope) {
    html_popover::capture_scheduler(scope);
    image_png::activate(scope);
    message_channel::resume(scope);
}
/// Capture the host's rendering seam for view transitions: `host("frame", step)` runs
/// `step(timestamp)` after the next frame's animation frame callbacks, `host("suppress",
/// flag)` pauses or resumes rendering updates, and `host("hidden")` reports page visibility.
pub fn capture_view_transition_host(scope: &mut v8::PinScope, host: v8::Local<v8::Function>) {
    view_transitions::capture_host(scope, host);
}

/// Capture the embedder's `File` interface once the runtime has installed it, before
/// page script: FileList selections, file form entries and DataTransfer use it.
pub fn capture_file_host(scope: &mut v8::PinScope) {
    file_inputs::capture_host(scope);
}

pub fn clear_context_capabilities(scope: &mut v8::PinScope) {
    let _isolate = activate_isolate(scope);
    let contexts = DOM_CONTEXTS
        .try_with(|contexts| contexts.borrow().values().cloned().collect::<Vec<_>>())
        .unwrap_or_default();
    for context in contexts {
        if let Some(context) = context.to_local(scope) {
            {
                let context_scope = &mut v8::ContextScope::new(scope, context);
                message_channel::retire(context_scope);
            }
            context.remove_slot::<EventRecordAccessor>();
            context.remove_slot::<InputCapabilityBrand>();
            context.remove_slot::<HostEventDispatcher>();
            context.remove_slot::<FocusEventFactory>();
            context.remove_slot::<InlineHandlerSetter>();
            context.remove_slot::<EngineTaskScope>();
            #[cfg(feature = "host-internals")]
            hyperlink_activation::set_hyperlink_activation_handler(context, None);
            #[cfg(feature = "host-internals")]
            document_stream::set_frame_document_loader(context, None);
            #[cfg(feature = "host-internals")]
            frame_removal::set_frame_removal_handler(context, None);
            #[cfg(feature = "host-internals")]
            frame_removal::set_frame_removal_interest(context, None);
            event_listeners::set_window_unload_allowed(context, None);
            event_listeners::clear_context(context);
            range_contents::clear_context(context);
        }
    }
}
pub fn clear_interface_records(isolate: &mut v8::Isolate) {
    let _native = activate_isolate(isolate);
    storage_ownership::clear(isolate);
    collection_records::clear(isolate);
    range_live::clear(isolate);
    dom_traversal::clear(isolate);
    mutation_observers::clear(isolate);
    html_media::clear();
}

/// Access a host-created interface record in the isolate's private ephemeron registry.
pub fn get_interface_record<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    object: v8::Local<'s, v8::Object>,
) -> Option<v8::Local<'s, v8::Value>> {
    collection_records::get(scope, object)
}
pub fn set_interface_record<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    object: v8::Local<'s, v8::Object>,
    record: v8::Local<'s, v8::Value>,
) -> bool {
    collection_records::set(scope, object, record)
}

#[path = "form_data_host.rs"]
mod form_data_host;
pub use form_data_host::install_form_data_host;
#[path = "blob_file_host.rs"]
mod blob_file_host;
pub use blob_file_host::install_blob_file_form_data_host;
#[path = "blob_registry_host.rs"]
mod blob_registry_host;
pub use blob_registry_host::{
    blob_registry_len, blob_registry_total_bytes, clear_blob_registry, lookup_blob, register_blob,
    revoke_blob, BlobView,
};
#[path = "image_network_host.rs"]
mod image_network_host;
pub use image_network_host::{
    clear_network_image_loader, has_network_image_loader, install_network_image_loader,
    run_image_load,
};

#[path = "document_basics.rs"]
mod document_basics;
#[path = "document_legacy.rs"]
mod document_legacy;
#[path = "interceptor_mode.rs"]
mod interceptor_mode;
pub use document_legacy::{
    set_document_domain_sandboxed, set_document_last_modified, set_document_origin_keyed,
    share_document_domain,
};
#[path = "document_stream.rs"]
mod document_stream;
#[path = "fragment_target.rs"]
mod fragment_target;
pub use document_stream::{
    advance_host_parser, begin_host_parser, host_parser_is_current, HostParserToken,
};
#[path = "dom_implementation.rs"]
mod dom_implementation;
#[path = "pi_attributes.rs"]
mod pi_attributes;
pub use dom_implementation::set_initializer as set_inert_document_initializer;
#[path = "document_xpath.rs"]
mod document_xpath;
#[path = "dom_parser.rs"]
mod dom_parser;
#[cfg(test)]
#[path = "native_dom_adapters_tests.rs"]
mod native_dom_adapters_tests;
#[path = "window_history.rs"]
mod window_history;
#[path = "xml_documents.rs"]
mod xml_documents;
pub use document_xpath::is_native_xpath_object;
pub use xml_documents::{parse_xml_document_units, ParsedXmlDocument};
#[path = "dom_mutations.rs"]
mod dom_mutations;
#[path = "editing.rs"]
mod editing;
#[path = "element_relations.rs"]
mod element_relations;
#[path = "file_inputs.rs"]
mod file_inputs;
#[path = "focus_group.rs"]
mod focus_group;
#[path = "focus_selector.rs"]
mod focus_selector;
pub use editing::{
    editing_user_input, editing_user_input_outcome, keyboard_delete_content, EditingInputOutcome,
    KeyboardDeleteOutcome,
};
#[path = "css_shorthand.rs"]
mod css_shorthand;
#[path = "frame_identity.rs"]
mod frame_identity;
#[cfg(feature = "host-internals")]
#[path = "frame_removal.rs"]
pub(super) mod frame_removal;
#[path = "html_dialog.rs"]
mod html_dialog;
#[path = "html_invokers.rs"]
mod html_invokers;
#[path = "html_media.rs"]
mod html_media;
#[path = "html_popover.rs"]
mod html_popover;
#[cfg(feature = "host-internals")]
#[path = "hyperlink_activation.rs"]
pub(super) mod hyperlink_activation;
#[path = "image_gif_anim.rs"]
pub(crate) mod image_gif_anim;
#[path = "image_png.rs"]
pub(crate) mod image_png;
#[path = "image_webp_anim.rs"]
pub mod image_webp_anim;
#[path = "mutation_result.rs"]
pub(super) mod mutation_result;
use mutation_result::NamedMutationResult;
#[path = "pointer_events.rs"]
mod pointer_events;
#[path = "typed_om.rs"]
mod typed_om;
pub use pointer_events::{host_pointer, PointerLockPolicy};
#[path = "touch_device.rs"]
mod touch_device;
pub use touch_device::{
    host_touch, host_touch_with_policy, TouchError, TouchPhase, TouchPoint, TouchPolicy,
    TouchResult,
};
#[cfg(test)]
#[path = "canvas_draw_element_tests.rs"]
mod canvas_draw_element_tests;
#[cfg(test)]
#[path = "canvas_measure_text_tests.rs"]
mod canvas_measure_text_tests;
#[cfg(test)]
#[path = "canvas_objects_tests.rs"]
mod canvas_objects_tests;
#[cfg(test)]
#[path = "canvas_style_tests.rs"]
mod canvas_style_tests;
#[path = "canvas_text.rs"]
mod canvas_text;
#[path = "image_data.rs"]
mod image_data;
#[cfg(test)]
#[path = "image_data_tests.rs"]
mod image_data_tests;
pub use canvas_text::set_canvas_fonts;
#[path = "chrome158_surface.rs"]
mod chrome158_surface;
#[path = "form_pseudo.rs"]
mod form_pseudo;
#[path = "html_text.rs"]
mod html_text;
#[path = "hyperlink_utils.rs"]
mod hyperlink_utils;
#[path = "input_members.rs"]
mod input_members;
#[path = "interest_invokers.rs"]
mod interest_invokers;
#[path = "key_order.rs"]
mod key_order;
#[cfg(test)]
#[path = "queue_microtask_tests.rs"]
mod queue_microtask_tests;
pub use chrome158_surface::install_chrome158_surface;
#[path = "reference_target.rs"]
mod reference_target;
#[path = "select_element.rs"]
mod select_element;
#[path = "shadow_html.rs"]
mod shadow_html;
pub use key_order::{defer as defer_key_order, finish as finish_key_order};
#[path = "shadow_slots.rs"]
mod shadow_slots;
#[path = "user_activation_gates.rs"]
mod user_activation_gates;
pub use user_activation_gates::{
    light_dismiss, modal_backdrop, notify_user_activation, process_close_watchers,
    set_activation_host, ActivationHost, ActivationQuery,
};
#[path = "view_transitions.rs"]
mod view_transitions;

/// Host-only composed identities for native layout. This seam does not expose
/// closed roots or private assignment records to guest JavaScript.
pub fn host_composed_children<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    node: v8::Local<'s, v8::Object>,
) -> Option<Vec<v8::Local<'s, v8::Object>>> {
    shadow_slots::composed_children(scope, node)
}
pub fn host_composed_parent<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    node: v8::Local<'s, v8::Object>,
) -> Option<v8::Local<'s, v8::Object>> {
    shadow_slots::composed_parent(scope, node)
}

pub fn node_nonce(scope: &mut v8::PinScope, node: v8::Local<v8::Object>) -> Option<String> {
    document_basics::nonce(scope, node)
}
pub fn hide_node_nonce(scope: &mut v8::PinScope, node: v8::Local<v8::Object>) {
    let Some(value) = document_basics::nonce_units(scope, node) else {
        return;
    };
    let _dom = DomScope::for_object(scope, node);
    // nonce_units answered, so the node has a handle in this document.
    let handle = handle_of(scope, node).expect("nonce_units found the node");
    DOM.with(|dom| {
        dom.borrow_mut()
            .as_mut()
            // invariant: natives run under the DomScope of an installed DOM
            .unwrap()
            .nonces
            .insert(handle, value);
    });
    with_tree_mut(|tree| {
        if tree.get_attribute(handle, "nonce").is_some() {
            tree.set_attribute(handle, "nonce", "");
        }
    });
}
fn initial_nonces(tree: &Tree) -> HashMap<Handle, Vec<u16>> {
    tree.query_selector_all("[nonce]")
        .iter()
        .copied()
        .filter_map(|handle| {
            tree.get_attribute_utf16(handle, "nonce")
                .map(|value| (handle, value))
        })
        .collect()
}
pub fn update_node_nonce(scope: &mut v8::PinScope, node: v8::Local<v8::Object>, value: &str) {
    let _dom = DomScope::for_object(scope, node);
    if let Some(handle) = handle_of(scope, node) {
        DOM.with(|dom| {
            if let Some(state) = dom.borrow_mut().as_mut() {
                state.nonces.insert(handle, value.encode_utf16().collect());
            }
        });
    }
}
pub fn update_node_nonce_units(
    scope: &mut v8::PinScope,
    node: v8::Local<v8::Object>,
    value: &[u16],
) {
    let _dom = DomScope::for_object(scope, node);
    if let Some(handle) = handle_of(scope, node) {
        DOM.with(|dom| {
            if let Some(state) = dom.borrow_mut().as_mut() {
                state.nonces.insert(handle, value.to_vec());
            }
        })
    }
}

#[path = "html_documents.rs"]
mod html_documents;
#[path = "sanitizer.rs"]
mod sanitizer;

use std::cell::RefCell;
use std::collections::HashMap;

use turbo_dom_parser::rtdom::tree::{AttributeDataUtf16, Handle, Tree};
use turbo_dom_parser::rtdom::NodeRef;

/// The all-Rust DOM (rtdom) is now the ONLY DOM environment — the JS turbo-dom bootstrap
/// (installGlobals + the `.node` parser) was removed in v0.3.0. Kept as a function (always true) so
/// the per-file install/reset call sites read intent; `TURBO_RUST_DOM` is no longer consulted.
pub fn enabled() -> bool {
    true
}

/// Whether to record missing-member accesses (debug surface map). Ordinary lookup already
/// returns undefined on a miss, so only diagnostic mode installs the named interceptor.
/// Cached once; startup rehydration builds fresh element templates for this process.
pub fn log_enabled() -> bool {
    use std::sync::OnceLock;
    static LOG: OnceLock<bool> = OnceLock::new();
    *LOG.get_or_init(|| {
        std::env::var("TURBO_RUST_DOM_LOG")
            .map(|v| !v.is_empty() && v != "0")
            .unwrap_or(false)
    })
}

/// Names the native DOM binds (template methods/accessors + document own methods) + JS internals —
/// the interceptor falls through for these and only records the REST as "missing".
const KNOWN: &[&str] = &[
    // element methods + accessors
    "appendChild",
    "removeChild",
    "insertBefore",
    "replaceChild",
    "setAttribute",
    "getAttribute",
    "hasAttribute",
    "removeAttribute",
    "querySelector",
    "querySelectorAll",
    "tagName",
    "parentNode",
    "firstChild",
    "nextSibling",
    "textContent",
    "id",
    "className",
    "style",
    "oninput",
    "onchange",
    "onclick",
    "nodeType",
    "nodeName",
    "childNodes",
    "ownerDocument",
    "addEventListener",
    "removeEventListener",
    "dispatchEvent",
    "matches",
    "contains",
    "innerHTML",
    "outerHTML",
    "children",
    "parentElement",
    "firstElementChild",
    "nextElementSibling",
    "namespaceURI",
    "value",
    "append",
    "prepend",
    "remove",
    "focus",
    "blur",
    "click",
    "scrollIntoView",
    "getBoundingClientRect",
    "createElementNS",
    "createDocumentFragment",
    "createComment",
    "cloneNode",
    "isConnected",
    "attributes",
    "dataset",
    "createRange",
    "getRootNode",
    "getSelection",
    "closest",
    "data",
    "nodeValue",
    "constructor",
    "documentMode",
    "activeElement",
    "focus",
    "blur",
    "selectionStart",
    "selectionEnd",
    "setSelectionRange",
    "getAttributeNode",
    "TEXT_NODE",
    "ELEMENT_NODE",
    "COMMENT_NODE",
    "DOCUMENT_NODE",
    "DOCUMENT_FRAGMENT_NODE",
    // document own methods/props
    "createElement",
    "createTextNode",
    "getElementById",
    "body",
    "documentElement",
    // JS internals V8 / libs probe constantly — never DOM
    "then",
    "catch",
    "finally",
    "constructor",
    "prototype",
    "toString",
    "valueOf",
    "toJSON",
    "length",
    "name",
    "call",
    "apply",
    "bind",
    "hasOwnProperty",
    "nodeName",
];

thread_local! {
    /// debug logger: unknown property name → access count.
    static MISSING: RefCell<HashMap<String, u64>> = RefCell::new(HashMap::new());
}

/// Record unresolved property reads while preserving ordinary missing-property semantics.
fn missing_getter(
    scope: &mut v8::PinScope,
    name: v8::Local<v8::Name>,
    args: v8::PropertyCallbackArguments,
    mut rv: v8::ReturnValue<v8::Value>,
) -> v8::Intercepted {
    let _dom = DomScope::for_object(scope, args.holder());
    // V8 inline-cache hazard with NON_MASKING interceptors: once a load site reads a property while
    // it is ABSENT (we intercept → undefined), V8 may cache "this site goes to the interceptor" and
    // keep routing there EVEN AFTER the property is later added as a real own property — masking it
    // (reads return undefined though getOwnPropertyNames/hasOwnProperty see it). React stores
    // `node.__reactFiber$…`/`__reactProps$…` exactly this way: it reads the key (miss → IC poisoned)
    // before precaching the fiber, then later reads it again and gets undefined → it walks up to the
    // wrong ancestor, so delegated onClick/onChange never fire (only after a prior render primed the
    // IC — a brutal Heisenbug). Guard: when the interceptor fires, first look for a REAL property
    // (interceptors bypassed). If one exists, return IT — so a poisoned IC still yields the truth.
    let this = args.holder();
    if let Some(real) = this.get_real_named_property(scope, name) {
        rv.set(real);
        return v8::Intercepted::kYes;
    }
    let key = name.to_rust_string_lossy(scope);
    // symbols (Symbol.toPrimitive, Symbol.iterator, …) + known names → fall through.
    if key.starts_with("Symbol(") || KNOWN.contains(&key.as_str()) {
        return v8::Intercepted::kNo;
    }
    if log_enabled() {
        MISSING.with(|m| *m.borrow_mut().entry(key).or_insert(0) += 1);
    }
    // Reporting an intercepted undefined makes V8's `in` operator claim the
    // absent property exists. Normal lookup already yields undefined on a miss.
    v8::Intercepted::kNo
}

/// Passthrough setter interceptor: NEVER intercept (kNo) → JS property sets create normal own
/// properties. Required so `document.x = …` shims AND React's expando writes on DOM nodes
/// (`node.__reactProps$…`, `_reactListening…`) persist instead of being swallowed by the
/// getter-only interceptor.
fn passthrough_setter<T>(
    _scope: &mut v8::PinScope,
    _name: v8::Local<v8::Name>,
    _value: v8::Local<v8::Value>,
    _args: v8::PropertyCallbackArguments,
    _rv: v8::ReturnValue<T>,
) -> v8::Intercepted {
    v8::Intercepted::kNo
}

/// Print + clear the accumulated missing-access log (call between files when debugging).
pub fn dump_missing() {
    let mut items: Vec<(String, u64)> = MISSING
        .try_with(|m| m.borrow_mut().drain().collect())
        .unwrap_or_default();
    if items.is_empty() {
        return;
    }
    items.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    eprintln!(
        "[rust-dom] {} missing DOM members (name×accesses):",
        items.len()
    );
    for (name, n) in &items {
        eprintln!("[rust-dom]   {name} ×{n}");
    }
}

#[path = "template_contents.rs"]
mod template_contents;

#[path = "document_base.rs"]
mod document_base;

struct DomState {
    tree: Tree,
    window_names: document_basics::WindowNames,
    /// handle → JS node object, for identity (`el === el`).
    cache: rustc_hash::FxHashMap<Handle, v8::Weak<v8::Object>>,
    checked_radios: HashMap<Handle, Option<Handle>>,
    dialog: html_dialog::State,
    top_layer_order: Vec<(Handle, u8)>,
    top_layer_order_reliable: bool,
    top_layer_work_remaining: usize,
    /// shared element object template (internal_field_count = 2).
    el_template: v8::Global<v8::ObjectTemplate>,
    shadow_modes: HashMap<Handle, String>,
    nonces: HashMap<Handle, Vec<u16>>,
    scripts: HashMap<Handle, ScriptState>,
    /// Main-document parser scripts in parse order (see script_state::parse_order).
    parser_scripts: Vec<Handle>,
    resource_active: bool,
    basics_state: Option<v8::Weak<v8::Object>>,
    frame_identity: frame_identity::State,
    frame_parent: Option<frame_identity::Parent>,
    control_clone: Option<v8::Weak<v8::Function>>,
    css_policy: css_policy::PolicyState,
    event_handlers: event_handlers::State,
    document_base: document_base::State,
    popover: html_popover::State,
    /// How focus last moved in this document, for `:focus-visible`.
    focus_modality: focus_selector::Modality,
    pointer: pointer_events::State,
    activation: user_activation_gates::State,
    view_transitions: view_transitions::State,
    input_members: input_members::State,
    document_stream: std::rc::Rc<RefCell<document_stream::State>>,
    browsing_context: bool,
    ownership: Option<dom_ownership::Graph>,
    ownership_dirty: bool,
    template_contents: template_contents::State,
    custom_elements_active: bool,
    form_submission_blocked: bool,
    form_submission_handler: Option<v8::Weak<v8::Function>>,
    /// This tree's generation: unique on the thread and never reused, not even across
    /// [`reset`]. Wrappers carry it next to their DOM id (see [`owner_tag`]), so a wrapper
    /// that outlives its tree never resolves against a later tree under the same id.
    serial: u64,
}

impl DomState {
    // Reconcile after each native top-layer lifecycle mutation. When multiple
    // new entries or overlapping reasons appear together, ordering is unknown.
    fn reconcile_top_layer(&mut self) {
        let count = self
            .dialog
            .host_modal_nodes()
            .len()
            .saturating_add(self.popover.host_open_nodes().len())
            .saturating_add(self.tree.fullscreen_stack().len());
        if count == 0 {
            self.top_layer_order.clear();
            self.top_layer_order_reliable = true;
            self.top_layer_work_remaining = 65_536;
            return;
        }
        if !self.top_layer_order_reliable {
            return;
        }
        if count > 1024 || count > self.top_layer_work_remaining {
            self.top_layer_order.clear();
            self.top_layer_order_reliable = false;
            return;
        }
        self.top_layer_work_remaining -= count;
        let current: Vec<(Handle, u8)> = self
            .dialog
            .host_modal_nodes()
            .iter()
            .copied()
            .map(|h| (h, 0))
            .chain(self.popover.host_open_nodes().map(|h| (h, 1)))
            .chain(self.tree.fullscreen_stack().iter().copied().map(|h| (h, 2)))
            .collect();
        let current_set: std::collections::HashSet<_> = current.iter().copied().collect();
        self.top_layer_order
            .retain(|entry| current_set.contains(entry));
        let old: std::collections::HashSet<_> = self.top_layer_order.iter().copied().collect();
        let added: Vec<_> = current
            .iter()
            .copied()
            .filter(|entry| !old.contains(entry))
            .collect();
        if added.len() > 1 {
            self.top_layer_order_reliable = false;
        }
        self.top_layer_order.extend(added);
        let nodes: std::collections::HashSet<_> = current.iter().map(|(h, _)| *h).collect();
        if nodes.len() != current.len() {
            self.top_layer_order_reliable = false;
        }
    }
}

thread_local! {
    // Receiver dispatch parks this state frequently; move only its owning pointer.
    static DOM: RefCell<Option<Box<DomState>>> = const { RefCell::new(None) };
    static TREE_SERIAL: std::cell::Cell<u64> = const { std::cell::Cell::new(1) };
}

thread_local! {
    /// The mutation epoch (0.7.1): one f64 the engine bumps on every tree write or new tree on
    /// this thread, shared with document_basics.js as a Float64Array so a cached live
    /// collection re-reads its rows only after a mutation, with no native call per read.
    static MUTATION_EPOCH: v8::SharedRef<v8::BackingStore> =
        v8::ArrayBuffer::new_backing_store_from_boxed_slice(vec![0u8; 8].into_boxed_slice())
            .make_shared();
}

/// Advance the mutation epoch: every cached live collection re-reads its rows on next use.
fn bump_mutation_epoch() {
    MUTATION_EPOCH.with(|store| {
        let mut bytes = [0u8; 8];
        for (byte, cell) in bytes.iter_mut().zip(store.iter()) {
            *byte = cell.get();
        }
        let next = (f64::from_ne_bytes(bytes) + 1.0).to_ne_bytes();
        for (cell, byte) in store.iter().zip(next) {
            cell.set(byte);
        }
    });
}

/// A Float64Array view of the mutation epoch for this isolate.
fn mutation_epoch_view<'s>(
    scope: &mut v8::PinScope<'s, '_>,
) -> Option<v8::Local<'s, v8::Float64Array>> {
    let buffer = MUTATION_EPOCH.with(|store| v8::ArrayBuffer::with_backing_store(scope, store));
    v8::Float64Array::new(scope, buffer, 0, 1)
}

fn next_tree_serial() -> u64 {
    bump_mutation_epoch();
    TREE_SERIAL.with(|serial| {
        let next = serial.get();
        serial.set(next + 1);
        next
    })
}

/// Run `f` on the installed state of DOM `id`, wherever it is parked. `None` when that DOM
/// has no tree, or its state is borrowed mutably right now.
fn with_dom_state<R>(id: u64, f: impl FnOnce(&DomState) -> R) -> Option<R> {
    if id == DOM_ID.with(|current| current.get()) {
        return DOM.with(|dom| dom.try_borrow().ok()?.as_deref().map(f));
    }
    OTHER_DOMS.with(|doms| doms.try_borrow().ok()?.get(&id)?.dom.as_deref().map(f))
}

thread_local! {
    /// Owner tags handed out on this thread: tag `k` names `OWNER_TAGS[k]`, a (DOM id, tree
    /// generation) pair. Entries are never reused or removed (one per installed tree, 16 bytes),
    /// so a tag keeps naming the tree it was minted for after that tree is gone.
    static OWNER_TAGS: RefCell<Vec<(u64, u64)>> = const { RefCell::new(Vec::new()) };
    static OWNER_TAG_INDEX: RefCell<HashMap<(u64, u64), i32>> = RefCell::new(HashMap::new());
    /// The last pair interned and its tag: wrappers are minted in runs for one tree.
    static LAST_OWNER_TAG: std::cell::Cell<(u64, u64, i32)> = const { std::cell::Cell::new((0, 0, -1)) };
}

/// The small-integer tag of (DOM `id`, its current tree generation).
fn owner_tag_index(id: u64) -> i32 {
    let serial = with_dom_state(id, |state| state.serial).unwrap_or(0);
    let (last_id, last_serial, last_tag) = LAST_OWNER_TAG.with(std::cell::Cell::get);
    if last_tag >= 0 && last_id == id && last_serial == serial {
        return last_tag;
    }
    let tag = OWNER_TAG_INDEX.with(|index| {
        *index.borrow_mut().entry((id, serial)).or_insert_with(|| {
            OWNER_TAGS.with(|tags| {
                let mut tags = tags.borrow_mut();
                tags.push((id, serial));
                // invariant: one tag per installed tree; 2^31 trees on one thread is unreachable
                i32::try_from(tags.len() - 1).expect("owner tags fit an i32")
            })
        })
    });
    LAST_OWNER_TAG.with(|last| last.set((id, serial, tag)));
    tag
}

/// A wrapper's owner tag (internal field 1): a Smi naming its DOM id and that DOM's tree
/// generation (turbo-dom 0.7.0 perf item 5; a two-word BigInt before, allocated per wrapper
/// and decoded on every native call).
fn owner_tag<'s>(scope: &mut v8::PinScope<'s, '_>, id: u64) -> v8::Local<'s, v8::Integer> {
    v8::Integer::new(scope, owner_tag_index(id))
}

#[cfg(test)]
thread_local! {
    /// Owner-tag decodes on this thread (the perf gate in `perf_gates_tests`).
    pub(super) static TAG_READS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The owner of a tagged wrapper: `Some(Some(id))` while its tree is still DOM `id`'s,
/// `Some(None)` once that tree is gone (reset, or replaced by a new document), `None` for an
/// object without an owner tag.
fn tagged_owner(scope: &mut v8::PinScope, object: v8::Local<v8::Object>) -> Option<Option<u64>> {
    #[cfg(test)]
    TAG_READS.with(|reads| reads.set(reads.get() + 1));
    let tag = object
        .get_internal_field(scope, 1)
        .and_then(|field| v8::Local::<v8::Value>::try_from(field).ok())
        .and_then(|value| v8::Local::<v8::Int32>::try_from(value).ok())?
        .value();
    let (id, serial) = OWNER_TAGS.with(|tags| {
        usize::try_from(tag)
            .ok()
            .and_then(|tag| tags.borrow().get(tag).copied())
    })?;
    let live = with_dom_state(id, |state| state.serial) == Some(serial);
    Some(live.then_some(id))
}

// Native callbacks may enter through a node from another same-origin frame.
// Keep each context's tree, wrappers, listeners and focus together, and restore
// the caller's DOM on return (including reentrant event dispatch).
#[derive(Clone, Copy)]
struct DomContextId(u64);
struct FormSubmissionDispatcher(v8::Weak<v8::Function>);
struct FormValueReader(v8::Weak<v8::Function>);
struct FormEntryListReader(v8::Weak<v8::Function>);
struct FormDataEventDispatcher(v8::Weak<v8::Function>);
struct FocusEventFactory(v8::Weak<v8::Function>);
/// turbo-dom#484 timer regression: engine-task bracket for the per-listener
/// microtask drain. Captured from the `__engineTaskScope(fn)` bootstrap hook
/// and invoked from Rust (surf's timer runner, our test harness) so a
/// dispatch inside `fn` checkpoints microtasks between listeners even when
/// the dispatch looks like a page-script `target.dispatchEvent` — the realm
/// IS at the top of the script settings stack for the task's duration.
struct EngineTaskScope(v8::Weak<v8::Function>);
struct TerminationRecovery(v8::Weak<v8::Function>);
// Native context slots are absent in a deserialized snapshot shell.
struct NativeWindowInstallation;

#[cfg(feature = "host-internals")]
#[derive(Clone, Copy, PartialEq, Eq)]
enum RecoveryAdmission {
    Ready,
    InterruptedBeforeCapture,
}

#[cfg(feature = "host-internals")]
fn begin_recovery_install(context: v8::Local<v8::Context>) {
    if context.get_slot::<TerminationRecovery>().is_some() {
        context.set_slot(std::rc::Rc::new(RecoveryAdmission::Ready));
    } else if interrupted_before_recovery_capture(context) {
        // A retry starts a new install attempt; a prior interruption cannot
        // excuse an ordinary failure in this attempt. Ready never downgrades.
        context.remove_slot::<RecoveryAdmission>();
    }
}

#[cfg(feature = "host-internals")]
fn finish_recovery_install(scope: &mut v8::PinScope, context: v8::Local<v8::Context>) {
    if context.get_slot::<TerminationRecovery>().is_some() {
        context.set_slot(std::rc::Rc::new(RecoveryAdmission::Ready));
        return;
    }
    if context
        .get_slot::<RecoveryAdmission>()
        .is_some_and(|state| *state == RecoveryAdmission::Ready)
    {
        return;
    }
    if SETUP_TERMINATED.with(std::cell::Cell::get) || scope.is_execution_terminating() {
        context.set_slot(std::rc::Rc::new(
            RecoveryAdmission::InterruptedBeforeCapture,
        ));
    }
}

#[cfg(feature = "host-internals")]
fn interrupted_before_recovery_capture(context: v8::Local<v8::Context>) -> bool {
    context
        .get_slot::<RecoveryAdmission>()
        .is_some_and(|state| *state == RecoveryAdmission::InterruptedBeforeCapture)
}
fn_slots!([
    FormSubmissionDispatcher,
    FormValueReader,
    FormEntryListReader,
    FormDataEventDispatcher,
    FocusEventFactory,
    EventRecordAccessor,
    InputCapabilityBrand,
    HostEventDispatcher,
    InlineHandlerSetter,
    EngineTaskScope,
    TerminationRecovery,
]);

#[derive(Default)]
struct SavedDom {
    dom: Option<Box<DomState>>,
    styles: HashMap<Handle, v8::Weak<v8::Object>>,
    listeners: HashMap<(Handle, String), Vec<event_listeners::Listener>>,
    active: Option<Handle>,
}

thread_local! {
    static DOM_ID: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    static NEXT_DOM_ID: std::cell::Cell<u64> = const { std::cell::Cell::new(1) };
    static OTHER_DOMS: RefCell<HashMap<u64, SavedDom>> = RefCell::new(HashMap::new());
    static DOM_CONTEXTS: RefCell<HashMap<u64, v8::Weak<v8::Context>>> = RefCell::new(HashMap::new());
}

fn take_dom() -> SavedDom {
    SavedDom {
        dom: DOM.with(|d| d.borrow_mut().take()),
        styles: STYLE.with(|d| std::mem::take(&mut *d.borrow_mut())),
        listeners: LISTENERS.with(|d| std::mem::take(&mut *d.borrow_mut())),
        active: replace_active(None),
    }
}

fn put_dom(saved: SavedDom) {
    DOM.with(|d| *d.borrow_mut() = saved.dom);
    STYLE.with(|d| *d.borrow_mut() = saved.styles);
    LISTENERS.with(|d| *d.borrow_mut() = saved.listeners);
    replace_active(saved.active);
}

struct DomScope(u64);
impl DomScope {
    fn enter(id: u64) -> Self {
        let previous = DOM_ID.with(|d| d.replace(id));
        if id != previous {
            #[cfg(all(test, feature = "host-internals"))]
            sampler_diagnostics::claim_scope_switched();
            let old = take_dom();
            let next = OTHER_DOMS.with(|d| {
                let mut d = d.borrow_mut();
                d.insert(previous, old);
                d.remove(&id).unwrap_or_default()
            });
            put_dom(next);
        }
        Self(previous)
    }

    fn for_object(scope: &mut v8::PinScope, object: v8::Local<v8::Object>) -> Self {
        Self::enter(dom_id_of(scope, object))
    }
}
impl Drop for DomScope {
    fn drop(&mut self) {
        let current = DOM_ID.with(|d| d.get());
        if current != self.0 {
            #[cfg(all(test, feature = "host-internals"))]
            sampler_diagnostics::claim_scope_switched();
            let saved = take_dom();
            let previous = OTHER_DOMS.with(|d| {
                let mut d = d.borrow_mut();
                d.insert(current, saved);
                d.remove(&self.0).unwrap_or_default()
            });
            put_dom(previous);
            DOM_ID.with(|d| d.set(self.0));
        }
    }
}

// Live HTML pages use the parser scripting flag, independently of script execution.
const LIVE_HTML_PARSE_OPTIONS: turbo_dom_parser::rtdom::ParseOptions =
    turbo_dom_parser::rtdom::ParseOptions { scripting: true };

fn live_html_tree(html: &str) -> Tree {
    Tree::parse_with_processing_instructions_and_options(html, LIVE_HTML_PARSE_OPTIONS)
}

fn live_html_units_tree(units: &[u16]) -> Tree {
    Tree::parse_utf16_with_processing_instructions_and_options(units, LIVE_HTML_PARSE_OPTIONS)
}

fn live_positioned_html_tree(units: &[u16]) -> Tree {
    Tree::parse_utf16_with_source_positions_and_processing_instructions_and_options(
        units,
        LIVE_HTML_PARSE_OPTIONS,
    )
}

/// Install an independent native document in the current V8 context. The caller's
/// document stays live, and callbacks route by their receiver's creation context.
pub fn install_independent_html(scope: &mut v8::PinScope, html: &str) {
    install_independent_tree(scope, live_html_tree(html));
}
pub fn install_independent_html_units(scope: &mut v8::PinScope, units: &[u16]) {
    install_independent_tree(scope, live_html_units_tree(units));
}
pub fn install_independent_utf16_source_positions(scope: &mut v8::PinScope, units: &[u16]) {
    install_independent_tree(scope, live_positioned_html_tree(units));
}
thread_local! { static XML_WINDOW_INSTALL: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
struct XmlWindowInstallGuard(bool);
impl Drop for XmlWindowInstallGuard {
    fn drop(&mut self) {
        XML_WINDOW_INSTALL.with(|flag| flag.set(self.0));
    }
}
/// Failure to install a window backed by XML.
#[derive(Debug)]
pub enum XmlWindowError {
    UnsupportedMime,
    UnsupportedEncoding,
    Setup(SetupTerminated),
}
impl std::fmt::Display for XmlWindowError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnsupportedMime => f.write_str("unsupported XML MIME type"),
            Self::UnsupportedEncoding => f.write_str("unsupported XML encoding"),
            Self::Setup(error) => error.fmt(f),
        }
    }
}
impl std::error::Error for XmlWindowError {}
impl From<SetupTerminated> for XmlWindowError {
    fn from(value: SetupTerminated) -> Self {
        Self::Setup(value)
    }
}
/// Install a parsed XML document as the current window document. The source must
/// already be decoded using its XML encoding and `encoding` must name that codec.
pub fn install_independent_xml(
    scope: &mut v8::PinScope,
    source: &str,
    content_type: &str,
    encoding: &str,
) -> Result<bool, XmlWindowError> {
    if !matches!(
        content_type,
        "application/xml" | "application/xhtml+xml" | "image/svg+xml"
    ) {
        return Err(XmlWindowError::UnsupportedMime);
    }
    let encoding = encoding_rs::Encoding::for_label(encoding.as_bytes())
        .ok_or(XmlWindowError::UnsupportedEncoding)?
        .name();
    let mut parsed = xml_documents::parse(source);
    parsed
        .tree
        .set_null_fragment_scripts(content_type != "application/xhtml+xml");
    let old = XML_WINDOW_INSTALL.with(|flag| flag.replace(true));
    let _guard = XmlWindowInstallGuard(old);
    install_independent_tree_mode(scope, parsed.tree, false);
    setup_result(scope)?;
    let id = scope
        .get_current_context()
        .get_slot::<DomContextId>()
        .ok_or(SetupTerminated)?
        .0;
    let _dom = DomScope::enter(id);
    let root = with_tree(Tree::root).ok_or(SetupTerminated)?;
    let document = wrap(scope, root);
    xml_documents::seed_window(
        scope,
        document,
        content_type,
        encoding,
        parsed.declaration.as_deref(),
    )
    .ok_or(SetupTerminated)?;
    template_contents::realize_xml(scope, document).ok_or(SetupTerminated)?;
    XML_WINDOW_INSTALL.with(|flag| flag.set(old));
    run_init_scripts(scope);
    setup_result(scope)?;
    Ok(parsed.well_formed)
}
fn install_independent_tree(scope: &mut v8::PinScope, tree: Tree) {
    install_independent_tree_mode(scope, tree, true);
}
#[cfg(feature = "host-internals")]
pub(super) fn install_independent_tree_without_init(scope: &mut v8::PinScope, tree: Tree) {
    install_independent_tree_mode(scope, tree, false);
}
fn install_independent_tree_mode(scope: &mut v8::PinScope, tree: Tree, init_scripts: bool) {
    if !init_scripts && is_worker_context(scope.get_current_context()) {
        return;
    }
    dom_isolation::install(scope);
    let context = scope.get_current_context();
    let id = context
        .get_slot::<DomContextId>()
        .map(|id| id.0)
        .unwrap_or_else(|| {
            let id = NEXT_DOM_ID.with(|d| {
                let id = d.get();
                d.set(id + 1);
                id
            });
            context.set_slot(std::rc::Rc::new(DomContextId(id)));
            id
        });
    let _dom = DomScope::enter(id);
    if init_scripts {
        install_with_tree(scope, tree);
    } else {
        install_document_body(scope, tree);
        sync_dom_conformance_globals(scope);
    }
}

fn dom_id_of(scope: &mut v8::PinScope, object: v8::Local<v8::Object>) -> u64 {
    let owner = tagged_owner(scope, object);
    dom_id_with_owner(scope, object, owner)
}

/// [`dom_id_of`] with the object's owner tag already decoded.
fn dom_id_with_owner(
    scope: &mut v8::PinScope,
    object: v8::Local<v8::Object>,
    owner: Option<Option<u64>>,
) -> u64 {
    match owner {
        Some(Some(id)) => return id,
        // A wrapper of a discarded tree routes nowhere new: it stays in the caller's DOM,
        // where `handle_of` refuses it.
        Some(None) => return DOM_ID.with(|id| id.get()),
        None => {}
    }
    object
        .get_creation_context(scope)
        .and_then(|context| context.get_slot::<DomContextId>())
        .map_or(0, |id| id.0)
}

/// Parse an inert document into its own native Tree in the caller's realm.
/// Internal node ownership distinguishes independent documents in one context.
pub fn parse_html_document<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    html: &str,
    sanitize: bool,
) -> v8::Local<'s, v8::Object> {
    parse_html_tree(
        scope,
        Tree::parse_with_processing_instructions(html),
        sanitize,
    )
}
/// Parse an original DOM string into native unit-backed payloads.
pub fn parse_html_document_units<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    units: &[u16],
    sanitize: bool,
) -> v8::Local<'s, v8::Object> {
    parse_html_tree(
        scope,
        Tree::parse_utf16_with_processing_instructions(units),
        sanitize,
    )
}

/// The replacement parser keeps original script order before declarative templates
/// are consumed. Ordinary template contents remain inert and are not parser work.
fn parse_replacement_document<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    units: &[u16],
) -> (v8::Local<'s, v8::Object>, Vec<v8::Local<'s, v8::Object>>) {
    let tree = live_html_units_tree(units);
    let order = script_state::parse_order(&tree);
    let document = parse_html_tree_with(scope, tree, true, None);
    let _owner = DomScope::for_object(scope, document);
    let scripts = order
        .into_iter()
        .filter(|&node| {
            with_tree(|tree| tree.is_live(node) && is_connected(tree, node)).unwrap_or(false)
        })
        .map(|node| wrap(scope, node))
        .collect();
    (document, scripts)
}
fn parse_html_tree<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    tree: Tree,
    sanitize: bool,
) -> v8::Local<'s, v8::Object> {
    let sanitizer = sanitize.then(|| (html_documents::default_config(), true));
    parse_html_tree_with(scope, tree, false, sanitizer)
}
/// Build an inert document from a parsed tree. `declarative` attaches
/// `<template shadowrootmode>` roots (`Document.parseHTML[Unsafe]`); a sanitizer
/// configuration (and whether it is safe) then filters the whole tree.
fn parse_html_tree_with<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    mut tree: Tree,
    declarative: bool,
    sanitizer: Option<(&sanitizer::Config, bool)>,
) -> v8::Local<'s, v8::Object> {
    tree.set_processing_instructions(true);
    let mode = scope
        .get_current_context()
        .get_slot::<DomConformance>()
        .map_or(DomConformance::default(), |mode| *mode);
    tree.set_dom_conformance(mode);
    let id = NEXT_DOM_ID.with(|next| {
        let id = next.get();
        next.set(id + 1);
        id
    });
    let (control_clone, projector) = {
        let current = scope.get_current_context();
        let owner = current
            .get_slot::<DomContextId>()
            .map_or(DOM_ID.with(|id| id.get()), |id| id.0);
        let _owner = DomScope::enter(owner);
        let clone = DOM.with(|dom| {
            dom.borrow()
                .as_ref()
                .and_then(|state| state.control_clone.clone())
        });
        (clone, current_node_projector(scope))
    };
    let _dom = DomScope::enter(id);
    let root = tree.root();
    let only = sanitizer.map(|(config, safe)| sanitizer::sanitize(&mut tree, root, config, safe));
    let declared = if declarative {
        shadow_html::declarative(&mut tree, root, only.as_ref())
    } else {
        Vec::new()
    };
    let template = build_el_template(scope);
    let template = v8::Global::new(scope, template);
    let document_base = document_base::State::initial(&tree);
    DOM.with(|dom| {
        *dom.borrow_mut() = Some(Box::new(DomState {
            serial: next_tree_serial(),
            window_names: Default::default(),
            scripts: script_state::initial(&tree),
            parser_scripts: Vec::new(),
            resource_active: false,
            nonces: initial_nonces(&tree),
            tree,
            cache: rustc_hash::FxHashMap::default(),
            checked_radios: Default::default(),
            dialog: Default::default(),
            top_layer_order: Vec::new(),
            top_layer_order_reliable: true,
            top_layer_work_remaining: 65_536,
            el_template: template,
            shadow_modes: HashMap::new(),
            basics_state: None,
            frame_identity: Default::default(),
            frame_parent: None,
            control_clone,
            css_policy: Default::default(),
            event_handlers: Default::default(),
            document_base,
            popover: Default::default(),
            focus_modality: Default::default(),
            pointer: Default::default(),
            activation: Default::default(),
            view_transitions: Default::default(),
            input_members: Default::default(),
            document_stream: Default::default(),
            browsing_context: false,
            ownership: None,
            ownership_dirty: true,
            template_contents: Default::default(),
            custom_elements_active: false,
            form_submission_blocked: false,
            form_submission_handler: None,
        }))
    });
    script_state::initialize_inert();
    let context = scope.get_current_context();
    let context = v8::Weak::new(scope, context);
    DOM_CONTEXTS.with(|contexts| {
        contexts.borrow_mut().insert(id, context);
    });
    // invariant: an installed DOM tree is in scope
    let root = with_tree(|tree| tree.root()).unwrap();
    form_checked_state::parsed(root);
    let document = wrap(scope, root);
    if let Some(function) = projector {
        set_node_projector(scope, document, function);
        let undefined = v8::undefined(scope);
        function.call(scope, undefined.into(), &[document.into()]);
    }
    let roots = shadow_html::register(scope, declared);
    DOM.with(|dom| {
        if let Some(dom) = dom.borrow_mut().as_mut() {
            dom.template_contents.enabled = true
        }
    });
    // Innermost roots first: no raw parser content fragment may enter adoption.
    for root in roots.iter().rev() {
        template_contents::realize(scope, *root);
    }
    template_contents::realize(scope, document);
    document
}

pub fn create_document_element<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    document: v8::Local<'s, v8::Object>,
    tag: &str,
) -> Option<v8::Local<'s, v8::Object>> {
    let _dom = DomScope::for_object(scope, document);
    let root = handle_of(scope, document)?;
    if with_tree(|tree| tree.node_type_id(root)) != Some(9) {
        return None;
    }
    let xml = dom_implementation::is_xml_document(scope, document);
    let namespace = dom_implementation::default_element_namespace(scope, document);
    let node = with_tree_mut(|tree| {
        if xml {
            let namespace = if namespace.is_some() {
                turbo_dom_parser::rtdom::tree::Namespace::Html
            } else {
                turbo_dom_parser::rtdom::tree::Namespace::Other
            };
            tree.create_element_ns(tag, namespace)
        } else {
            tree.create_element(tag)
        }
    })?;
    Some(wrap(scope, node))
}

/// Copy a native node between independent trees without serializing or evaluating
/// markup. Unsupported tree kinds fail before destination mutation.
pub fn import_document_node<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    document: v8::Local<v8::Object>,
    node: v8::Local<'s, v8::Object>,
    deep: bool,
) -> Result<v8::Local<'s, v8::Object>, &'static str> {
    import_document_node_with_construction(scope, document, node, deep, true)
}

/// Import a node with optional deferred custom-element construction.
fn import_document_node_with_construction<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    document: v8::Local<v8::Object>,
    node: v8::Local<'s, v8::Object>,
    deep: bool,
    construct: bool,
) -> Result<v8::Local<'s, v8::Object>, &'static str> {
    let source_node = node;
    struct Snapshot {
        kind: u8,
        name: Vec<u16>,
        value: Vec<u16>,
        public_id: Vec<u16>,
        system_id: Vec<u16>,
        namespace: Option<Vec<u16>>,
        attributes: Vec<AttributeDataUtf16>,
        parent: Option<usize>,
    }
    fn capture(tree: &Tree, node: Handle, deep: bool) -> Result<Vec<Snapshot>, &'static str> {
        let mut records = Vec::new();
        let mut pending = vec![(node, None)];
        while let Some((node, parent)) = pending.pop() {
            let kind = tree.node_type_id(node);
            if !matches!(kind, 1 | 2 | 3 | 4 | 7 | 8 | 10 | 11) {
                return Err("Importing this node kind is unsupported");
            }
            let index = records.len();
            records.push(Snapshot {
                kind,
                name: tree
                    .qualified_name_utf16(node)
                    .or_else(|| tree.doctype_name_utf16(node))
                    .or_else(|| tree.processing_instruction_target_utf16(node))
                    .unwrap_or_default(),
                value: tree.node_value_utf16(node).unwrap_or_default(),
                public_id: tree.doctype_public_id_utf16(node).unwrap_or_default(),
                system_id: tree.doctype_system_id_utf16(node).unwrap_or_default(),
                namespace: tree.namespace_uri_utf16(node),
                attributes: tree.attributes_units(node),
                parent,
            });
            if deep {
                for child in tree.children(node).into_iter().rev() {
                    pending.push((child, Some(index)))
                }
            }
        }
        Ok(records)
    }
    fn materialize(tree: &mut Tree, records: Vec<Snapshot>) -> Handle {
        let mut nodes = Vec::with_capacity(records.len());
        for snapshot in records {
            let node = match snapshot.kind {
                2 => tree.create_attribute_units(
                    snapshot.namespace.as_deref(),
                    &snapshot.name,
                    &snapshot.value,
                ),
                3 => tree.create_text_node_utf16(&snapshot.value),
                4 => tree.create_cdata_section_utf16(&snapshot.value),
                7 => tree.create_processing_instruction_units(&snapshot.name, &snapshot.value),
                8 => tree.create_comment_utf16(&snapshot.value),
                10 => tree.create_document_type_units(
                    &snapshot.name,
                    &snapshot.public_id,
                    &snapshot.system_id,
                ),
                11 => tree.create_document_fragment(),
                _ => tree
                    .create_element_namespace_units(snapshot.namespace.as_deref(), &snapshot.name),
            };
            for attribute in snapshot.attributes {
                tree.set_attribute_ns_units(
                    node,
                    attribute.namespace.as_deref(),
                    &attribute.qualified_name,
                    &attribute.value,
                );
            }
            if let Some(parent) = snapshot.parent {
                tree.append_child(nodes[parent], node);
            }
            nodes.push(node);
        }
        nodes[0]
    }
    let snapshot = {
        let _source = DomScope::for_object(scope, node);
        let handle = handle_of(scope, node).ok_or("Illegal invocation")?;
        if with_tree(|tree| tree.is_shadow_root(handle)).unwrap_or(false) {
            return Err("Importing a shadow root is unsupported");
        }
        with_tree(|tree| capture(tree, handle, deep)).ok_or("Node tree unavailable")??
    };
    let _target = DomScope::for_object(scope, document);
    let root = handle_of(scope, document).ok_or("Illegal invocation")?;
    if with_tree(|tree| tree.node_type_id(root)) != Some(9) {
        return Err("Illegal invocation");
    }
    let node =
        with_tree_mut(|tree| materialize(tree, snapshot)).ok_or("Document tree unavailable")?;
    let clone = wrap(scope, node);
    copy_control_state(scope, source_node, clone, deep);
    document_basics::copy_nonces(scope, source_node, clone, deep);
    script_state::copy(scope, source_node, clone, deep);
    template_contents::copy_contents(scope, source_node, clone, deep);
    custom_elements::cloned_with_construction(scope, source_node, clone, deep, construct);
    shadow_html::clone_roots(scope, source_node, clone, deep);
    Ok(clone)
}

fn copy_control_state<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    source: v8::Local<'s, v8::Object>,
    clone: v8::Local<'s, v8::Object>,
    deep: bool,
) {
    input_members::copy(scope, source, clone, deep);
    let function = {
        let _source = DomScope::for_object(scope, source);
        DOM.with(|dom| {
            dom.borrow()
                .as_ref()
                .and_then(|state| state.control_clone.clone())
        })
    };
    let Some(function) = function else {
        return;
    };
    let function = dom_ownership::local(scope, function);
    let Some(context) = function.get_creation_context(scope) else {
        return;
    };
    let scope = &mut v8::ContextScope::new(scope, context);
    let deep = v8::Boolean::new(scope, deep);
    let receiver = v8::undefined(scope).into();
    function.call(scope, receiver, &[source.into(), clone.into(), deep.into()]);
}

/// Read a node object's handle from internal field 0.
fn handle_of(scope: &mut v8::PinScope, obj: v8::Local<v8::Object>) -> Option<Handle> {
    let owner = tagged_owner(scope, obj);
    handle_with_owner(scope, obj, owner)
}

/// [`handle_of`] with the object's owner tag already decoded (`tagged_owner`).
fn handle_with_owner(
    scope: &mut v8::PinScope,
    obj: v8::Local<v8::Object>,
    owner: Option<Option<u64>>,
) -> Option<Handle> {
    let f = obj.get_internal_field(scope, 0)?;
    let v = v8::Local::<v8::Value>::try_from(f).ok()?;
    // Embedder globals can also have internal fields; undefined and pointers
    // must not be coerced into node handle zero.
    if !v.is_uint32() {
        return None;
    }
    let handle = v.uint32_value(scope).map(Handle::from_raw)?;
    // A wrapper names a node of its owner's tree only while that tree lives: one from a
    // discarded tree (turbo-test#204), or a handle its tree never minted, is not a node
    // (Chrome: a detached realm's wrapper), so no read can index past the tree.
    match owner {
        Some(None) => None,
        Some(Some(id)) if with_dom_state(id, |state| state.tree.is_live(handle)) == Some(false) => {
            None
        }
        _ => Some(handle),
    }
}

/// Enter `object`'s DOM and read its node handle, decoding its owner tag once (it both routes
/// the call and proves the handle live: a stale wrapper is still refused, turbo-dom#224).
fn enter_node(
    scope: &mut v8::PinScope,
    object: v8::Local<v8::Object>,
) -> (DomScope, Option<Handle>) {
    let owner = tagged_owner(scope, object);
    let dom = DomScope::enter(dom_id_with_owner(scope, object, owner));
    (dom, handle_with_owner(scope, object, owner))
}

/// [`enter_node`] for an element-template accessor's holder (see [`holder_handle`]).
fn enter_holder(
    scope: &mut v8::PinScope,
    args: &v8::PropertyCallbackArguments,
) -> (DomScope, Handle) {
    let (dom, handle) = enter_node(scope, args.holder());
    (
        dom,
        handle.expect("element-template holders carry a node handle"),
    )
}

/// The node behind an element-template accessor's holder. Template accessors run only on
/// element-template instances, and each one carries a node handle in field 0: `wrap_inner`
/// stores it in every wrapper, and the raw views `dom_accessor_dispatch` builds store the
/// receiver's handle after validating it (projection deletes the template's own accessors
/// from wrappers before page script can reach them).
fn holder_handle(scope: &mut v8::PinScope, args: &v8::PropertyCallbackArguments) -> Handle {
    handle_of(scope, args.holder()).expect("element-template holders carry a node handle")
}

/// Read an actual native attribute without consulting guest overrides.
pub fn node_attribute(
    scope: &mut v8::PinScope,
    node: v8::Local<v8::Object>,
    name: &str,
) -> Option<String> {
    let _dom = DomScope::for_object(scope, node);
    let handle = handle_of(scope, node)?;
    with_tree(|tree| tree.get_attribute(handle, name).map(str::to_owned)).flatten()
}

/// Original native parser provenance, unavailable for synthetic lexical nodes.
pub fn node_parser_position(
    scope: &mut v8::PinScope,
    node: v8::Local<v8::Object>,
    attribute: Option<&str>,
) -> Option<turbo_dom_parser::rtdom::SourcePosition> {
    let _dom = DomScope::for_object(scope, node);
    let handle = handle_of(scope, node)?;
    with_tree(|tree| {
        attribute.map_or_else(
            || tree.source_position(handle),
            |name| tree.source_attribute_position(handle, name),
        )
    })
    .flatten()
}
/// Retire automatic custom-element construction and reactions without clearing
/// retained registries, definitions, instances or author-callable JS functions.
pub fn retire_custom_element_context(context: v8::Local<v8::Context>) {
    custom_elements::retire_context(context);
}

/// Determine actual Window ownership without reading guest document properties.
pub fn node_has_window_owner<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    node: v8::Local<'s, v8::Object>,
) -> bool {
    let _dom = DomScope::for_object(scope, node);
    let Some(handle) = handle_of(scope, node) else {
        return false;
    };
    let Some(root) = with_tree(Tree::root) else {
        return false;
    };
    let template = with_tree(|tree| {
        let mut parent = Some(handle);
        while let Some(current) = parent {
            if tree.node_type_id(current) == 11
                && tree
                    .parent(current)
                    .is_some_and(|owner| tree.local_name(owner) == Some("template"))
            {
                return true;
            }
            parent = tree.parent(current);
        }
        false
    })
    .unwrap_or(true);
    if template {
        return false;
    }
    let document = wrap(scope, root);
    let Some(context) = document.get_creation_context(scope) else {
        return false;
    };
    let Some(name) = v8::String::new(scope, "turbo-dom.ownership.window-document") else {
        return false;
    };
    let key = v8::Private::for_api(scope, Some(name));
    context
        .global(scope)
        .get_private(scope, key)
        .is_some_and(|owner| owner.strict_equals(document.into()))
}

/// Native light-document membership, used by hosts that enumerate child navigables.
/// Shadow-tree nodes can be connected without belonging to the document's child list.
pub fn is_light_document_node(scope: &mut v8::PinScope, object: v8::Local<v8::Object>) -> bool {
    let _dom = DomScope::for_object(scope, object);
    let Some(handle) = handle_of(scope, object) else {
        return false;
    };
    with_tree(|tree| {
        let mut current = Some(handle);
        while let Some(node) = current {
            if node == tree.root() {
                return true;
            }
            current = tree.parent(node);
        }
        false
    })
    .unwrap_or(false)
}

/// Native containment across shadow hosts, for lifecycle work on moved subtrees.
pub fn composed_contains_node(
    scope: &mut v8::PinScope,
    ancestor: v8::Local<v8::Object>,
    node: v8::Local<v8::Object>,
) -> bool {
    let Some(a_context) = ancestor.get_creation_context(scope) else {
        return false;
    };
    let Some(n_context) = node.get_creation_context(scope) else {
        return false;
    };
    if a_context != n_context {
        return false;
    }
    let _dom = DomScope::for_object(scope, node);
    let Some(ancestor) = handle_of(scope, ancestor) else {
        return false;
    };
    let Some(node) = handle_of(scope, node) else {
        return false;
    };
    with_tree(|tree| {
        let mut current = Some(node);
        while let Some(node) = current {
            if node == ancestor {
                return true;
            }
            current = tree.parent(node).or_else(|| tree.shadow_host(node));
        }
        false
    })
    .unwrap_or(false)
}

fn receiver_handle(
    scope: &mut v8::PinScope,
    args: &v8::FunctionCallbackArguments,
    kinds: &[u8],
) -> Option<Handle> {
    receiver_handle_object(scope, args.this(), kinds)
}

fn receiver_handle_object(
    scope: &mut v8::PinScope,
    receiver: v8::Local<v8::Object>,
    kinds: &[u8],
) -> Option<Handle> {
    let handle = handle_of(scope, receiver);
    let valid = handle
        .and_then(|h| with_tree(|tree| kinds.is_empty() || kinds.contains(&tree.node_type_id(h))))
        .unwrap_or(false);
    if valid {
        return handle;
    }
    let message = v8::String::new(scope, "Illegal invocation").unwrap();
    let error = v8::Exception::type_error(scope, message);
    scope.throw_exception(error);
    None
}

fn node_projector_key<'s>(scope: &mut v8::PinScope<'s, '_>) -> Option<v8::Local<'s, v8::Private>> {
    let name = v8::String::new(scope, "turbo.native.node-projector")?;
    Some(v8::Private::for_api(scope, Some(name)))
}

fn current_node_projector<'s>(
    scope: &mut v8::PinScope<'s, '_>,
) -> Option<v8::Local<'s, v8::Function>> {
    let root = with_tree(Tree::root)?;
    let document = DOM.with(|dom| dom.borrow().as_ref()?.cache.get(&root).cloned())?;
    let document = document.to_local(scope)?;
    let key = node_projector_key(scope)?;
    document
        .get_private(scope, key)
        .and_then(|value| v8::Local::<v8::Function>::try_from(value).ok())
}

fn set_node_projector(
    scope: &mut v8::PinScope,
    document: v8::Local<v8::Object>,
    function: v8::Local<v8::Function>,
) {
    if let Some(key) = node_projector_key(scope) {
        document.set_private(scope, key, function.into());
    }
}

// Capture only at trusted bootstrap boundaries; a page can replace the public
// namespace and global constructors without intercepting later native wrapping.
fn capture_node_projector(scope: &mut v8::PinScope) {
    let Some(namespace) = engine_namespace(scope) else {
        return;
    };
    let Some(name) = v8::String::new(scope, "projectNativeNode") else {
        return;
    };
    let Some(function) = namespace
        .get(scope, name.into())
        .and_then(|value| v8::Local::<v8::Function>::try_from(value).ok())
    else {
        return;
    };
    let Some(root) = with_tree(Tree::root) else {
        return;
    };
    let Some(document) = DOM.with(|dom| dom.borrow().as_ref()?.cache.get(&root).cloned()) else {
        return;
    };
    let Some(document) = document.to_local(scope) else {
        return;
    };
    set_node_projector(scope, document, function);
}

/// Wrap a handle as a JS node object (cached for identity).
fn wrap<'s>(scope: &mut v8::PinScope<'s, '_>, handle: Handle) -> v8::Local<'s, v8::Object> {
    let caught = std::pin::pin!(v8::TryCatch::new(scope));
    let scope = &mut caught.init();
    let object = wrap_inner(scope, handle);
    if scope.has_caught() {
        // Weak localization may materialize an interrupt before projection.
        // Never publish the partially initialized wrapper into the identity cache.
        DOM.with(|state| {
            if let Some(state) = state.borrow_mut().as_mut() {
                state.cache.remove(&handle);
                state.ownership_dirty = true;
                if let Some(graph) = &state.ownership {
                    graph.borrow_mut().invalidate_wrapper(handle.raw());
                }
            }
        });
        scope.rethrow();
    }
    object
}
#[cfg(test)]
thread_local! {
    /// Test-only: the named checkpoint at which `termination_checkpoint` terminates execution,
    /// and where the interrupt lands: `Some(true)` in a nested call (the enclosing TryCatch
    /// sees an active termination it did not catch), `Some(false)` directly under the
    /// enclosing TryCatch, `None` not yet (the next guest call meets it).
    pub(super) static TERMINATE_AT: std::cell::Cell<Option<(&'static str, Option<bool>)>> =
        const { std::cell::Cell::new(None) };
    static TERMINATION_NESTED_CANCEL: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static TERMINATION_STATE_AFTER_CANCEL: std::cell::Cell<Option<(bool, bool)>> =
        const { std::cell::Cell::new(None) };
    static TERMINATION_RECONCILED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

thread_local! {
    /// Set by `el_dispatch_event` when a listener terminated the dispatch. The outer
    /// activation-completion path (synthetic `input` / `change`) reads it as a backstop
    /// for the case where V8 158 has not yet made the `TerminateExecution` request
    /// visible through `is_execution_terminating()` by the time `dispatch_synthetic`
    /// returns (turbo-dom#680).
    static DISPATCH_TERMINATED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Test-only deterministic watchdog: at the checkpoint a test armed, terminate execution and
/// let the interrupt land in guest code, as an embedder's watchdog does mid-call.
#[cfg(test)]
fn termination_checkpoint(scope: &mut v8::PinScope, name: &'static str) {
    if name == "method:reconciled" {
        TERMINATION_RECONCILED.with(|seen| seen.set(true));
    }
    let Some((_, lands)) = TERMINATE_AT
        .with(|at| at.get())
        .filter(|(at, _)| *at == name)
    else {
        return;
    };
    TERMINATE_AT.with(|at| at.set(None));
    scope.terminate_execution();
    let Some(nested) = lands else {
        return;
    };
    let code = v8::String::new(scope, "(function () { return 0; })()").unwrap();
    if nested {
        v8::tc_scope!(let scope, scope);
        if let Some(script) = v8::Script::compile(scope, code, None) {
            script.run(scope);
        }
    } else if let Some(script) = v8::Script::compile(scope, code, None) {
        script.run(scope);
    }
    if TERMINATION_NESTED_CANCEL.with(|armed| armed.replace(false)) {
        // A host can cancel through a newer catch while an older catch still
        // owns the termination. V8 resets only the current handler on cancel.
        {
            v8::tc_scope!(let nested, scope);
            nested.cancel_terminate_execution();
        }
        TERMINATION_STATE_AFTER_CANCEL.with(|state| {
            state.set(Some((false, scope.is_execution_terminating())));
        });
    }
}
#[cfg(not(test))]
#[inline(always)]
fn termination_checkpoint(_scope: &mut v8::PinScope, _name: &'static str) {}

fn wrap_inner<'s>(scope: &mut v8::PinScope<'s, '_>, handle: Handle) -> v8::Local<'s, v8::Object> {
    script_state::observe(handle);
    html_media::observe(handle);
    if scope.is_execution_terminating() {
        let context = scope.get_current_context();
        return context.global(scope);
    }
    if let Some(object) = DOM.with(|d| {
        d.borrow().as_ref().and_then(|state| {
            state
                .cache
                .get(&handle)
                .and_then(|weak| weak.to_local(scope))
        })
    }) {
        return object;
    }
    user_activation_gates::observe(handle);
    let owner = DOM_CONTEXTS.with(|d| d.borrow().get(&DOM_ID.with(|id| id.get())).cloned());
    let context = owner
        .as_ref()
        .map(|owner| dom_ownership::local(scope, owner))
        .unwrap_or_else(|| scope.get_current_context());
    let scope = &mut v8::ContextScope::new(scope, context);
    // invariant: natives run under the DomScope of an installed DOM
    let tmpl_g = DOM.with(|d| d.borrow().as_ref().unwrap().el_template.clone());
    let tmpl = dom_ownership::local(scope, &tmpl_g);
    termination_checkpoint(scope, "wrap:instance");
    let Some(obj) = tmpl.new_instance(scope) else {
        // Preserve the pending guest exception/termination without a Rust panic.
        let context = scope.get_current_context();
        return context.global(scope);
    };
    let h = v8::Integer::new_from_unsigned(scope, handle.raw());
    obj.set_internal_field(0, h.into());
    let owner = owner_tag(scope, DOM_ID.with(|id| id.get()));
    obj.set_internal_field(1, owner.into());
    let projector = current_node_projector(scope);
    // Raw bootstrap probes run before projection has been installed. Once it
    // exists, the captured projector supplies every interface without guest reads.
    if projector.is_none() {
        // Parser-created controls bypass createElement's JS wrapper. Select their live
        // interface prototype here too, so IDL getters work for query/innerHTML results.
        let tag = with_tree(|t| t.tag_name(handle))
            .flatten()
            .unwrap_or_default();
        let interface = match tag.to_ascii_lowercase().as_str() {
            "input" => Some("HTMLInputElement"),
            "textarea" => Some("HTMLTextAreaElement"),
            "select" => Some("HTMLSelectElement"),
            "option" => Some("HTMLOptionElement"),
            "button" => Some("HTMLButtonElement"),
            "label" => Some("HTMLLabelElement"),
            "canvas" => Some("HTMLCanvasElement"),
            "a" => Some("HTMLAnchorElement"),
            _ => None,
        };
        if let Some(interface) = interface {
            let global = scope.get_current_context().global(scope);
            // invariant: engine-built name, far below V8's string length limit
            let key = v8::String::new(scope, interface).unwrap();
            if let Some(ctor) = global
                .get(scope, key.into())
                .and_then(|v| v.to_object(scope))
            {
                let key = v8::String::new(scope, "prototype").unwrap();
                if let Some(proto) = ctor.get(scope, key.into()) {
                    if proto.is_object() {
                        obj.set_prototype(scope, proto);
                    }
                }
            }
        }
    }
    termination_checkpoint(scope, "wrap:cache");
    if scope.is_execution_terminating() {
        return obj;
    }
    let g = v8::Weak::new(scope, obj);
    DOM.with(|d| {
        if let Some(s) = d.borrow_mut().as_mut() {
            s.cache.insert(handle, g);
        }
    });
    dom_ownership::observe(scope, handle, obj);
    // Projection runs after caching, since accessors such as ownerDocument and
    // childNodes may synchronously wrap this node again.
    if let Some(function) = projector {
        termination_checkpoint(scope, "wrap:project");
        let undefined = v8::undefined(scope);
        if function
            .call(scope, undefined.into(), &[obj.into()])
            .is_none()
        {
            DOM.with(|dom| {
                if let Some(state) = dom.borrow_mut().as_mut() {
                    state.cache.remove(&handle);
                }
            });
        }
    }
    obj
}

/// Build native node sequences without consulting guest array prototypes.
fn node_array<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    handles: impl IntoIterator<Item = Handle>,
) -> v8::Local<'s, v8::Array> {
    let values = handles
        .into_iter()
        .map(|handle| wrap(scope, handle).into())
        .collect::<Vec<_>>();
    v8::Array::new_with_elements(scope, &values)
}

/// Wrap `Option<Handle>` as object-or-null.
fn wrap_opt<'s>(scope: &mut v8::PinScope<'s, '_>, h: Option<Handle>) -> v8::Local<'s, v8::Value> {
    match h {
        Some(h) => wrap(scope, h).into(),
        None => v8::null(scope).into(),
    }
}

fn arg_str(scope: &mut v8::PinScope, args: &v8::FunctionCallbackArguments, i: i32) -> String {
    args.get(i).to_rust_string_lossy(scope)
}

fn dom_units<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    value: v8::Local<v8::Value>,
) -> Option<Vec<u16>> {
    #[cfg(all(test, feature = "fast-api-profile"))]
    let conversion_started = fast_timing_start();
    if value.is_symbol() {
        let message = v8::String::new(scope, "Cannot convert a Symbol to a string").unwrap();
        let error = v8::Exception::type_error(scope, message);
        scope.throw_exception(error);
        return None;
    }
    let value = value.to_string(scope)?;
    let units = string_code_units(scope, value);
    #[cfg(all(test, feature = "fast-api-profile"))]
    fast_timing_conversion(conversion_started);
    Some(units)
}
/// Extract actual V8 DOM string units without a scalar conversion.
pub fn string_code_units(scope: &v8::PinScope, value: v8::Local<v8::String>) -> Vec<u16> {
    let mut units = vec![0; value.length()];
    value.write_v2(scope, 0, &mut units, v8::WriteFlags::empty());
    units
}
fn unit_string<'s>(scope: &mut v8::PinScope<'s, '_>, units: &[u16]) -> v8::Local<'s, v8::String> {
    let string = v8::String::new_from_two_byte(scope, units, v8::NewStringType::Normal);
    string_or_range_error(scope, string)
}

/// A page-derived UTF-8 string as a V8 string; see [`string_or_range_error`].
fn utf8_string<'s>(scope: &mut v8::PinScope<'s, '_>, text: &str) -> v8::Local<'s, v8::String> {
    let string = v8::String::new(scope, text);
    string_or_range_error(scope, string)
}

/// V8 refuses strings past `String::kMaxLength` (turbo-dom#183): page script can build a DOM
/// string that long. Throw `RangeError: Invalid string length`, V8's own error for an oversized
/// string, and hand back the empty string; the pending exception wins over any return value.
fn string_or_range_error<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    string: Option<v8::Local<'s, v8::String>>,
) -> v8::Local<'s, v8::String> {
    match string {
        Some(string) => string,
        None => {
            let message = v8::String::new(scope, "Invalid string length").unwrap();
            let error = v8::Exception::range_error(scope, message);
            scope.throw_exception(error);
            v8::String::empty(scope)
        }
    }
}

// ---- with-tree helpers (borrow the thread-local Tree) ----------------------------------------

fn with_tree<R>(f: impl FnOnce(&Tree) -> R) -> Option<R> {
    DOM.with(|d| d.borrow().as_ref().map(|s| f(&s.tree)))
}
fn with_tree_mut<R>(f: impl FnOnce(&mut Tree) -> R) -> Option<R> {
    with_tree_mut_tracking(f, true)
}

/// CharacterData values cannot move wrappers between ownership components.
/// Keep pending ownership work and the full mutation/observer lifecycle.
fn set_character_data_units(node: Handle, units: &[u16]) -> Option<()> {
    let may_reparent =
        with_tree(|tree| !matches!(tree.node_type_id(node), 3 | 4 | 7 | 8)).unwrap_or(true);
    with_tree_mut_tracking(
        |tree| tree.set_text_content_utf16(node, units),
        may_reparent,
    )
}

/// Only for detached leaf/empty-fragment allocation. `wrap` observes and places
/// the new wrapper before projection; no existing wrapper changes component.
fn with_tree_new_node(f: impl FnOnce(&mut Tree) -> Handle) -> Option<Handle> {
    with_tree_mut_tracking(f, false)
}

fn with_tree_mut_tracking<R>(f: impl FnOnce(&mut Tree) -> R, may_reparent: bool) -> Option<R> {
    mutation_observers::may_queue_events();
    let recording = mutation_observers::recording();
    DOM.with(|d| {
        d.borrow_mut().as_mut().map(|s| {
            if mutation_observers::suppressed() {
                s.tree.stop_recording();
            } else if recording {
                s.tree.start_recording();
            } else {
                s.tree.stop_recording();
            }
            s.ownership_dirty |= may_reparent;
            let result = f(&mut s.tree);
            s.document_base
                .refresh(&s.tree, s.event_handlers.base_url(), false);
            bump_mutation_epoch();
            result
        })
    })
}

/// Commit the native hover chain on the current document's tree (turbo-dom#597). This is a
/// pure selector-state change — no wrappers are created or destroyed — so, unlike
/// [`with_tree_mut`], it does not touch wrapper ownership or the mutation epoch; the tree
/// bumps its own version only when the chain actually changes, so an identical chain avoids
/// needless invalidation. Returns whether the chain changed, or `None` if no document is
/// installed in the current context (retired/unavailable).
pub(crate) fn commit_hover_chain(handles: &[Handle]) -> Option<bool> {
    DOM.with(|d| {
        d.borrow_mut()
            .as_mut()
            .map(|state| state.tree.set_hover_chain(handles))
    })
}

/// Read the native hover chain of the current document's tree (host inspection, #597).
pub(crate) fn current_hover_chain() -> Option<Vec<Handle>> {
    DOM.with(|d| {
        d.borrow()
            .as_ref()
            .map(|state| state.tree.hover_chain().to_vec())
    })
}

// ---- element methods -------------------------------------------------------------------------

/// Hosts that install their own DOMException after the binding (turbo-surf's runtime) hand
/// it over here, so natively raised exceptions are instances of the realm's interface.
pub fn register_dom_exception(scope: &mut v8::PinScope, constructor: v8::Local<v8::Function>) {
    // The constructor's own realm, never the (possibly parent) current context.
    let Some(context) = constructor.get_creation_context(scope) else {
        return;
    };
    let global = context.global(scope);
    let key = dom_exception_key(scope);
    global.set_private(scope, key, constructor.into());
}
/// A DOMException of the current realm's registered interface.
fn new_dom_exception<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    name: &str,
    message: &str,
) -> Option<v8::Local<'s, v8::Object>> {
    let text = v8::String::new(scope, message)?;
    let name = v8::String::new(scope, name)?;
    let global = scope.get_current_context().global(scope);
    let key = dom_exception_key(scope);
    let constructor = global
        .get_private(scope, key)
        .and_then(|value| v8::Local::<v8::Function>::try_from(value).ok())?;
    constructor.new_instance(scope, &[text.into(), name.into()])
}
/// The native half of the binding's `ts.realmDOMException()`: the current realm's registered
/// DOMException interface (an embedder's [`register_dom_exception`], else the binding's own,
/// recorded at install), or `undefined` before the bootstrap recorded it. The binding's JS
/// modules resolve every exception they raise through it when they raise it
/// (miaskiewicz/turbo-surf#42, miaskiewicz/turbo-dom#72).
fn native_realm_dom_exception(
    scope: &mut v8::PinScope,
    _args: v8::FunctionCallbackArguments,
    mut rv: v8::ReturnValue,
) {
    let global = scope.get_current_context().global(scope);
    let key = dom_exception_key(scope);
    if let Some(constructor) = global.get_private(scope, key) {
        rv.set(constructor);
    }
}
/// The binding's document-base URL resolver, `ts.resolveDocumentURL` (miaskiewicz/turbo-dom#71
/// srcset candidates and `currentSrc`, #73 the reflected `src` / `href` getters): `url` (argument 1) parsed against the base URL of the document of `node`
/// (argument 0) — its frozen document base, or the document URL without an effective
/// base. A base element's own href uses the current document URL. Unparseable URLs
/// are returned unchanged.
fn native_resolve_document_url(
    scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    mut rv: v8::ReturnValue,
) {
    let Ok(node) = v8::Local::<v8::Object>::try_from(args.get(0)) else {
        return;
    };
    let raw = args.get(1).to_rust_string_lossy(scope);
    let _dom = DomScope::for_object(scope, node);
    let own_base = handle_of(scope, node)
        .and_then(|handle| {
            with_tree(|tree| {
                tree.node_type_id(handle) == 1
                    && tree.namespace_id(handle) == 0
                    && tree.local_name(handle) == Some("base")
            })
        })
        .unwrap_or(false);
    let base = if own_base {
        document_base::fallback_url()
    } else {
        document_base::url()
    };
    let value = url::Url::parse(&base)
        .ok()
        .and_then(|base| base.join(&raw).ok())
        .map_or(raw, |url| url.to_string());
    if let Some(value) = v8::String::new(scope, &value) {
        rv.set(value.into());
    }
}

/// Serialize a parsed URL's WHATWG components to the JSON the `platform_globals.js` URL object
/// reads back (one object per field the IDL exposes). Every getter is `url::quirks`, the module
/// rust-url ships expressly for implementing the JS `URL` API, so the strings carry the spec
/// prefixes (`protocol` the trailing `:`, `search` the leading `?`, `hash` the leading `#`,
/// `host` the `:port`), matching Chrome field for field.
fn url_components_json(url: &url::Url) -> String {
    use url::quirks;
    // Chrome serializes a `file:` URL's origin as "file://" (a tuple origin with an empty host),
    // whereas WHATWG — and rust-url's `quirks::origin` — treat file origins as opaque ("null").
    // We follow Chrome, the parity target, for `URL.origin`.
    let origin = if url.scheme() == "file" {
        "file://".to_owned()
    } else {
        quirks::origin(url)
    };
    serde_json::json!({
        "href": quirks::href(url),
        "origin": origin,
        "protocol": quirks::protocol(url),
        "username": quirks::username(url),
        "password": quirks::password(url),
        "host": quirks::host(url),
        "hostname": quirks::hostname(url),
        "port": quirks::port(url),
        "pathname": quirks::pathname(url),
        "search": quirks::search(url),
        "hash": quirks::hash(url),
    })
    .to_string()
}

/// Parse `input` with an optional `base`, following WHATWG's two-step URL parse: a base, when
/// given, is parsed first (a bad base is itself a failure) and the input is resolved against it.
fn url_parse_with_base(input: &str, base: Option<&str>) -> Option<url::Url> {
    match base {
        Some(base) => url::Url::parse(base).ok()?.join(input).ok(),
        None => url::Url::parse(input).ok(),
    }
}

/// Apply a WHATWG component setter to the URL serialized as `href`, returning the components
/// JSON of the result — or `None` when `href` does not re-parse. `href` is always a
/// serialization this backend produced from a successful parse, so a non-round-tripping `href`
/// is a defensive case (not page input); rather than panic in a V8 callback we hand `None` back
/// and `platform_globals.js` keeps the URL's current components unchanged.
fn url_set_member(href: &str, member: &str, value: &str) -> Option<String> {
    use url::quirks;
    let mut url = url::Url::parse(href).ok()?;
    match member {
        "protocol" => drop(quirks::set_protocol(&mut url, value)),
        "username" => drop(quirks::set_username(&mut url, value)),
        "password" => drop(quirks::set_password(&mut url, value)),
        "host" => drop(quirks::set_host(&mut url, value)),
        "hostname" => drop(quirks::set_hostname(&mut url, value)),
        "port" => drop(quirks::set_port(&mut url, value)),
        "pathname" => quirks::set_pathname(&mut url, value),
        "search" => quirks::set_search(&mut url, value),
        "hash" => quirks::set_hash(&mut url, value),
        // platform_globals.js only issues the nine WHATWG component setters above.
        other => unreachable!("unknown URL member setter {other:?}"),
    }
    Some(url_components_json(&url))
}

/// Set the query on the URL serialized as `href` (the URLSearchParams → URL update), returning
/// the result's components JSON — or `None` when `href` does not re-parse (see `url_set_member`).
fn url_set_query(href: &str, query: Option<&str>) -> Option<String> {
    let mut url = url::Url::parse(href).ok()?;
    url.set_query(query);
    Some(url_components_json(&url))
}

/// Keep an allocation failure from writing a partial callback result.
fn set_url_json_value(rv: &mut v8::ReturnValue, value: Option<v8::Local<v8::String>>) {
    if let Some(value) = value {
        rv.set(value.into());
    }
}

/// The URL / URLSearchParams backend for `platform_globals.js` (`__tsNs.urlNative`). All WHATWG
/// URL parsing, component mutation and `application/x-www-form-urlencoded` (de)serialization run
/// through rust-url (`url::quirks` + `url::form_urlencoded`), so the JS layer only marshals; it
/// never re-implements the standard. Ops:
/// - `parse(input, base?)` → the components JSON, or `null` on a parse failure.
/// - `setMember(href, member, value)` → components after a WHATWG component setter (`href` always
///   re-parses cleanly, so this never fails; an invalid component value is a no-op, as in Chrome).
/// - `setHref(value)` → components after a fresh parse of `value`, or `null` on failure.
/// - `setQuery(href, query|null)` → components after setting the query verbatim (the
///   URLSearchParams → URL update: the serialized pairs are stored as-is; `null` drops the `?`).
/// - `formParse(query)` → `[[name, value], …]` for `query` (no leading `?`).
/// - `formSerialize([[name, value], …])` → the serialized query string.
fn native_url_dispatch(
    scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    mut rv: v8::ReturnValue,
) {
    let op = args.get(0).to_rust_string_lossy(scope);
    let arg_str = |scope: &mut v8::PinScope, i: i32| args.get(i).to_rust_string_lossy(scope);
    let set_json = |scope: &mut v8::PinScope, rv: &mut v8::ReturnValue, text: &str| {
        let value = v8::String::new(scope, text);
        set_url_json_value(rv, value);
    };
    match op.as_str() {
        "parse" => {
            let input = arg_str(scope, 1);
            let base = if args.get(2).is_undefined() || args.get(2).is_null() {
                None
            } else {
                Some(arg_str(scope, 2))
            };
            match url_parse_with_base(&input, base.as_deref()) {
                Some(url) => set_json(scope, &mut rv, &url_components_json(&url)),
                None => rv.set(v8::null(scope).into()),
            }
        }
        "setMember" => {
            let href = arg_str(scope, 1);
            let member = arg_str(scope, 2);
            let value = arg_str(scope, 3);
            match url_set_member(&href, &member, &value) {
                Some(json) => set_json(scope, &mut rv, &json),
                None => rv.set(v8::null(scope).into()),
            }
        }
        "setHref" => {
            let value = arg_str(scope, 1);
            match url::Url::parse(&value) {
                Ok(url) => set_json(scope, &mut rv, &url_components_json(&url)),
                Err(_) => rv.set(v8::null(scope).into()),
            }
        }
        "setQuery" => {
            let href = arg_str(scope, 1);
            let query = if args.get(2).is_null() {
                None
            } else {
                Some(arg_str(scope, 2))
            };
            match url_set_query(&href, query.as_deref()) {
                Some(json) => set_json(scope, &mut rv, &json),
                None => rv.set(v8::null(scope).into()),
            }
        }
        "formParse" => {
            let query = arg_str(scope, 1);
            let pairs: Vec<[String; 2]> = url::form_urlencoded::parse(query.as_bytes())
                .map(|(name, value)| [name.into_owned(), value.into_owned()])
                .collect();
            set_json(
                scope,
                &mut rv,
                &serde_json::to_string(&pairs).unwrap_or_default(),
            );
        }
        "formSerialize" => {
            let pairs_json = arg_str(scope, 1);
            let pairs: Vec<[String; 2]> = serde_json::from_str(&pairs_json).unwrap_or_default();
            let mut serializer = url::form_urlencoded::Serializer::new(String::new());
            for [name, value] in &pairs {
                serializer.append_pair(name, value);
            }
            set_json(scope, &mut rv, &serializer.finish());
        }
        // platform_globals.js only issues the six ops above.
        other => unreachable!("unknown urlNative op {other:?}"),
    }
}

fn dom_exception_key<'s>(scope: &mut v8::PinScope<'s, '_>) -> v8::Local<'s, v8::Private> {
    let name = v8::String::new(scope, "turbo.native.DOMException").unwrap();
    v8::Private::for_api(scope, Some(name))
}

fn throw_dom_error(scope: &mut v8::PinScope, name: &str, message: &str) {
    // Some messages quote page text (an invalid selector), which can pass V8's string length
    // limit: that surfaces as the #183 RangeError instead.
    let Some(text) = v8::String::new(scope, message) else {
        string_or_range_error(scope, None);
        return;
    };
    // invariant: engine-built name, far below V8's string length limit
    let name_value = v8::String::new(scope, name).unwrap();
    let global = scope.get_current_context().global(scope);
    let key = dom_exception_key(scope);
    if let Some(constructor) = global
        .get_private(scope, key)
        .and_then(|value| v8::Local::<v8::Function>::try_from(value).ok())
    {
        if let Some(error) = constructor.new_instance(scope, &[text.into(), name_value.into()]) {
            scope.throw_exception(error.into());
        }
        return;
    }
    // Initialization failures can precede installation of the browser constructor.
    let error = v8::Exception::error(scope, text);
    // invariant: engine template instantiation (stack_edge_tests covers stack exhaustion)
    let object = v8::Local::<v8::Object>::try_from(error).unwrap();
    let key = v8::String::new(scope, "name").unwrap();
    object.set(scope, key.into(), name_value.into());
    scope.throw_exception(error);
}

fn el_attach_shadow(
    scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    mut rv: v8::ReturnValue,
) {
    let _dom = DomScope::for_object(scope, args.this());
    // custom_elements.js's Element.prototype.attachShadow is this native's only caller (it
    // calls through its captured Reflect.apply): it passes a plain object literal it built,
    // whose mode it validated as "open" or "closed" and whose slotAssignment is a string. The
    // receiver is still checked, since the wrapper runs page getters after its own check.
    let Some(host) = receiver_handle(scope, &args, &[1]) else {
        return;
    };
    let options = v8::Local::<v8::Object>::try_from(args.get(0)).expect("a ShadowRootInit");
    let mode = get_str_prop(scope, options, "mode").expect("a validated ShadowRootMode");
    let assignment =
        get_str_prop(scope, options, "slotAssignment").expect("a slotAssignment string");
    if assignment != "named" && assignment != "manual" {
        let text = v8::String::new(scope, "Invalid slotAssignment").unwrap();
        let error = v8::Exception::type_error(scope, text);
        scope.throw_exception(error);
        return;
    }
    if !with_tree(|tree| shadow_html::valid_host(tree, host)).unwrap_or(false) {
        throw_dom_error(
            scope,
            "NotSupportedError",
            "This element cannot attach another shadow root",
        );
        return;
    }
    if let Some(existing) = with_tree(|tree| tree.shadow_root(host)).flatten() {
        if let Some(root) = shadow_html::reattach(scope, existing, &mode) {
            rv.set(root.into());
        }
        return;
    }
    // invariant: an installed DOM tree is in scope
    let root = with_tree_mut(|tree| tree.attach_shadow(host)).unwrap();
    DOM.with(|state| {
        state
            .borrow_mut()
            .as_mut()
            // invariant: natives run under the DomScope of an installed DOM
            .unwrap()
            .shadow_modes
            .insert(root, mode)
    });
    let node = wrap(scope, root);
    shadow_slots::configure(scope, node, assignment == "manual");
    shadow_html::configure(scope, node, options);
    rv.set(node.into());
}

fn get_shadow_root(
    scope: &mut v8::PinScope,
    _name: v8::Local<v8::Name>,
    args: v8::PropertyCallbackArguments,
    mut rv: v8::ReturnValue<v8::Value>,
) {
    let _dom = DomScope::for_object(scope, args.holder());
    let root = handle_of(scope, args.holder())
        .and_then(|host| with_tree(|tree| tree.shadow_root(host)).flatten());
    let root = root.filter(|root| {
        DOM.with(|state| {
            state
                .borrow()
                .as_ref()
                .and_then(|state| state.shadow_modes.get(root))
                .is_some_and(|mode| mode == "open")
        })
    });
    let value = wrap_opt(scope, root);
    rv.set(value);
}

fn get_shadow_host(
    scope: &mut v8::PinScope,
    _name: v8::Local<v8::Name>,
    args: v8::PropertyCallbackArguments,
    mut rv: v8::ReturnValue<v8::Value>,
) {
    let _dom = DomScope::for_object(scope, args.holder());
    let host = handle_of(scope, args.holder())
        .and_then(|root| with_tree(|tree| tree.shadow_host(root)).flatten());
    if let Some(host) = host {
        let value = wrap(scope, host);
        rv.set(value.into());
    }
}

fn get_shadow_mode(
    scope: &mut v8::PinScope,
    _name: v8::Local<v8::Name>,
    args: v8::PropertyCallbackArguments,
    mut rv: v8::ReturnValue<v8::Value>,
) {
    let (_dom, root) = enter_holder(scope, &args);
    let mode = DOM.with(|state| {
        state
            .borrow()
            .as_ref()
            .and_then(|state| state.shadow_modes.get(&root))
            .cloned()
    });
    if let Some(mode) = mode {
        // invariant: engine-built name, far below V8's string length limit
        let value = v8::String::new(scope, &mode).unwrap();
        rv.set(value.into());
    }
}

fn get_is_shadow_root(
    scope: &mut v8::PinScope,
    _name: v8::Local<v8::Name>,
    args: v8::PropertyCallbackArguments,
    mut rv: v8::ReturnValue<v8::Value>,
) {
    let _dom = DomScope::for_object(scope, args.holder());
    let is_shadow = handle_of(scope, args.holder())
        .and_then(|h| with_tree(|tree| tree.is_shadow_root(h)))
        .unwrap_or(false);
    rv.set_bool(is_shadow);
}

fn el_append_child<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue,
) {
    let _dom = DomScope::for_object(scope, args.this());
    let Some(parent) = receiver_handle(scope, &args, &[]) else {
        return;
    };
    let Some(child) = dom_mutations::incoming_node(scope, &args, 0) else {
        return;
    };
    if dom_mutations::insert_inputs_node_named(
        scope,
        parent,
        &[dom_mutations::Incoming::Node(child)],
        None,
        &[],
        "appendChild",
    ) {
        rv.set(args.get(0));
    }
}

fn el_remove_child<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue,
) {
    let _dom = DomScope::for_object(scope, args.this());
    let Some(parent) = receiver_handle(scope, &args, &[]) else {
        return;
    };
    let Some(child) = dom_mutations::reference_argument(scope, &args, 0) else {
        return;
    };
    if with_tree(|tree| tree.parent(child) != Some(parent)).unwrap_or(true) {
        throw_dom_error(
            scope,
            "NotFoundError",
            "Failed to execute 'removeChild' on 'Node': The node to be removed is not a child of this node.",
        );
        return;
    }
    let child_node = wrap(scope, child);
    if !dom_mutations::disconnect_for_removal(scope, child_node, true) {
        return;
    }
    let _current_owner = DomScope::for_object(scope, args.this());
    let parent = handle_of(scope, args.this()).expect("retained parent");
    let child = handle_of(scope, child_node)
        .filter(|_| dom_id_of(scope, child_node) == dom_id_of(scope, args.this()));
    let Some(child) = child
        .filter(|&child| with_tree(|tree| tree.parent(child) == Some(parent)).unwrap_or(false))
    else {
        throw_dom_error(scope, "NotFoundError", "Failed to execute 'removeChild' on 'Node': The node to be removed is no longer a child of this node. Perhaps it was moved in a 'blur' event handler?");
        return;
    };
    range_live::removing(scope, child);
    with_tree_mut(|tree| tree.remove_child(parent, child));
    form_checked_state::owner_changes();
    rv.set(args.get(0));
}

fn el_replace_child<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue,
) {
    let _dom = DomScope::for_object(scope, args.this());
    let Some(parent) = receiver_handle(scope, &args, &[]) else {
        return;
    };
    let Some(child) = dom_mutations::incoming_node(scope, &args, 0) else {
        return;
    };
    let Some(old) = dom_mutations::insertion_reference_argument(scope, &args, 1, parent, child)
    else {
        return;
    };
    let reference = with_tree(|tree| tree.next_sibling(old)).flatten();
    if dom_mutations::insert_inputs_node_named(
        scope,
        parent,
        &[dom_mutations::Incoming::Node(child)],
        reference,
        &[old],
        "replaceChild",
    ) {
        rv.set(args.get(1));
    }
}

// ---- CharacterData methods (text/comment nodes) ----------------------------------------------
fn arg_usize(
    scope: &mut v8::PinScope,
    args: &v8::FunctionCallbackArguments,
    i: i32,
) -> Option<usize> {
    args.get(i).uint32_value(scope).map(|value| value as usize)
}
fn character_units(node: Handle) -> Vec<u16> {
    with_tree(|tree| tree.node_value_utf16(node).unwrap_or_default()).unwrap_or_default()
}
fn checked_character_offset(scope: &mut v8::PinScope, node: Handle, offset: usize) -> bool {
    if offset > character_units(node).len() {
        throw_dom_error(
            scope,
            "IndexSizeError",
            "CharacterData offset exceeds its length",
        );
        false
    } else {
        true
    }
}
fn replace_character_data(
    scope: &mut v8::PinScope,
    node: Handle,
    offset: usize,
    count: usize,
    data: &[u16],
) {
    let mut units = character_units(node);
    if !checked_character_offset(scope, node, offset) {
        return;
    }
    let count = count.min(units.len() - offset);
    let inserted = data.to_vec();
    range_live::replacing_data(scope, node, offset, count, inserted.len());
    units.splice(offset..offset + count, inserted);
    set_character_data_units(node, &units);
}
fn el_split_text(
    scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    mut rv: v8::ReturnValue,
) {
    let _dom = DomScope::for_object(scope, args.this());
    let Some(_) = receiver_handle(scope, &args, &[3, 4]) else {
        return;
    };
    if !require_arguments(scope, &args, 1) {
        return;
    }
    let Some(off) = arg_usize(scope, &args, 0) else {
        return;
    };
    // Offset conversion can adopt the receiver into another document.
    let _current_owner = DomScope::for_object(scope, args.this());
    let Some(h) = receiver_handle(scope, &args, &[3, 4]) else {
        return;
    };
    if !checked_character_offset(scope, h, off) {
        return;
    }
    // Receiver recapture above proves this document live after offset coercion.
    let new_h = with_tree_mut(|tree| tree.split_text_utf16(h, off))
        .expect("validated Text owns an installed document");
    range_live::splitting(scope, h, new_h, off);
    let node = wrap(scope, new_h);
    rv.set(node.into());
}

/// Install immutable host handler authorization for the current context's document.
pub fn install_inline_event_handlers(
    scope: &mut v8::PinScope,
    callback: v8::Local<v8::Function>,
    base: &str,
) {
    let id = scope
        .get_current_context()
        .get_slot::<DomContextId>()
        .map_or(0, |id| id.0);
    let _dom = DomScope::enter(id);
    event_handlers::install(scope, Some(callback), base);
}

/// Install host-only Trusted Types authorization for this Window's native factory.
pub fn install_trusted_types_policy(
    scope: &mut v8::PinScope,
    callback: v8::Local<v8::Function>,
) -> bool {
    trusted_types::install_policy(scope, callback).is_some()
}

/// Convert a host sink input using the target document's native Trusted Types policy.
/// Typed values are unwrapped from private fields, without guest `toString` dispatch.
pub fn trusted_type_string<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    document: v8::Local<'s, v8::Object>,
    input: v8::Local<'s, v8::Value>,
    kind: &str,
    sink: &str,
    prefix: &str,
) -> Option<v8::Local<'s, v8::String>> {
    let units = trusted_types::units(scope, document, input, kind, sink, prefix, false)?;
    v8::String::new_from_two_byte(scope, &units, v8::NewStringType::Normal)
}

/// Read exact branded script source for the native engine's code-generation callback.
/// Ordinary objects and proxies remain ordinary eval arguments without coercion.
pub fn trusted_script_source<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    input: v8::Local<'s, v8::Value>,
) -> Option<v8::Local<'s, v8::String>> {
    trusted_types::script_source(scope, input)
}

/// Set host sandbox admission for the current document's form default action.
/// The value belongs to the native document, so borrowed methods and adopted
/// controls use their actual target document rather than guest-visible flags.
pub fn set_form_submission_blocked(scope: &mut v8::PinScope, blocked: bool) {
    let id = scope
        .get_current_context()
        .get_slot::<DomContextId>()
        .map_or(0, |id| id.0);
    let _dom = DomScope::enter(id);
    DOM.with(|dom| {
        if let Some(dom) = dom.borrow_mut().as_mut() {
            dom.form_submission_blocked = blocked;
        }
    });
}

/// How `window.matchMedia` and getComputedStyle's `@media` / `@import` media lists behave.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MediaMode {
    /// Chrome's: a live `MediaQueryList` and media lists evaluated against the viewport.
    #[default]
    Chrome,
    /// jsdom 27's (vitest's jsdom environment): no `matchMedia`, and a media list applies
    /// only when one of its items is exactly `screen` (an `@import` also with no list).
    Jsdom,
}

/// Set the current window's [`MediaMode`] (installs start in [`MediaMode::Chrome`]).
pub fn set_media_mode(scope: &mut v8::PinScope, mode: MediaMode) {
    let id = scope
        .get_current_context()
        .get_slot::<DomContextId>()
        .map_or(0, |id| id.0);
    let _dom = DomScope::enter(id);
    run_js(
        scope,
        match mode {
            MediaMode::Chrome => "__tsNs.setMediaMode('chrome')",
            MediaMode::Jsdom => "__tsNs.setMediaMode('jsdom')",
        },
    );
}

/// Validation of entries in TouchEvent init lists, independently of CSS/media settings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TouchEventMode {
    /// Require branded Touch objects, as Chrome does (the default).
    #[default]
    Chrome,
    /// Retain arbitrary list entries unchanged, for jsdom test environments.
    Jsdom,
}

/// Set the current realm's TouchEvent list validation mode. Existing lists are unchanged.
pub fn set_touch_event_mode(scope: &mut v8::PinScope, mode: TouchEventMode) {
    run_js(
        scope,
        match mode {
            TouchEventMode::Chrome => "__tsNs.setTouchEventMode('chrome')",
            TouchEventMode::Jsdom => "__tsNs.setTouchEventMode('jsdom')",
        },
    );
}

/// Serialization compatibility for computed text-decoration (other properties retain Chrome semantics).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ComputedStyleMode {
    /// Chrome computed-value serialization (the default).
    #[default]
    Chrome,
    /// Preserve the declared text-decoration shorthand, as jsdom does.
    Jsdom,
}

/// Set the current realm's computed-style serialization mode, independently of CSS/media switches.
pub fn set_computed_style_mode(scope: &mut v8::PinScope, mode: ComputedStyleMode) {
    run_js(
        scope,
        match mode {
            ComputedStyleMode::Chrome => "__tsNs.setComputedStyleMode('chrome')",
            ComputedStyleMode::Jsdom => "__tsNs.setComputedStyleMode('jsdom')",
        },
    );
}

/// Whether the current window runs CSS transitions (turbo-dom#313). **On by default**: every
/// install starts with it on, as Chrome, so an embedder that never calls this keeps Chrome's
/// behaviour. On, a transitioned property's computed-value change creates a `CSSTransition`
/// that animates the property and dispatches `transitionrun`, `transitionstart`,
/// `transitionend` and `transitioncancel` (`TransitionEvent`) as Chrome 156 does. Off (jsdom
/// 27's behaviour, for turbo-test's vitest parity), no `CSSTransition` is created, so
/// getComputedStyle reports the declared (end) value at once and no transition event fires.
///
/// Independent of [`set_css_animations`] (`@keyframes` animations) and of [`MediaMode`]. With
/// both switches off the Web Animations surface jsdom lacks (`animate`, `getAnimations`,
/// `document.timeline`, `Animation`, `CSSTransition`, `AnimationEvent`, ...) is hidden too;
/// turning either back on restores the same bindings. `TransitionEvent` always stays.
pub fn set_css_transitions(scope: &mut v8::PinScope, enabled: bool) {
    set_css_switch(scope, "setCssTransitions", enabled);
}

/// Whether the current window runs CSS `@keyframes` animations (turbo-dom#313). **On by
/// default**: every install starts with it on, as Chrome, so an embedder that never calls
/// this keeps Chrome's behaviour. On, an element's `animation-name` naming a `@keyframes`
/// rule creates a `CSSAnimation` that animates the element and dispatches `animationstart`,
/// `animationiteration`, `animationend` and `animationcancel` (`AnimationEvent`) as Chrome
/// 156 does. Off (jsdom 27's behaviour, for turbo-test's vitest parity), no `CSSAnimation` is
/// created, so getComputedStyle reports the element's own value and no animation event
/// fires. Script animations (`Element.animate`) are not CSS animations and are unaffected.
///
/// Independent of [`set_css_transitions`] and of [`MediaMode`]; with both switches off the
/// Web Animations surface jsdom lacks is hidden (see [`set_css_transitions`]).
pub fn set_css_animations(scope: &mut v8::PinScope, enabled: bool) {
    set_css_switch(scope, "setCssAnimations", enabled);
}

/// Host-owned effect presentation policy for one installed Window. Timing, events,
/// promises and Web Animations interfaces are independent of this policy.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AnimationPresentation {
    Enabled,
    Disabled,
}

/// Configure the current genuine Window's animation presentation. Install this
/// before guest scripts when configuring a session; independently installed child
/// Windows start enabled and require their own host setup. Disabled presentation
/// exposes underlying computed styles for CSS and script effects without changing
/// their canonical records or clock. This does not disable ordinary transforms.
/// Returns false when the private installed capability is unavailable.
pub fn set_animation_presentation(scope: &mut v8::PinScope, policy: AnimationPresentation) -> bool {
    let context = scope.get_current_context();
    let id = context.get_slot::<DomContextId>().map_or(0, |id| id.0);
    let owner = DOM_CONTEXTS.with(|contexts| {
        contexts
            .borrow()
            .get(&id)
            .and_then(|context| context.to_local(scope))
    });
    if owner != Some(context) {
        return false;
    }
    let _dom = DomScope::enter(id);
    if !DOM.with(|state| {
        state
            .borrow()
            .as_ref()
            .is_some_and(|state| state.browsing_context)
    }) {
        return false;
    }
    v8::tc_scope!(let scope, scope);
    let Some(namespace) = crate_surface::engine_namespace(scope) else {
        return false;
    };
    let Some(name) = v8::String::new(scope, "setAnimationPresentation") else {
        return false;
    };
    if namespace.has_own_property(scope, name.into()) != Some(true) {
        return false;
    }
    let Some(value) = namespace.get(scope, name.into()) else {
        return false;
    };
    let Ok(function) = v8::Local::<v8::Function>::try_from(value) else {
        return false;
    };
    let enabled = v8::Boolean::new(scope, policy == AnimationPresentation::Enabled);
    function
        .call(scope, namespace.into(), &[enabled.into()])
        .is_some()
}

/// Run one of animations.js's CSS switches in the current window's DOM.
fn set_css_switch(scope: &mut v8::PinScope, switch: &str, enabled: bool) {
    let id = scope
        .get_current_context()
        .get_slot::<DomContextId>()
        .map_or(0, |id| id.0);
    let _dom = DomScope::enter(id);
    run_js(scope, &format!("__tsNs.{switch}({enabled})"));
}

/// Frozen URL of the first connected base, read without guest getters.
pub fn form_submission_base_href(
    scope: &mut v8::PinScope,
    form: v8::Local<v8::Object>,
) -> Option<String> {
    let _dom = DomScope::for_object(scope, form);
    document_base::frozen()
}

/// Construct a native form entry list after FormData's nullable argument conversion.
fn form_data_entries_impl<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    form: v8::Local<'s, v8::Value>,
    submitter: v8::Local<'s, v8::Value>,
    hold: bool,
) -> Option<v8::Local<'s, v8::Array>> {
    let _dom = match v8::Local::<v8::Object>::try_from(form) {
        Ok(form) => DomScope::for_object(scope, form),
        Err(_) => DomScope::enter(
            scope
                .get_current_context()
                .get_slot::<DomContextId>()
                .map_or(0, |id| id.0),
        ),
    };
    let id = DOM_ID.with(std::cell::Cell::get);
    let context = DOM_CONTEXTS.with(|contexts| {
        contexts
            .borrow()
            .get(&id)
            .and_then(|context| context.to_local(scope))
    })?;
    let callback = context
        .get_slot::<FormEntryListReader>()?
        .0
        .to_local(scope)?;
    let scope = &mut v8::ContextScope::new(scope, context);
    let receiver = v8::undefined(scope);
    let hold = v8::Boolean::new(scope, hold);
    v8::Local::<v8::Array>::try_from(callback.call(
        scope,
        receiver.into(),
        &[form, submitter, hold.into()],
    )?)
    .ok()
}
pub fn form_data_constructor_entries<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    form: v8::Local<'s, v8::Value>,
    submitter: v8::Local<'s, v8::Value>,
) -> Option<v8::Local<'s, v8::Array>> {
    form_data_entries_impl(scope, form, submitter, false)
}
/// Begin a runtime constructor transaction. The host must finish only after success.
pub fn begin_form_data_constructor_entries<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    form: v8::Local<'s, v8::Value>,
    submitter: v8::Local<'s, v8::Value>,
) -> Option<v8::Local<'s, v8::Array>> {
    form_data_entries_impl(scope, form, submitter, true)
}
/// Release a successfully acquired runtime constructor entry-list transaction.
pub fn finish_form_data_constructor(scope: &mut v8::PinScope, form: v8::Local<v8::Value>) {
    let Ok(form) = v8::Local::<v8::Object>::try_from(form) else {
        return;
    };
    let _dom = DomScope::for_object(scope, form);
    let Some(handle) = handle_of(scope, form) else {
        return;
    };
    if !with_tree(|tree| {
        tree.tag_name(handle)
            .is_some_and(|name| name.eq_ignore_ascii_case("form"))
    })
    .unwrap_or(false)
    {
        return;
    }
    let name = v8::String::new(scope, "turbo.forms.private.constructing-entries").unwrap();
    let key = v8::Private::for_api(scope, Some(name));
    let value = v8::Boolean::new(scope, false);
    form.set_private(scope, key, value.into());
}
/// Construct the owner-document native form entry list, without submission events.
pub fn form_submission_entries<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    form: v8::Local<'s, v8::Object>,
    submitter: v8::Local<'s, v8::Value>,
) -> Option<v8::Local<'s, v8::Array>> {
    form_data_constructor_entries(scope, form.into(), submitter)
}
/// Read first connected base target directly from the native owner document.
pub fn form_submission_base_target(
    scope: &mut v8::PinScope,
    form: v8::Local<v8::Object>,
) -> Option<String> {
    let _dom = DomScope::for_object(scope, form);
    with_tree(|tree| {
        tree.query_selector_all("base[target]")
            .iter()
            .find_map(|&node| {
                is_connected(tree, node)
                    .then(|| tree.get_attribute(node, "target").map(str::to_owned))
                    .flatten()
            })
    })
    .flatten()
}

/// Dispatch a trusted formdata event with the actual runtime's mutable FormData.
pub fn dispatch_formdata_event<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    form: v8::Local<'s, v8::Object>,
    data: v8::Local<'s, v8::Value>,
) -> bool {
    let _dom = DomScope::for_object(scope, form);
    let id = DOM_ID.with(std::cell::Cell::get);
    let Some(context) = DOM_CONTEXTS.with(|contexts| {
        contexts
            .borrow()
            .get(&id)
            .and_then(|context| context.to_local(scope))
    }) else {
        return false;
    };
    let Some(callback) = context
        .get_slot::<FormDataEventDispatcher>()
        .and_then(|entry| entry.0.to_local(scope))
    else {
        return false;
    };
    let scope = &mut v8::ContextScope::new(scope, context);
    let receiver = v8::undefined(scope);
    callback
        .call(scope, receiver.into(), &[form.into(), data])
        .is_some()
}

/// Capture genuine runtime File/FormData snapshot authority for this native document.
pub fn install_form_value_reader(
    scope: &mut v8::PinScope,
    callback: v8::Local<v8::Function>,
) -> bool {
    let Some(context) = callback.get_creation_context(scope) else {
        return false;
    };
    let scope = &mut v8::ContextScope::new(scope, context);
    let id = scope
        .get_current_context()
        .get_slot::<DomContextId>()
        .map_or(0, |id| id.0);
    let _dom = DomScope::enter(id);
    context_rehydrate::capture::<FormValueReader>(scope, callback).is_some()
}

/// Register a host-only submission admission/queue callback for this native document.
/// The document owns the V8 edge; retiring it does not leave a host rooted realm.
pub fn install_form_submission_handler(
    scope: &mut v8::PinScope,
    callback: v8::Local<v8::Function>,
) -> bool {
    let Some(context) = callback.get_creation_context(scope) else {
        return false;
    };
    let scope = &mut v8::ContextScope::new(scope, context);
    let id = scope
        .get_current_context()
        .get_slot::<DomContextId>()
        .map_or(0, |id| id.0);
    let _dom = DomScope::enter(id);
    let Some(callback) = dom_ownership::helper_function(scope, callback) else {
        return false;
    };
    DOM.with(|dom| {
        let mut dom = dom.borrow_mut();
        let Some(dom) = dom.as_mut() else {
            return false;
        };
        dom.form_submission_handler = Some(callback);
        true
    })
}

/// Install immutable host CSS authorization for the current context's document.
pub fn install_css_policy(scope: &mut v8::PinScope, callback: v8::Local<v8::Function>) {
    let id = scope
        .get_current_context()
        .get_slot::<DomContextId>()
        .map_or(0, |id| id.0);
    let _dom = DomScope::enter(id);
    css_policy::install(scope, callback);
}

// rtdom's native style cascade (turbo-dom `cascade::computed_style`) resolves a property's computed
// value WITH inheritance for the inherited set (color, visibility, font-*, …). getComputedStyle's
// JS cascade only sees an element's OWN matched rules + inline style, so an inherited property like
// `visibility: hidden` set on an ancestor never reached descendants — testing-library then treated a
// hidden subtree as query-visible. JS getComputedStyle calls this for those inherited properties.
// (The result is version-cached on the Tree, so repeated calls within a render are cheap.)
fn el_cascade_prop(
    scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    mut rv: v8::ReturnValue,
) {
    let _dom = DomScope::for_object(scope, args.this());
    let Some(h) = receiver_handle(scope, &args, &[1]) else {
        return;
    };
    let name = arg_str(scope, &args, 0);
    // JS inherits document-sheet values from fresh composed-parent snapshots;
    // native text only supplies shadow-scoped rules the JS cascade lacks.
    if !with_tree(|t| css_policy::shadow_scoped(t, h)).unwrap_or(false) {
        rv.set(v8::String::empty(scope).into());
        return;
    }
    let policy = css_policy::shadow_cascade_policy(scope);
    let val = with_tree(|t| {
        let computed = turbo_dom_parser::rtdom::cascade::computed_style_with_policy(t, h, &policy);
        Some(turbo_dom_parser::rtdom::cascade::get_property_value(
            &computed, &name,
        ))
    })
    .flatten()
    .unwrap_or_default();
    // turbo-dom#183: fails only past V8's string length limit
    rv.set(utf8_string(scope, &val).into());
}

// Convert all WebIDL Node/string arguments before native sequence conversion has effects.
fn resolve_nodes<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: &v8::FunctionCallbackArguments<'s>,
    start: i32,
) -> Option<Vec<dom_mutations::Incoming<'s>>> {
    let mut out = Vec::new();
    for index in start..args.length() {
        let value = args.get(index);
        if value.is_object() {
            let object = value.to_object(scope)?;
            if handle_of(scope, object).is_some() {
                out.push(dom_mutations::Incoming::Node(object));
                continue;
            }
        }
        out.push(dom_mutations::Incoming::Text(dom_units(scope, value)?));
    }
    Some(out)
}

fn el_before<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    _rv: v8::ReturnValue,
) {
    let _dom = DomScope::for_object(scope, args.this());
    let Some(h) = receiver_handle(scope, &args, &[1, 3, 4, 7, 8, 10]) else {
        return;
    };
    let Some(nodes) = resolve_nodes(scope, &args, 0) else {
        return;
    };
    dom_mutations::sibling_mutation(scope, h, &nodes, false, false);
}
fn el_after<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    _rv: v8::ReturnValue,
) {
    let _dom = DomScope::for_object(scope, args.this());
    let Some(h) = receiver_handle(scope, &args, &[1, 3, 4, 7, 8, 10]) else {
        return;
    };
    let Some(nodes) = resolve_nodes(scope, &args, 0) else {
        return;
    };
    dom_mutations::sibling_mutation(scope, h, &nodes, true, false);
}
fn el_replace_with<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    _rv: v8::ReturnValue,
) {
    let _dom = DomScope::for_object(scope, args.this());
    let Some(h) = receiver_handle(scope, &args, &[1, 3, 4, 7, 8, 10]) else {
        return;
    };
    let Some(nodes) = resolve_nodes(scope, &args, 0) else {
        return;
    };
    dom_mutations::sibling_mutation(scope, h, &nodes, true, true);
}
fn el_replace_children<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    _rv: v8::ReturnValue,
) {
    let _dom = DomScope::for_object(scope, args.this());
    let Some(h) = receiver_handle(scope, &args, &[1, 9, 11]) else {
        return;
    };
    let Some(nodes) = resolve_nodes(scope, &args, 0) else {
        return;
    };
    let Some(nodes) = dom_mutations::convert_parent_inputs(scope, h, &nodes, "replaceChildren")
    else {
        return;
    };
    let _current_owner = DomScope::for_object(scope, args.this());
    let h = handle_of(scope, args.this()).expect("retained destination");
    let removed = with_tree(|tree| tree.children(h)).unwrap_or_default();
    dom_mutations::replace_inputs(scope, h, &nodes, &removed);
}
fn el_insert_adjacent_element<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue,
) {
    let _dom = DomScope::for_object(scope, args.this());
    let Some(target) = receiver_handle(scope, &args, &[1]) else {
        return;
    };
    if !require_arguments(scope, &args, 2) {
        return;
    }
    let Some(position) = dom_string(scope, args.get(0)) else {
        return;
    };
    let Some(element) = dom_mutations::incoming_node(scope, &args, 1) else {
        return;
    };
    let kind = {
        let _source = DomScope::for_object(scope, element);
        handle_of(scope, element).and_then(|node| with_tree(|tree| tree.node_type_id(node)))
    };
    if kind != Some(1) {
        let text = v8::String::new(scope, "The argument must be an Element").unwrap();
        let error = v8::Exception::type_error(scope, text);
        scope.throw_exception(error);
        return;
    }
    let position = position.to_ascii_lowercase();
    if !matches!(
        position.as_str(),
        "beforebegin" | "afterend" | "afterbegin" | "beforeend"
    ) {
        throw_dom_error(scope, "SyntaxError", "Invalid adjacent insertion position");
        return;
    }
    let location = with_tree(|tree| match position.as_str() {
        "beforebegin" => tree.parent(target).map(|parent| (parent, Some(target))),
        "afterend" => tree
            .parent(target)
            .map(|parent| (parent, tree.next_sibling(target))),
        "afterbegin" => Some((target, tree.first_child(target))),
        _ => Some((target, None)),
    })
    .flatten();
    let Some((parent, reference)) = location else {
        rv.set(v8::null(scope).into());
        return;
    };
    if dom_mutations::insert_inputs(
        scope,
        parent,
        &[dom_mutations::Incoming::Node(element)],
        reference,
        &[],
    ) {
        rv.set(args.get(1));
    }
}
fn el_insert_adjacent_html<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    _rv: v8::ReturnValue,
) {
    let _dom = DomScope::for_object(scope, args.this());
    let Some(target) = receiver_handle(scope, &args, &[1]) else {
        return;
    };
    if !require_arguments(scope, &args, 2) {
        return;
    }
    let Some(position) = dom_string(scope, args.get(0)) else {
        return;
    };
    let Some(html) = trusted_types::units(
        scope,
        args.this(),
        args.get(1),
        "TrustedHTML",
        "Element insertAdjacentHTML",
        "Failed to execute 'insertAdjacentHTML' on 'Element': ",
        false,
    ) else {
        return;
    };
    let position = position.to_ascii_lowercase();
    if !matches!(
        position.as_str(),
        "beforebegin" | "afterend" | "afterbegin" | "beforeend"
    ) {
        throw_dom_error(scope, "SyntaxError", "Invalid adjacent insertion position");
        return;
    }
    if matches!(position.as_str(), "beforebegin" | "afterend")
        && with_tree(|tree| {
            tree.parent(target)
                .is_none_or(|parent| tree.node_type_id(parent) == 9)
        })
        .unwrap_or(true)
    {
        throw_dom_error(
            scope,
            "NoModificationAllowedError",
            "No element parent is available for HTML insertion",
        );
        return;
    }
    let location = with_tree(|tree| {
        let parent = match position.as_str() {
            "beforebegin" | "afterend" => tree.parent(target)?,
            _ => target,
        };
        let children = tree.children(parent);
        let index = match position.as_str() {
            "beforebegin" => children.iter().position(|&node| node == target)?,
            "afterend" => children.iter().position(|&node| node == target)? + 1,
            "afterbegin" => 0,
            _ => children.len(),
        };
        Some((parent, index, children.len()))
    })
    .flatten();
    // These nodes are freshly parsed, so they cannot contain an existing ancestor.
    let mark = custom_elements::event_mark(scope);
    with_tree_mut(|tree| tree.insert_adjacent_html_utf16(target, &position, &html));
    if let Some((parent, _, _)) = location {
        let object = wrap(scope, parent);
        template_contents::realize(scope, object);
    }
    let mut parsed = Vec::new();
    if let Some((parent, index, previous_count)) = location {
        let count = with_tree(|tree| tree.children(parent).len()).unwrap_or(previous_count);
        let added = count.saturating_sub(previous_count);
        for child in with_tree(|tree| {
            tree.children(parent)
                .into_iter()
                .skip(index)
                .take(added)
                .collect::<Vec<_>>()
        })
        .unwrap_or_default()
        {
            let object = wrap(scope, child);
            template_contents::mark_parsed(scope, object, true);
            parsed.push(object);
        }
        range_live::inserting(scope, parent, index, added);
    }
    custom_elements::parser_inserted(scope, args.this(), &parsed, mark, None);
}
fn el_toggle_attribute<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue,
) {
    let _dom = DomScope::for_object(scope, args.this());
    if receiver_handle(scope, &args, &[1]).is_none() {
        return;
    }
    if !require_arguments(scope, &args, 1) {
        return;
    }
    let Some(mut units) = dom_units(scope, args.get(0)) else {
        return;
    };
    if !valid_attribute_name(scope, &units) {
        return;
    }
    // Name coercion can adopt the receiver into another document.
    drop(_dom);
    let _dom = DomScope::for_object(scope, args.this());
    let Some(h) = receiver_handle(scope, &args, &[1]) else {
        return;
    };
    let html_element = with_tree(|tree| tree.namespace_id(h) == 0).unwrap_or(false);
    let fold_name = html_element
        && with_tree(Tree::root).is_some_and(|root| {
            let document = wrap(scope, root);
            !dom_implementation::is_xml_document(scope, document)
        });
    if fold_name {
        lower_ascii_units(&mut units);
    }
    let name = String::from_utf16_lossy(&units);
    let force = if args.length() > 1 && !args.get(1).is_undefined() {
        Some(args.get(1).boolean_value(scope))
    } else {
        None
    };
    let previous = with_tree(|t| t.get_attribute_units(h, &units).is_some()).unwrap_or(false);
    if name == "popover" && previous && force != Some(true) {
        html_popover::attribute_change(scope, h, None);
    }
    let present = with_tree_mut(|t| {
        let present = t.get_attribute_units(h, &units).is_some();
        let want = force.unwrap_or(!present);
        if want && !present {
            t.set_attribute_units(h, &units, &[]);
        } else if !want && present {
            t.remove_attribute_units(h, &units);
        }
        want
    })
    .unwrap_or(false);
    if previous != present {
        element_relations::attribute_changed(scope, args.this(), &name);
    }
    rv.set(v8::Boolean::new(scope, present).into());
}
fn dom_string<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    value: v8::Local<'s, v8::Value>,
) -> Option<String> {
    if value.is_symbol() {
        let message = v8::String::new(scope, "Cannot convert a Symbol to a string").unwrap();
        let error = v8::Exception::type_error(scope, message);
        scope.throw_exception(error);
        return None;
    }
    value
        .to_string(scope)
        .map(|value| value.to_rust_string_lossy(scope))
}
fn namespace_units_argument<'s, 'i>(
    scope: &mut v8::PinScope<'s, 'i>,
    args: &v8::FunctionCallbackArguments<'s>,
) -> Option<Option<Vec<u16>>> {
    let value = args.get(0);
    if value.is_null_or_undefined() {
        return Some(None);
    }
    dom_units(scope, value).map(|value| (!value.is_empty()).then_some(value))
}
fn lower_ascii_units(units: &mut [u16]) {
    for unit in units {
        if (65..=90).contains(unit) {
            *unit += 32;
        }
    }
}
fn require_arguments(
    scope: &mut v8::PinScope,
    args: &v8::FunctionCallbackArguments,
    count: i32,
) -> bool {
    if args.length() >= count {
        return true;
    }
    let message = v8::String::new(scope, "Not enough arguments").unwrap();
    let error = v8::Exception::type_error(scope, message);
    scope.throw_exception(error);
    false
}
/// https://dom.spec.whatwg.org/#validate-and-extract: the qualified name is strictly split on
/// ':' — the prefix is the first part and the local name the second, so Chrome 156 creates
/// `a:b:c` as prefix `a`, local name `b` (turbo-dom#44). Returns the effective qualified
/// name (`prefix:local`) when it differs from `qualified`.
fn validate_namespace_name(
    namespace: Option<&str>,
    qualified: &str,
    attribute: bool,
) -> Result<Option<String>, &'static str> {
    let mut parts = qualified.split(':');
    let first = parts.next().unwrap_or_default();
    let (prefix, local) = match parts.next() {
        Some(local) => (Some(first), local),
        None => (None, qualified),
    };
    let effective = parts
        .next()
        .is_some()
        .then(|| format!("{}:{local}", prefix.unwrap_or_default()));
    let qualified = effective.as_deref().unwrap_or(qualified);
    let forbidden = |value: &str, attribute: bool| {
        value.chars().any(|c| {
            matches!(c, '\0' | '\t' | '\n' | '\x0C' | '\r' | ' ' | '/' | '>')
                || attribute && c == '='
        })
    };
    validate_name_characters(prefix, local, attribute, forbidden)?;
    validate_namespace_binding(namespace, qualified, prefix)?;
    Ok(effective)
}

fn validate_name_characters(
    prefix: Option<&str>,
    local: &str,
    attribute: bool,
    forbidden: impl Fn(&str, bool) -> bool,
) -> Result<(), &'static str> {
    if prefix.is_some_and(|prefix| prefix.is_empty() || forbidden(prefix, false))
        || local.is_empty()
        || forbidden(local, attribute)
    {
        return Err("InvalidCharacterError");
    }
    if !attribute {
        // invariant: value produced by engine code, never page input
        let first = local.chars().next().unwrap();
        if !first.is_ascii_alphabetic()
            && (!(first == '_' || first == ':' || !first.is_ascii())
                || local.chars().skip(1).any(|c| {
                    c.is_ascii()
                        && !c.is_ascii_alphanumeric()
                        && !matches!(c, '-' | '.' | ':' | '_')
                }))
        {
            return Err("InvalidCharacterError");
        }
    }
    Ok(())
}

fn validate_namespace_binding(
    namespace: Option<&str>,
    qualified: &str,
    prefix: Option<&str>,
) -> Result<(), &'static str> {
    if prefix.is_some() && namespace.is_none()
        || prefix == Some("xml") && namespace != Some("http://www.w3.org/XML/1998/namespace")
        || (qualified == "xmlns" || prefix == Some("xmlns"))
            && namespace != Some("http://www.w3.org/2000/xmlns/")
        || namespace == Some("http://www.w3.org/2000/xmlns/")
            && qualified != "xmlns"
            && prefix != Some("xmlns")
    {
        return Err("NamespaceError");
    }
    Ok(())
}
fn el_get_attribute_ns<'s, 'i>(
    scope: &mut v8::PinScope<'s, 'i>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue,
) {
    let _dom = DomScope::for_object(scope, args.this());
    let Some(node) = receiver_handle(scope, &args, &[1]) else {
        return;
    };
    if !require_arguments(scope, &args, 2) {
        return;
    }
    let Some(namespace) = namespace_units_argument(scope, &args) else {
        return;
    };
    let Some(local) = dom_units(scope, args.get(1)) else {
        return;
    };
    match with_tree(|tree| tree.get_attribute_ns_units(node, namespace.as_deref(), &local))
        .flatten()
    {
        Some(value) => rv.set(unit_string(scope, &value).into()),
        None => rv.set(v8::null(scope).into()),
    }
}
fn el_has_attribute_ns<'s, 'i>(
    scope: &mut v8::PinScope<'s, 'i>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue,
) {
    let _dom = DomScope::for_object(scope, args.this());
    let Some(node) = receiver_handle(scope, &args, &[1]) else {
        return;
    };
    if !require_arguments(scope, &args, 2) {
        return;
    }
    let Some(namespace) = namespace_units_argument(scope, &args) else {
        return;
    };
    let Some(local) = dom_units(scope, args.get(1)) else {
        return;
    };
    rv.set_bool(
        with_tree(|tree| {
            tree.get_attribute_ns_units(node, namespace.as_deref(), &local)
                .is_some()
        })
        .unwrap_or(false),
    );
}
fn el_set_attribute_ns<'s, 'i>(
    scope: &mut v8::PinScope<'s, 'i>,
    args: v8::FunctionCallbackArguments<'s>,
    _rv: v8::ReturnValue,
) {
    let _dom = DomScope::for_object(scope, args.this());
    let Some(node) = receiver_handle(scope, &args, &[1]) else {
        return;
    };
    if !require_arguments(scope, &args, 3) {
        return;
    }
    let Some(namespace) = namespace_units_argument(scope, &args) else {
        return;
    };
    let Some(qualified) = dom_units(scope, args.get(1)) else {
        return;
    };
    let Some(units) = trusted_types::attribute_units(
        scope,
        args.this(),
        args.get(2),
        &String::from_utf16_lossy(&qualified),
        namespace
            .as_deref()
            .map(String::from_utf16_lossy)
            .as_deref(),
        "setAttributeNS",
    ) else {
        return;
    };
    let value = String::from_utf16_lossy(&units);
    let qualified = match validate_namespace_name(
        namespace
            .as_deref()
            .map(String::from_utf16_lossy)
            .as_deref(),
        &String::from_utf16_lossy(&qualified),
        true,
    ) {
        Ok(effective) => effective.map_or(qualified, |name| name.encode_utf16().collect()),
        Err(error) => {
            throw_dom_error(scope, error, "Invalid namespace or qualified name");
            return;
        }
    };
    if namespace.is_none() && qualified == "popover".encode_utf16().collect::<Vec<_>>() {
        html_popover::attribute_change(scope, node, Some(&value));
    }
    with_tree_mut(|tree| {
        tree.set_attribute_ns_units(node, namespace.as_deref(), &qualified, &units)
    });
    let qualified = String::from_utf16_lossy(&qualified);
    if namespace.is_none() {
        event_handlers::changed(scope, node, &qualified);
        element_relations::attribute_changed(scope, args.this(), &qualified);
    }
    if namespace.is_none() && qualified == "style" {
        css_policy::attribute_changed(scope, node);
    }
    if namespace.is_none() && qualified == "nonce" {
        update_node_nonce_units(scope, args.this(), &units);
    }
}
fn el_remove_attribute_ns<'s, 'i>(
    scope: &mut v8::PinScope<'s, 'i>,
    args: v8::FunctionCallbackArguments<'s>,
    _rv: v8::ReturnValue,
) {
    let _dom = DomScope::for_object(scope, args.this());
    let Some(node) = receiver_handle(scope, &args, &[1]) else {
        return;
    };
    if !require_arguments(scope, &args, 2) {
        return;
    }
    let Some(namespace) = namespace_units_argument(scope, &args) else {
        return;
    };
    let Some(local) = dom_units(scope, args.get(1)) else {
        return;
    };
    if namespace.is_none() && local == "popover".encode_utf16().collect::<Vec<_>>() {
        html_popover::attribute_change(scope, node, None);
    }
    let existed = with_tree(|tree| {
        tree.get_attribute_ns_units(node, namespace.as_deref(), &local)
            .is_some()
    })
    .unwrap_or(false);
    with_tree_mut(|tree| tree.remove_attribute_ns_units(node, namespace.as_deref(), &local));
    let local = String::from_utf16_lossy(&local);
    if namespace.is_none() {
        event_handlers::changed(scope, node, &local);
        if existed {
            element_relations::attribute_changed(scope, args.this(), &local);
        }
    }
    if namespace.is_none() && local == "style" {
        css_policy::attribute_changed(scope, node);
    }
    if namespace.is_none() && local == "nonce" {
        update_node_nonce(scope, args.this(), "");
    }
}

fn el_insert_before<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue,
) {
    let _dom = DomScope::for_object(scope, args.this());
    let Some(parent) = receiver_handle(scope, &args, &[]) else {
        return;
    };
    if !require_arguments(scope, &args, 2) {
        return;
    }
    let Some(child) = dom_mutations::incoming_node(scope, &args, 0) else {
        return;
    };
    let reference = if args.get(1).is_null_or_undefined() {
        None
    } else {
        let Some(reference) =
            dom_mutations::insertion_reference_argument(scope, &args, 1, parent, child)
        else {
            return;
        };
        Some(reference)
    };
    if dom_mutations::insert_inputs_node_named(
        scope,
        parent,
        &[dom_mutations::Incoming::Node(child)],
        reference,
        &[],
        "insertBefore",
    ) {
        rv.set(args.get(0));
    }
}

fn el_set_attribute<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    _rv: v8::ReturnValue,
) {
    let _dom = DomScope::for_object(scope, args.this());
    let Some(h) = receiver_handle(scope, &args, &[1]) else {
        return;
    };
    if !require_arguments(scope, &args, 2) {
        return;
    }
    let Some(mut name) = dom_units(scope, args.get(0)) else {
        return;
    };
    if !valid_attribute_name(scope, &name) {
        return;
    }
    let units_input = args.get(1);
    // HTML setAttribute lowercases the qualified name (React calls setAttribute('colSpan', …); jsdom
    // stores 'colspan'). Lowercase for HTML-namespace elements only (ns 0); SVG (ns 1) keeps camelCase
    // attrs like viewBox.
    let is_html = with_tree(|t| t.namespace_id(h) == 0).unwrap_or(true);
    if is_html {
        lower_ascii_units(&mut name);
    }
    let key = String::from_utf16_lossy(&name);
    let Some(units) =
        trusted_types::attribute_units(scope, args.this(), units_input, &key, None, "setAttribute")
    else {
        return;
    };
    let value = String::from_utf16_lossy(&units);
    if key == "popover" {
        html_popover::attribute_change(scope, h, Some(&value));
    }
    with_tree_mut(|t| t.set_attribute_units(h, &name, &units));
    event_handlers::changed(scope, h, &key);
    if image_data::qualified_dimension_mutation(h, &name) {
        element_relations::attribute_changed(scope, args.this(), &key);
    }
    if key == "style" {
        css_policy::attribute_changed(scope, h);
    }
    if key == "nonce" {
        DOM.with(|dom| {
            dom.borrow_mut()
                .as_mut()
                // invariant: natives run under the DomScope of an installed DOM
                .unwrap()
                .nonces
                .insert(h, units.clone());
        });
    }
    if key == "type" {
        maybe_strip_value_tracker(scope, args.this(), &value);
    }
}

/// When an `<input>` becomes a checkbox/radio (React sets `type` via setAttribute after
/// createElement), strip the value-change tracker: those inputs track `checked`, not `value`,
/// so a value-tracker would mis-detect changes and break onChange.
fn maybe_strip_value_tracker(scope: &mut v8::PinScope, this: v8::Local<v8::Object>, value: &str) {
    let v = value.to_ascii_lowercase();
    if v != "checkbox" && v != "radio" {
        return;
    }
    for k in ["value", "_valueTracker"] {
        if let Some(key) = v8::String::new(scope, k) {
            if this.has_own_property(scope, key.into()).unwrap_or(false) {
                this.delete(scope, key.into());
            }
        }
    }
}

// DOM qualified-name folding requires both HTML namespace and HTML document.
fn folds_html_attribute_names(scope: &mut v8::PinScope, h: Handle) -> bool {
    with_tree(|tree| tree.namespace_id(h) == 0).unwrap_or(false)
        && with_tree(Tree::root).is_some_and(|root| {
            let document = wrap(scope, root);
            !dom_implementation::is_xml_document(scope, document)
        })
}

fn el_get_attribute<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue,
) {
    let mut _dom = DomScope::for_object(scope, args.this());
    let Some(mut h) = receiver_handle(scope, &args, &[1]) else {
        return;
    };
    if !require_arguments(scope, &args, 1) {
        return;
    }
    let may_reenter = !args.get(0).is_string();
    let Some(mut name) = dom_units(scope, args.get(0)) else {
        return;
    };
    // Non-string coercion can adopt the receiver into another document.
    if may_reenter {
        drop(_dom);
        _dom = DomScope::for_object(scope, args.this());
        let Some(current) = receiver_handle(scope, &args, &[1]) else {
            return;
        };
        h = current;
    }
    let fold_name = name.iter().any(|unit| (0x41..=0x5a).contains(unit))
        && folds_html_attribute_names(scope, h);
    let val = with_tree(|t| {
        if fold_name {
            lower_ascii_units(&mut name);
        }
        t.get_attribute_units(h, &name)
    })
    .flatten();
    match val {
        Some(s) => rv.set(unit_string(scope, &s).into()),
        None => rv.set(v8::null(scope).into()),
    }
}

fn attr_type_error(scope: &mut v8::PinScope, message: &str) {
    // invariant: engine-built name, far below V8's string length limit
    let message = v8::String::new(scope, message).unwrap();
    let error = v8::Exception::type_error(scope, message);
    scope.throw_exception(error);
}
fn el_get_attribute_node<'s, 'i>(
    scope: &mut v8::PinScope<'s, 'i>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue,
) {
    let mut _dom = DomScope::for_object(scope, args.this());
    let Some(mut owner) = receiver_handle(scope, &args, &[1]) else {
        return;
    };
    if !require_arguments(scope, &args, 1) {
        return;
    }
    let may_reenter = !args.get(0).is_string();
    let Some(mut name) = dom_units(scope, args.get(0)) else {
        return;
    };
    // Non-string coercion can adopt the receiver into another document.
    if may_reenter {
        drop(_dom);
        _dom = DomScope::for_object(scope, args.this());
        let Some(current) = receiver_handle(scope, &args, &[1]) else {
            return;
        };
        owner = current;
    }
    let fold_name = name.iter().any(|unit| (0x41..=0x5a).contains(unit))
        && folds_html_attribute_names(scope, owner);
    if fold_name {
        lower_ascii_units(&mut name);
    }
    let data = with_tree(|tree| tree.attribute_by_qualified_units(owner, &name)).flatten();
    let node = data.and_then(|data| {
        with_tree_mut(|tree| {
            tree.attribute_node_units(owner, data.namespace.as_deref(), &data.local_name)
        })
        .flatten()
    });
    rv.set(wrap_opt(scope, node));
}
fn el_get_attribute_node_ns<'s, 'i>(
    scope: &mut v8::PinScope<'s, 'i>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue,
) {
    let _dom = DomScope::for_object(scope, args.this());
    let Some(owner) = receiver_handle(scope, &args, &[1]) else {
        return;
    };
    if !require_arguments(scope, &args, 2) {
        return;
    }
    let Some(namespace) = namespace_units_argument(scope, &args) else {
        return;
    };
    let Some(local) = dom_units(scope, args.get(1)) else {
        return;
    };
    let node = with_tree_mut(|tree| tree.attribute_node_units(owner, namespace.as_deref(), &local))
        .flatten();
    rv.set(wrap_opt(scope, node));
}
fn el_set_attribute_node<'s, 'i>(
    scope: &mut v8::PinScope<'s, 'i>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue,
) {
    let _dom = DomScope::for_object(scope, args.this());
    let Some(owner) = receiver_handle(scope, &args, &[1]) else {
        return;
    };
    if !require_arguments(scope, &args, 1) {
        return;
    }
    let Ok(attribute) = v8::Local::<v8::Object>::try_from(args.get(0)) else {
        attr_type_error(scope, "An Attr node is required");
        return;
    };
    let target_id = dom_id_of(scope, args.this());
    let source_id = dom_id_of(scope, attribute);
    let valid = {
        let _source = DomScope::for_object(scope, attribute);
        handle_of(scope, attribute).and_then(|node| {
            with_tree(|tree| (tree.node_type_id(node), tree.attribute_owner(node)))
        })
    };
    let Some((2, attached)) = valid else {
        attr_type_error(scope, "An Attr node is required");
        return;
    };
    if attached.is_some_and(|current| source_id != target_id || current != owner) {
        throw_dom_error(
            scope,
            "InUseAttributeError",
            "The attribute already belongs to an element",
        );
        return;
    }
    let attribute = if source_id != target_id {
        match document_basics::adopt(scope, args.this(), attribute) {
            Ok(attribute) => attribute,
            Err(error) => {
                throw_dom_error(scope, error, "The attribute could not be adopted");
                return;
            }
        }
    } else {
        attribute
    };
    let Some(node) = handle_of(scope, attribute) else {
        return;
    };
    if let Some(value) = with_tree(|tree| {
        tree.attribute_data(node)
            .filter(|data| data.namespace.is_none() && data.local_name == "popover")
            .map(|data| data.value.clone())
    })
    .flatten()
    {
        html_popover::attribute_change(scope, owner, Some(&value));
    }
    match with_tree_mut(|tree| tree.set_attribute_node(owner, node)) {
        Some(Ok(replaced)) => {
            sync_attr_nonce(scope, args.this(), node);
            if let Some(name) = with_tree(|tree| {
                tree.attribute_data(node)
                    .filter(|data| data.namespace.is_none())
                    .map(|data| data.local_name.clone())
            })
            .flatten()
            {
                element_relations::attribute_changed(scope, args.this(), &name);
            }
            if with_tree(|tree| {
                tree.attribute_data(node)
                    .is_some_and(|data| data.namespace.is_none() && data.local_name == "style")
            })
            .unwrap_or(false)
            {
                css_policy::attribute_changed(scope, owner);
            }
            rv.set(wrap_opt(scope, replaced));
        }
        Some(Err(error)) => throw_dom_error(scope, error, "The attribute could not be attached"),
        None => {}
    }
}
fn el_remove_attribute_node<'s, 'i>(
    scope: &mut v8::PinScope<'s, 'i>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue,
) {
    let _dom = DomScope::for_object(scope, args.this());
    let Some(owner) = receiver_handle(scope, &args, &[1]) else {
        return;
    };
    if !require_arguments(scope, &args, 1) {
        return;
    }
    let Ok(attribute) = v8::Local::<v8::Object>::try_from(args.get(0)) else {
        attr_type_error(scope, "An Attr node is required");
        return;
    };
    let node = {
        let _source = DomScope::for_object(scope, attribute);
        handle_of(scope, attribute)
            .filter(|&node| with_tree(|tree| tree.node_type_id(node)) == Some(2))
    };
    let Some(node) = node else {
        attr_type_error(scope, "An Attr node is required");
        return;
    };
    if dom_id_of(scope, attribute) != dom_id_of(scope, args.this()) {
        throw_dom_error(
            scope,
            "NotFoundError",
            "The attribute does not belong to this element",
        );
        return;
    }
    if with_tree(|tree| tree.attribute_owner(node) != Some(owner)).unwrap_or(true) {
        throw_dom_error(
            scope,
            "NotFoundError",
            "The attribute does not belong to this element",
        );
        return;
    }
    html_popover::attribute_node_change(scope, node, None);
    let aria_name = with_tree(|tree| {
        tree.attribute_data(node)
            .filter(|data| data.namespace.is_none())
            .map(|data| data.local_name.clone())
    })
    .flatten();
    let nonce = with_tree(|tree| {
        tree.attribute_data(node)
            .is_some_and(|data| data.namespace.is_none() && data.local_name == "nonce")
    })
    .unwrap_or(false);
    let style = with_tree(|tree| {
        tree.attribute_data(node)
            .is_some_and(|data| data.namespace.is_none() && data.local_name == "style")
    })
    .unwrap_or(false);
    match with_tree_mut(|tree| tree.remove_attribute_node(owner, node)) {
        Some(Ok(_)) => {
            if let Some(name) = &aria_name {
                element_relations::attribute_changed(scope, args.this(), name);
            }
            if style {
                css_policy::attribute_changed(scope, owner);
            }
            if nonce {
                update_node_nonce(scope, args.this(), "");
            }
            rv.set(attribute.into());
        }
        Some(Err(error)) => throw_dom_error(
            scope,
            error,
            "The attribute does not belong to this element",
        ),
        None => {}
    }
}
fn sync_attr_nonce(scope: &mut v8::PinScope, owner: v8::Local<v8::Object>, attribute: Handle) {
    if let Some(value) = with_tree(|tree| {
        tree.attribute_data(attribute)
            .filter(|data| data.namespace.is_none() && data.local_name == "nonce")
            .map(|_| tree.node_value_utf16(attribute).unwrap_or_default())
    })
    .flatten()
    {
        update_node_nonce_units(scope, owner, &value);
    }
}
/// https://dom.spec.whatwg.org/#valid-attribute-local-name: non-empty, without ASCII
/// whitespace, NULL, '/', '=' or '>'. Throws InvalidCharacterError otherwise.
fn valid_attribute_name(scope: &mut v8::PinScope, name: &[u16]) -> bool {
    if !name.is_empty()
        && !name
            .iter()
            .any(|c| matches!(c, 0 | 9 | 10 | 12 | 13 | 32 | 47 | 61 | 62))
    {
        return true;
    }
    throw_dom_error(scope, "InvalidCharacterError", "Invalid attribute name");
    false
}
fn doc_create_attribute<'s, 'i>(
    scope: &mut v8::PinScope<'s, 'i>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue,
) {
    let _dom = DomScope::for_object(scope, args.this());
    if receiver_handle(scope, &args, &[9]).is_none() || !require_arguments(scope, &args, 1) {
        return;
    }
    let Some(mut name) = dom_units(scope, args.get(0)) else {
        return;
    };
    if !valid_attribute_name(scope, &name) {
        return;
    }
    if !dom_implementation::is_xml_document(scope, args.this()) {
        lower_ascii_units(&mut name);
    }
    if let Some(node) = with_tree_new_node(|tree| tree.create_attribute_units(None, &name, &[])) {
        let object = wrap(scope, node);
        rv.set(object.into());
    }
}
fn doc_create_attribute_ns<'s, 'i>(
    scope: &mut v8::PinScope<'s, 'i>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue,
) {
    let _dom = DomScope::for_object(scope, args.this());
    if receiver_handle(scope, &args, &[9]).is_none() || !require_arguments(scope, &args, 2) {
        return;
    }
    let Some(namespace) = namespace_units_argument(scope, &args) else {
        return;
    };
    let Some(name) = dom_units(scope, args.get(1)) else {
        return;
    };
    let name = match validate_namespace_name(
        namespace
            .as_deref()
            .map(String::from_utf16_lossy)
            .as_deref(),
        &String::from_utf16_lossy(&name),
        true,
    ) {
        Ok(effective) => effective.map_or(name, |name| name.encode_utf16().collect()),
        Err(error) => {
            throw_dom_error(scope, error, "Invalid namespace or qualified name");
            return;
        }
    };
    if let Some(node) =
        with_tree_new_node(|tree| tree.create_attribute_units(namespace.as_deref(), &name, &[]))
    {
        let object = wrap(scope, node);
        rv.set(object.into());
    }
}
fn get_attr_owner(
    scope: &mut v8::PinScope,
    _name: v8::Local<v8::Name>,
    args: v8::PropertyCallbackArguments,
    mut rv: v8::ReturnValue<v8::Value>,
) {
    let _dom = DomScope::for_object(scope, args.holder());
    let owner = handle_of(scope, args.holder())
        .and_then(|node| with_tree(|tree| tree.attribute_owner(node)).flatten());
    rv.set(wrap_opt(scope, owner));
}
fn get_attr_specified(
    _scope: &mut v8::PinScope,
    _name: v8::Local<v8::Name>,
    _args: v8::PropertyCallbackArguments,
    mut rv: v8::ReturnValue<v8::Value>,
) {
    rv.set_bool(true);
}
fn set_attr_value<'s, 'i, T>(
    scope: &mut v8::PinScope<'s, 'i>,
    _name: v8::Local<'s, v8::Name>,
    value: v8::Local<'s, v8::Value>,
    args: v8::PropertyCallbackArguments<'s>,
    _rv: v8::ReturnValue<T>,
) {
    let (_dom, node) = enter_holder(scope, &args);
    let Some(value) = dom_units(scope, value) else {
        return;
    };
    html_popover::attribute_node_change(scope, node, Some(&String::from_utf16_lossy(&value)));
    with_tree_mut(|tree| tree.set_attribute_value_utf16(node, &value));
    if let Some(owner) = with_tree(|tree| tree.attribute_owner(node)).flatten() {
        let owner = wrap(scope, owner);
        sync_attr_nonce(scope, owner, node);
        if let Some(name) = with_tree(|tree| {
            tree.attribute_data(node)
                .filter(|data| data.namespace.is_none())
                .map(|data| data.local_name.clone())
        })
        .flatten()
        {
            element_relations::attribute_changed(scope, owner, &name);
        }
        if with_tree(|tree| {
            tree.attribute_data(node)
                .is_some_and(|data| data.namespace.is_none() && data.local_name == "style")
        })
        .unwrap_or(false)
        {
            // invariant: receiver already brand-checked
            let handle = handle_of(scope, owner).unwrap();
            css_policy::attribute_changed(scope, handle);
        }
    }
}

fn el_has_attribute<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue,
) {
    let mut _dom = DomScope::for_object(scope, args.this());
    let Some(mut h) = receiver_handle(scope, &args, &[1]) else {
        return;
    };
    if !require_arguments(scope, &args, 1) {
        return;
    }
    let may_reenter = !args.get(0).is_string();
    let Some(mut name) = dom_units(scope, args.get(0)) else {
        return;
    };
    // Non-string coercion can adopt the receiver into another document.
    if may_reenter {
        drop(_dom);
        _dom = DomScope::for_object(scope, args.this());
        let Some(current) = receiver_handle(scope, &args, &[1]) else {
            return;
        };
        h = current;
    }
    let fold_name = name.iter().any(|unit| (0x41..=0x5a).contains(unit))
        && folds_html_attribute_names(scope, h);
    let has = with_tree(|t| {
        if fold_name {
            lower_ascii_units(&mut name);
        }
        t.get_attribute_units(h, &name).is_some()
    })
    .unwrap_or(false);
    rv.set_bool(has);
}

fn fast_has_attribute(
    receiver: v8::Local<v8::Object>,
    name: *const v8::fast_api::FastApiOneByteString,
    options: &v8::fast_api::FastApiCallbackOptions,
) -> bool {
    #[cfg(feature = "native-entry-profile")]
    crate::native_entry_profile::record(|| "fast:Element.hasAttribute".to_owned());
    #[cfg(test)]
    FAST_HAS_ATTRIBUTE_CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    // Copy before the lifecycle opens handles or reenters JS: the borrowed
    // one-byte string storage must not survive a moving GC.
    // SAFETY: V8 supplies a live string for this matched overload.
    let input = unsafe { &*name }.as_bytes();
    let mut short = [0u8; 64];
    let long;
    let bytes = if input.len() <= short.len() {
        short[..input.len()].copy_from_slice(input);
        &short[..input.len()]
    } else {
        long = input.to_vec();
        &long
    };
    fast_dom_value(
        receiver,
        options,
        "fast_has_attribute",
        false,
        |scope, receiver| {
            let _dom = DomScope::for_object(scope, receiver);
            let Some(h) = receiver_handle_object(scope, receiver, &[1]) else {
                return false;
            };
            // The copied bytes are Latin-1 code units, not UTF-8. No document
            // lookup is needed when ASCII folding cannot change the name.
            let fold_name =
                bytes.iter().any(u8::is_ascii_uppercase) && folds_html_attribute_names(scope, h);
            with_tree(|tree| {
                if bytes.is_ascii() {
                    if fold_name {
                        let mut lower = [0u8; 64];
                        if bytes.len() <= lower.len() {
                            for (output, input) in lower.iter_mut().zip(bytes) {
                                *output = input.to_ascii_lowercase();
                            }
                            // SAFETY: ASCII bytes remain ASCII after lowercase folding.
                            let name = std::str::from_utf8(&lower[..bytes.len()]).unwrap();
                            return tree.has_attribute(h, name);
                        }
                    } else {
                        let name = std::str::from_utf8(bytes).unwrap();
                        return tree.has_attribute(h, name);
                    }
                }
                let mut units = bytes
                    .iter()
                    .map(|&byte| u16::from(byte))
                    .collect::<Vec<_>>();
                if fold_name {
                    lower_ascii_units(&mut units);
                }
                tree.get_attribute_units(h, &units).is_some()
            })
            .unwrap_or(false)
        },
    )
}

#[cfg(test)]
static FAST_HAS_ATTRIBUTE_CALLS: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);

fn el_remove_attribute<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    _rv: v8::ReturnValue,
) {
    let _dom = DomScope::for_object(scope, args.this());
    let Some(h) = receiver_handle(scope, &args, &[1]) else {
        return;
    };
    if !require_arguments(scope, &args, 1) {
        return;
    }
    let Some(mut name) = dom_units(scope, args.get(0)) else {
        return;
    };
    if with_tree(|t| t.namespace_id(h) == 0).unwrap_or(false) {
        lower_ascii_units(&mut name);
    }
    let lower = String::from_utf16_lossy(&name);
    if lower == "nonce" {
        DOM.with(|dom| {
            dom.borrow_mut()
                .as_mut()
                // invariant: natives run under the DomScope of an installed DOM
                .unwrap()
                .nonces
                .insert(h, Vec::new());
        });
    }
    if lower == "popover" {
        html_popover::attribute_change(scope, h, None);
    }
    let existed = with_tree(|tree| tree.get_attribute_units(h, &name).is_some()).unwrap_or(false)
        && image_data::qualified_dimension_mutation(h, &name);
    with_tree_mut(|t| {
        t.remove_attribute_units(h, &name);
    });
    event_handlers::changed(scope, h, &lower);
    if existed {
        element_relations::attribute_changed(scope, args.this(), &lower);
    }
    if lower == "style" {
        css_policy::attribute_changed(scope, h);
    }
}

/// What `selector_argument` learns from a selector string alone, independent of the node and
/// the document: memoized per string (a React form re-runs the same few selectors on every
/// render; turbo-dom 0.7.0 perf item 4).
struct SelectorFacts {
    /// Admitted by the stylesheet selector grammar.
    valid: bool,
    /// Contains a `:`. Every node-dependent rewrite (`:popover-open`, `:modal`, `:open`,
    /// `:interest-*`, the form pseudo-classes, `:active-view-transition*`) starts at a colon
    /// delimiter, which an escape cannot produce, so a selector without one is never rewritten.
    pseudo: bool,
    /// Matched through the UTF-16 API (a lone surrogate or an escape).
    unit_path: bool,
    scalar: String,
}

/// The memo's bound: past it the memo starts over, so a page minting unbounded distinct
/// selector strings costs at most this many entries.
const SELECTOR_MEMO_LIMIT: usize = 1024;

/// The longest selector (in UTF-16 units, about 1 KB) the memo keeps: a longer one is parsed
/// on every call, so huge selector strings never pin memory in the memo.
const SELECTOR_MEMO_MAX_UNITS: usize = 512;

/// Start the selector memo over: each install's page gets its own (the memo is per thread).
fn clear_selector_memo() {
    let _ = SELECTOR_MEMO.try_with(|memo| {
        let mut memo = memo.borrow_mut();
        memo[0].clear();
        memo[1].clear();
    });
}

thread_local! {
    static SELECTOR_MEMO: RefCell<[HashMap<Vec<u16>, std::rc::Rc<SelectorFacts>>; 2]> =
        RefCell::new([HashMap::new(), HashMap::new()]);
}

/// Work counters for the deterministic selector perf gate (`perf_gates_tests`).
#[cfg(test)]
#[derive(Default)]
pub(super) struct SelectorWork {
    pub(super) grammar_parses: std::cell::Cell<usize>,
    pub(super) rewrites: std::cell::Cell<usize>,
    /// State-dependent selector transforms run (popover, dialog, interest, form, view
    /// transition, fragment target, focus): each parses the selector.
    pub(super) transforms: std::cell::Cell<usize>,
    /// Object-coercion helper entries; primitive selector arguments bypass this work.
    pub(super) coercion_helpers: std::cell::Cell<usize>,
}
#[cfg(test)]
thread_local! {
    pub(super) static SELECTOR_WORK: SelectorWork = SelectorWork::default();
}

/// Test hook: whether the selector memo holds `units`.
#[cfg(test)]
pub(super) fn selector_memo_contains(units: &[u16]) -> bool {
    SELECTOR_MEMO.with(|memo| {
        memo.borrow()
            .iter()
            .any(|entries| entries.contains_key(units))
    })
}

fn selector_facts(units: &[u16]) -> std::rc::Rc<SelectorFacts> {
    // DOM-DEVIATION:dom-selector-sensitive-flag: Chrome rejects explicit sensitive flags.
    let allow_sensitive =
        with_tree(|tree| tree.uses_standard(DomDecision::DomSelectorSensitiveFlag))
            .unwrap_or(false);
    let policy = usize::from(allow_sensitive);
    if let Some(facts) = SELECTOR_MEMO.with(|memo| memo.borrow()[policy].get(units).cloned()) {
        return facts;
    }
    #[cfg(test)]
    SELECTOR_WORK.with(|work| work.grammar_parses.set(work.grammar_parses.get() + 1));
    let scalar = String::from_utf16_lossy(units);
    // The matcher is lenient; admission uses the same grammar as stylesheets.
    let facts = std::rc::Rc::new(SelectorFacts {
        valid: !scalar.is_empty()
            && css_selector_syntax::selector_list_with_sensitive(&scalar, allow_sensitive)
                .is_some(),
        pseudo: units.contains(&u16::from(b':')),
        unit_path: String::from_utf16(units).is_err() || units.contains(&92),
        scalar,
    });
    if units.len() > SELECTOR_MEMO_MAX_UNITS {
        return facts;
    }
    SELECTOR_MEMO.with(|memo| {
        let mut memo = memo.borrow_mut();
        if memo[0].len() + memo[1].len() >= SELECTOR_MEMO_LIMIT {
            memo[0].clear();
            memo[1].clear();
        }
        memo[policy].insert(units.to_vec(), facts.clone());
    });
    facts
}

/// The selector argument of `operation` (`matches`, `closest`, `querySelector`, ...) on
/// `node`. A SyntaxError names the operation and the interface it runs on, as Chrome's
/// bindings do: `Element`, `Document`, or `DocumentFragment` (also for a ShadowRoot, which
/// inherits the ParentNode members from DocumentFragment). The message is built only when
/// the selector is rejected.
thread_local! {
    /// [`transform_mask`] answers by selector text.
    static TRANSFORM_MASKS: RefCell<HashMap<String, u8>> = RefCell::new(HashMap::new());
}

/// Which state-dependent selector transforms can change (or reject) `selector`: bit 0
/// popover, 1 dialog, 2 interest, 3 form state, 4 view transition, 5 fragment target, 6 focus. A property of the text,
/// kept per selector (the map is dropped past 4096 entries).
fn transform_mask(selector: &str) -> u8 {
    if let Some(mask) = TRANSFORM_MASKS.with(|masks| masks.borrow().get(selector).copied()) {
        return mask;
    }
    let mask = u8::from(html_popover::applies(selector))
        | u8::from(html_dialog::applies(selector)) << 1
        | u8::from(interest_invokers::applies(selector)) << 2
        | u8::from(form_pseudo::applies(selector)) << 3
        | u8::from(view_transitions::applies(selector)) << 4
        | u8::from(fragment_target::applies(selector)) << 5
        | u8::from(focus_selector::applies(selector)) << 6;
    TRANSFORM_MASKS.with(|masks| {
        let mut masks = masks.borrow_mut();
        if masks.len() >= 4096 {
            masks.clear();
        }
        masks.insert(selector.to_owned(), mask);
    });
    mask
}

fn throw_invalid_selector(scope: &mut v8::PinScope, node: Handle, operation: &str, scalar: &str) {
    let interface = match with_tree(|tree| tree.node_type_id(node)) {
        Some(9) => "Document",
        Some(11) => "DocumentFragment",
        _ => "Element",
    };
    let reason = if scalar.is_empty() {
        "The provided selector is empty.".to_owned()
    } else {
        format!("'{scalar}' is not a valid selector.")
    };
    throw_dom_error(
        scope,
        "SyntaxError",
        &format!("Failed to execute '{operation}' on '{interface}': {reason}"),
    );
}

#[path = "selector_projection_attempt.rs"]
mod selector_projection_attempt;
use selector_projection_attempt::{ProjectionOutcome, ProjectionReceipt, ReportedProjectionError};

#[cfg(test)]
fn rewrite_pseudo_selector(
    scope: &mut v8::PinScope,
    node: Handle,
    scalar: &str,
    subject_local: bool,
) -> Option<String> {
    let receipt = ProjectionReceipt::capture()?;
    match rewrite_pseudo_selector_attempt(scope, node, scalar, subject_local, false, receipt) {
        ProjectionOutcome::Complete(value) => Some(value),
        _ => None,
    }
}

fn rewrite_pseudo_selector_attempt(
    scope: &mut v8::PinScope,
    node: Handle,
    scalar: &str,
    subject_local: bool,
    strict: bool,
    receipt: ProjectionReceipt,
) -> ProjectionOutcome {
    v8::tc_scope!(let scope, scope);
    let mut reported_error = ReportedProjectionError::default();
    let value = rewrite_pseudo_selector_stages(
        scope,
        node,
        scalar,
        subject_local,
        strict,
        receipt,
        &mut reported_error,
    );
    if scope.has_caught() || scope.has_terminated() || scope.is_execution_terminating() {
        scope.rethrow();
        return ProjectionOutcome::Unavailable;
    }
    if !receipt.is_current() {
        // Reporting the private hook failure already ran guest code. Replaying that
        // failed call would report it again; stale paths cannot be matched either.
        if let Some(error) = reported_error.take() {
            let error = v8::Local::new(scope, error);
            scope.throw_exception(error);
            scope.rethrow();
            return ProjectionOutcome::Unavailable;
        }
        return ProjectionOutcome::Restart;
    }
    match value {
        Some(value) => ProjectionOutcome::Complete(value),
        None => ProjectionOutcome::Unavailable,
    }
}

fn rewrite_pseudo_selector_stages(
    scope: &mut v8::PinScope,
    node: Handle,
    scalar: &str,
    subject_local: bool,
    strict: bool,
    receipt: ProjectionReceipt,
    reported_error: &mut ReportedProjectionError,
) -> Option<String> {
    let mask = transform_mask(scalar);
    let mut transformed = scalar.to_owned();
    let mut rewritten = false;
    for bit in 0..7u8 {
        if !rewritten && mask & (1 << bit) == 0 {
            continue;
        }
        let next = match bit {
            0 => html_popover::selector(scope, node, &transformed)?,
            1 => html_dialog::selector(scope, node, &transformed)?,
            2 if strict => interest_invokers::selector_strict(scope, node, &transformed)?,
            2 => interest_invokers::selector(scope, node, &transformed, reported_error)?,
            3 if strict => form_pseudo::selector_strict(scope, node, &transformed)?,
            3 => form_pseudo::selector(scope, node, &transformed, subject_local)?,
            4 => view_transitions::selector(scope, node, &transformed)?,
            5 => fragment_target::selector(node, &transformed)?,
            _ => focus_selector::selector(scope, node, &transformed)?,
        };
        receipt.check()?;
        if next != transformed {
            rewritten = true;
            transformed = next;
        }
    }
    Some(transformed)
}

struct SelectorArgument {
    node: Handle,
    // A guest conversion can adopt the receiver into another document. Keep
    // that document active through matching and wrapper creation.
    _owner: Option<DomScope>,
    facts: std::rc::Rc<SelectorFacts>,
    rewritten: Option<String>,
    units: Vec<u16>,
    unit_path: bool,
}

impl SelectorArgument {
    fn text(&self) -> &str {
        self.rewritten.as_deref().unwrap_or(&self.facts.scalar)
    }

    fn original(
        node: Handle,
        owner: Option<DomScope>,
        facts: std::rc::Rc<SelectorFacts>,
        units: Vec<u16>,
    ) -> Self {
        let unit_path = facts.unit_path;
        Self {
            node,
            _owner: owner,
            facts,
            rewritten: None,
            units,
            unit_path,
        }
    }
}

fn selector_interface(node: Handle) -> &'static str {
    match with_tree(|tree| tree.node_type_id(node)) {
        Some(9) => "Document",
        Some(11) => "DocumentFragment",
        _ => "Element",
    }
}

fn selector_noncallable_suffix<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    value: v8::Local<'s, v8::Value>,
    object: v8::Local<'s, v8::Value>,
) -> Option<v8::Local<'s, v8::String>> {
    // V8's PropertyNotFunction formatter uses NoSideEffectsToString for these
    // exact three values. ToDetailString exposes that formatter without reading
    // the selector's guest properties a second time.
    let value = value.to_detail_string(scope)?;
    let key = v8::Symbol::get_to_primitive(scope).to_detail_string(scope)?;
    let object = object.to_detail_string(scope)?;
    let parts = [
        v8::String::new(scope, "'")?,
        value,
        v8::String::new(scope, "' returned for property '")?,
        key,
        v8::String::new(scope, "' of object '")?,
        object,
        v8::String::new(scope, "' is not a function")?,
    ];
    let mut message = parts[0];
    for part in parts.into_iter().skip(1) {
        message = v8::String::concat(scope, message, part)?;
    }
    Some(message)
}

fn selector_diagnostic<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue,
) {
    if let Some(message) = selector_noncallable_suffix(scope, args.get(0), args.get(1)) {
        rv.set(message.into());
    }
}

fn throw_selector_conversion_error(
    scope: &mut v8::PinScope,
    operation: &str,
    interface: &str,
    suffix: v8::Local<v8::String>,
) {
    let prefix = format!("Failed to execute '{operation}' on '{interface}': ");
    let prefix = v8::String::new(scope, &prefix).unwrap();
    if let Some(message) = v8::String::concat(scope, prefix, suffix) {
        let error = v8::Exception::type_error(scope, message);
        scope.throw_exception(error);
    }
}

fn selector_object_primitive<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    object: v8::Local<'s, v8::Object>,
    operation: &str,
    interface: &str,
) -> Option<v8::Local<'s, v8::Value>> {
    #[cfg(test)]
    SELECTOR_WORK.with(|work| work.coercion_helpers.set(work.coercion_helpers.get() + 1));
    let value: v8::Local<v8::Value> = object.into();
    let key = v8::Symbol::get_to_primitive(scope);
    let exotic = object.get(scope, key.into())?;
    if !exotic.is_null_or_undefined() {
        let method = v8::Local::<v8::Object>::try_from(exotic).ok();
        let callable = method.filter(|method| method.is_callable());
        if let Some(method) = callable {
            let hint = v8::String::new(scope, "string")?;
            let primitive = method.call_as_function(scope, value, &[hint.into()])?;
            if !primitive.is_object() {
                return Some(primitive);
            }
        }
        let suffix = if callable.is_none() {
            selector_noncallable_suffix(scope, exotic, value)?
        } else {
            v8::String::new(scope, "Cannot convert object to primitive value")?
        };
        throw_selector_conversion_error(scope, operation, interface, suffix);
        return None;
    }
    for name in ["toString", "valueOf"] {
        let key = v8::String::new(scope, name)?;
        let method = object.get(scope, key.into())?;
        if let Ok(method) = v8::Local::<v8::Object>::try_from(method) {
            if method.is_callable() {
                let primitive = method.call_as_function(scope, value, &[])?;
                if !primitive.is_object() {
                    return Some(primitive);
                }
            }
        }
    }
    let suffix = v8::String::new(scope, "Cannot convert object to primitive value")?;
    throw_selector_conversion_error(scope, operation, interface, suffix);
    None
}

// Rewriting stateful pseudo-classes can call native accessors whose lifecycle
// flush runs guest reactions. An adoption there invalidates both the tree and
// the handle used to build structural selector paths.
const SELECTOR_OWNER_REWRITE_LIMIT: usize = 8;
#[cfg(test)]
thread_local! {
    static SELECTOR_REWRITE_TEST_HOOK: RefCell<Option<v8::Global<v8::Function>>> = const { RefCell::new(None) };
}

fn selector_rewrite_budget_exceeded(scope: &mut v8::PinScope) {
    let message = v8::String::new(scope, "Selector owner rewrite budget exceeded").unwrap();
    let error = v8::Exception::range_error(scope, message);
    scope.throw_exception(error);
}

fn rewrite_selector_with_current_owner(
    scope: &mut v8::PinScope,
    receiver: v8::Local<v8::Object>,
    node: Handle,
    owner: Option<DomScope>,
    scalar: &str,
    subject_local: bool,
) -> Option<(String, Handle, Option<DomScope>)> {
    rewrite_selector_with_current_owner_mode(
        scope,
        receiver,
        node,
        owner,
        scalar,
        subject_local,
        false,
    )
}

fn rewrite_selector_with_current_owner_mode(
    scope: &mut v8::PinScope,
    receiver: v8::Local<v8::Object>,
    mut node: Handle,
    mut owner: Option<DomScope>,
    scalar: &str,
    subject_local: bool,
    strict: bool,
) -> Option<(String, Handle, Option<DomScope>)> {
    for attempt in 0..SELECTOR_OWNER_REWRITE_LIMIT {
        let id = DOM_ID.with(std::cell::Cell::get);
        let receipt = ProjectionReceipt::capture()?;
        let transformed = match rewrite_pseudo_selector_attempt(
            scope,
            node,
            scalar,
            subject_local,
            strict,
            receipt,
        ) {
            ProjectionOutcome::Complete(value) => Some(value),
            ProjectionOutcome::Restart => None,
            ProjectionOutcome::Unavailable => return None,
        };
        #[cfg(test)]
        {
            let hook = SELECTOR_REWRITE_TEST_HOOK.with(|slot| slot.borrow().clone());
            if let Some(hook) = hook {
                let hook = v8::Local::new(scope, hook);
                let receiver = v8::undefined(scope).into();
                hook.call(scope, receiver, &[])?;
            }
        }
        if scope.is_execution_terminating() {
            return None;
        }
        let tag = tagged_owner(scope, receiver);
        let current_id = dom_id_with_owner(scope, receiver, tag);
        let current_node = handle_with_owner(scope, receiver, tag)?;
        if current_id == id && current_node == node && receipt.is_current() {
            if let Some(transformed) = transformed {
                return Some((transformed, node, owner));
            }
        }
        if attempt + 1 == SELECTOR_OWNER_REWRITE_LIMIT {
            selector_rewrite_budget_exceeded(scope);
            return None;
        }
        // Drop the old nested guard before entering the new owner; dropping it
        // afterward would restore its previous document over the new scope.
        drop(owner.take());
        let (next_owner, next_node) = enter_node(scope, receiver);
        node = next_node?;
        owner = Some(next_owner);
    }
    unreachable!()
}

fn selector_argument<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: &v8::FunctionCallbackArguments<'s>,
    node: Handle,
    operation: &str,
) -> Option<SelectorArgument> {
    if args.length() == 0 && operation == "querySelector" {
        let interface = selector_interface(node);
        let message = format!("Failed to execute '{operation}' on '{interface}': 1 argument required, but only 0 present.");
        let message = v8::String::new(scope, &message).unwrap();
        let error = v8::Exception::type_error(scope, message);
        scope.throw_exception(error);
        return None;
    }
    if !require_arguments(scope, args, 1) {
        return None;
    }
    let guest_conversion = args.get(0).is_object();
    let interface_before_conversion = guest_conversion.then(|| selector_interface(node));
    let primitive = if guest_conversion
        && matches!(
            operation,
            "querySelector" | "matches" | "closest" | "webkitMatchesSelector"
        ) {
        let interface = interface_before_conversion.unwrap_or_else(|| selector_interface(node));
        let object =
            v8::Local::<v8::Object>::try_from(args.get(0)).expect("object selector argument");
        selector_object_primitive(scope, object, operation, interface)?
    } else {
        args.get(0)
    };
    if primitive.is_symbol() {
        if matches!(
            operation,
            "matches" | "closest" | "webkitMatchesSelector" | "querySelector"
        ) {
            let interface = interface_before_conversion.unwrap_or_else(|| selector_interface(node));
            let message = format!("Failed to execute '{operation}' on '{interface}': Cannot convert a Symbol value to a string");
            let message = v8::String::new(scope, &message).unwrap();
            let error = v8::Exception::type_error(scope, message);
            scope.throw_exception(error);
            return None;
        }
    }
    let units = dom_units(scope, primitive)?;
    let (node, owner) = if guest_conversion {
        let (owner, node) = enter_node(scope, args.this());
        (node?, Some(owner))
    } else {
        (node, None)
    };
    let facts = selector_facts(&units);
    if !facts.valid {
        throw_invalid_selector(scope, node, operation, &facts.scalar);
        return None;
    }
    if !facts.pseudo {
        return Some(SelectorArgument::original(node, owner, facts, units));
    }
    #[cfg(test)]
    SELECTOR_WORK.with(|work| work.rewrites.set(work.rewrites.get() + 1));
    let scalar = &facts.scalar;
    let subject_local = matches!(operation, "matches" | "webkitMatchesSelector" | "closest");
    let (transformed, node, owner) = rewrite_selector_with_current_owner(
        scope,
        args.this(),
        node,
        owner,
        scalar,
        subject_local,
    )?;
    if transformed == *scalar {
        return Some(SelectorArgument::original(node, owner, facts, units));
    }
    let units: Vec<u16> = transformed.encode_utf16().collect();
    let unit_path = String::from_utf16(&units).is_err() || units.contains(&92);
    Some(SelectorArgument {
        node,
        _owner: owner,
        facts,
        rewritten: Some(transformed),
        units,
        unit_path,
    })
}
/// element-scoped querySelector via NodeRef.
fn query_selector_for<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue,
    kinds: &[u8],
) {
    let _dom = DomScope::for_object(scope, args.this());
    let Some(h) = receiver_handle(scope, &args, kinds) else {
        return;
    };
    let Some(selector) = selector_argument(scope, &args, h, "querySelector") else {
        return;
    };
    let h = selector.node;
    let sel = selector.text();
    let units = selector.units.as_slice();
    let unit_path = selector.unit_path;
    let found = with_tree(|t| {
        if unit_path {
            t.query_selector_all_from_units(h, units).first().copied()
        } else {
            NodeRef::new(t, h).query_selector(sel).map(|n| n.handle())
        }
    })
    .flatten();
    let v = wrap_opt(scope, found);
    rv.set(v);
}

fn el_query_selector<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    rv: v8::ReturnValue,
) {
    query_selector_for(scope, args, rv, &[1]);
}

fn fragment_query_selector<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    rv: v8::ReturnValue,
) {
    query_selector_for(scope, args, rv, &[11]);
}

// ---- innerHTML / outerHTML / children / form props / classList (P3.3 batch) -----------------

fn get_inner_html(
    scope: &mut v8::PinScope,
    _name: v8::Local<v8::Name>,
    args: v8::PropertyCallbackArguments,
    mut rv: v8::ReturnValue<v8::Value>,
) {
    let (_dom, h) = enter_holder(scope, &args);
    if let Some(markup) = xml_documents::markup(scope, h, false) {
        rv.set(unit_string(scope, &markup).into());
        return;
    }
    let node = wrap(scope, h);
    let html = template_contents::serialize(scope, node, false);
    rv.set(unit_string(scope, &html).into());
}
fn set_inner_html<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    _name: v8::Local<'s, v8::Name>,
    value: v8::Local<'s, v8::Value>,
    args: v8::PropertyCallbackArguments<'s>,
    _rv: v8::ReturnValue<()>,
) {
    let (_dom, h) = enter_holder(scope, &args);
    let Some(html) = trusted_types::units(
        scope,
        args.holder(),
        value,
        "TrustedHTML",
        "Element innerHTML",
        "Failed to set the 'innerHTML' property on 'Element': ",
        true,
    ) else {
        return;
    };
    if xml_documents::set_markup(scope, h, h, &html, false) {
        return;
    }
    let node = wrap(scope, h);
    if template_contents::set_html(scope, node, &html) {
        return;
    }
    let children = with_tree_mut(|tree| tree.parse_inner_html_utf16(h, &html)).unwrap_or_default();
    let parsed = children
        .iter()
        .map(|&child| wrap(scope, child))
        .collect::<Vec<_>>();
    for &object in &parsed {
        custom_elements::parsed_with_context(scope, object, node);
        template_contents::realize(scope, object);
    }
    // Fragment scripts are inert before post-connection consumers see the nodes.
    for &child in &children {
        script_state::parsed(child, true);
    }
    let mark = custom_elements::event_mark(scope);
    let prepared = custom_elements::prepare_parser_inserted(scope, node, &parsed);
    if !dom_mutations::replace_children_snapshot(scope, h, &children) {
        return;
    }
    let _current_owner = DomScope::for_object(scope, args.holder());
    let h = handle_of(scope, args.holder()).expect("retained markup target");
    form_checked_state::parsed(h);
    template_contents::realize(scope, node);
    for &object in &parsed {
        template_contents::mark_parsed(scope, object, true);
    }
    css_policy::invalidate_sheet(h);
    custom_elements::parser_inserted(scope, node, &parsed, mark, prepared);
}
fn get_outer_html(
    scope: &mut v8::PinScope,
    _name: v8::Local<v8::Name>,
    args: v8::PropertyCallbackArguments,
    mut rv: v8::ReturnValue<v8::Value>,
) {
    let (_dom, h) = enter_holder(scope, &args);
    if let Some(markup) = xml_documents::markup(scope, h, true) {
        rv.set(unit_string(scope, &markup).into());
        return;
    }
    let node = wrap(scope, h);
    let html = template_contents::serialize(scope, node, true);
    rv.set(unit_string(scope, &html).into());
}

fn set_outer_html<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    _name: v8::Local<'s, v8::Name>,
    value: v8::Local<'s, v8::Value>,
    args: v8::PropertyCallbackArguments<'s>,
    _rv: v8::ReturnValue<()>,
) {
    let (_dom, node) = enter_holder(scope, &args);
    let parent = with_tree(|tree| {
        NodeRef::new(tree, node)
            .parent()
            .map(|parent| parent.handle())
    })
    .flatten();
    let Some(parent) = parent else {
        return;
    };
    if with_tree(|tree| tree.node_type_id(parent) == 9).unwrap_or(false) {
        throw_dom_error(
            scope,
            "NoModificationAllowedError",
            "The document element cannot be replaced with outerHTML",
        );
        return;
    }
    let Some(html) = trusted_types::units(
        scope,
        args.holder(),
        value,
        "TrustedHTML",
        "Element outerHTML",
        "Failed to set the 'outerHTML' property on 'Element': ",
        true,
    ) else {
        return;
    };
    if xml_documents::set_markup(scope, node, parent, &html, true) {
        return;
    }
    let parent_object = wrap(scope, parent);
    if !dom_mutations::disconnect_for_removal(scope, args.holder(), true) {
        return;
    }
    let _parent_owner = DomScope::for_object(scope, parent_object);
    let Some(parent) = handle_of(scope, parent_object) else {
        return;
    };
    let owner = dom_id_of(scope, parent_object);
    let node = handle_of(scope, args.holder())
        .filter(|_| dom_id_of(scope, args.holder()) == owner)
        .filter(|&node| with_tree(|tree| tree.parent(node) == Some(parent)).unwrap_or(false));
    let Some(node) = node else {
        throw_dom_error(
            scope,
            "NotFoundError",
            "The outerHTML target is no longer a child of its parent.",
        );
        return;
    };
    let children =
        with_tree_mut(|tree| tree.parse_inner_html_utf16(parent, &html)).unwrap_or_default();
    let parsed = children
        .iter()
        .map(|&child| wrap(scope, child))
        .collect::<Vec<_>>();
    for &object in &parsed {
        custom_elements::parsed_with_context(scope, object, parent_object);
        template_contents::realize(scope, object);
    }
    // Fragment scripts are inert before post-connection consumers see the nodes.
    for &child in &children {
        script_state::parsed(child, true);
    }
    let mark = custom_elements::event_mark(scope);
    let prepared = custom_elements::prepare_parser_inserted(scope, parent_object, &parsed);
    if !dom_mutations::replace_disconnected(scope, parent, &children, node) {
        return;
    }
    let _parent_owner = DomScope::for_object(scope, parent_object);
    template_contents::realize(scope, parent_object);
    for &object in &parsed {
        template_contents::mark_parsed(scope, object, true);
    }
    custom_elements::parser_inserted(scope, parent_object, &parsed, mark, prepared);
}

/// `children` = element-only child nodes (HTMLCollection-ish array).
fn get_children(
    scope: &mut v8::PinScope,
    _name: v8::Local<v8::Name>,
    args: v8::PropertyCallbackArguments,
    mut rv: v8::ReturnValue<v8::Value>,
) {
    let (_dom, h) = enter_holder(scope, &args);
    let kids: Vec<Handle> = with_tree(|t| {
        t.children(h)
            .into_iter()
            .filter(|&c| t.node_type_id(c) == 1)
            .collect()
    })
    .unwrap_or_default();
    let arr = node_array(scope, kids);
    rv.set(arr.into());
}

fn get_parent_element(
    scope: &mut v8::PinScope,
    _name: v8::Local<v8::Name>,
    args: v8::PropertyCallbackArguments,
    mut rv: v8::ReturnValue<v8::Value>,
) {
    let (_dom, h) = enter_holder(scope, &args);
    let p = with_tree(|t| {
        NodeRef::new(t, h)
            .parent()
            .map(|x| x.handle())
            .filter(|&ph| t.node_type_id(ph) == 1)
    })
    .flatten();
    let v = wrap_opt(scope, p);
    rv.set(v);
}

fn get_first_element_child(
    scope: &mut v8::PinScope,
    _name: v8::Local<v8::Name>,
    args: v8::PropertyCallbackArguments,
    mut rv: v8::ReturnValue<v8::Value>,
) {
    let (_dom, h) = enter_holder(scope, &args);
    let c = with_tree(|t| NodeRef::new(t, h).first_element_child().map(|x| x.handle())).flatten();
    let v = wrap_opt(scope, c);
    rv.set(v);
}

// Keep sibling walks native when a snapshot rebuilds the raw template.
fn get_next_element_sibling(
    scope: &mut v8::PinScope,
    _name: v8::Local<v8::Name>,
    args: v8::PropertyCallbackArguments,
    mut rv: v8::ReturnValue<v8::Value>,
) {
    let (_dom, h) = enter_holder(scope, &args);
    let sibling = with_tree(|tree| {
        let mut node = NodeRef::new(tree, h).next_sibling();
        while let Some(current) = node {
            if tree.node_type_id(current.handle()) == 1 {
                return Some(current.handle());
            }
            node = current.next_sibling();
        }
        None
    })
    .flatten();
    rv.set(wrap_opt(scope, sibling));
}

fn get_namespace_uri(
    scope: &mut v8::PinScope,
    _name: v8::Local<v8::Name>,
    args: v8::PropertyCallbackArguments,
    mut rv: v8::ReturnValue<v8::Value>,
) {
    let (_dom, h) = enter_holder(scope, &args);
    let namespace = with_tree(|tree| tree.namespace_uri_utf16(h)).flatten();
    match namespace {
        Some(namespace) => rv.set(unit_string(scope, &namespace).into()),
        None => rv.set(v8::null(scope).into()),
    }
}

fn get_prefix(
    scope: &mut v8::PinScope,
    _name: v8::Local<v8::Name>,
    args: v8::PropertyCallbackArguments,
    mut rv: v8::ReturnValue<v8::Value>,
) {
    let _dom = DomScope::for_object(scope, args.holder());
    let prefix = handle_of(scope, args.holder())
        .and_then(|h| with_tree(|tree| tree.prefix_utf16(h)).flatten());
    match prefix {
        Some(prefix) => rv.set(unit_string(scope, &prefix).into()),
        None => rv.set(v8::null(scope).into()),
    }
}

// no-op / stub element methods commonly called during render + queries.
thread_local! {
    /// the focused element handle (document.activeElement). userEvent.type targets it.
    static ACTIVE: RefCell<Option<Handle>> = const { RefCell::new(None) };
    static FOCUS_SEQUENCE: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}
/// Every change of the focused element goes through here (or [`replace_active`]): `:focus`,
/// `:focus-visible` and `:focus-within` read it, so the live-state epoch moves and cached
/// computed styles drop.
fn set_active(next: Option<Handle>) -> Option<Handle> {
    let previous = replace_active(next);
    if next.is_some() && previous != next {
        focus_selector::focus_gained();
    }
    previous
}
/// A change of the active element that is not focus moving: a realm switch parking or restoring
/// it, an install or a reset clearing it. No focus modality is involved.
fn replace_active(next: Option<Handle>) -> Option<Handle> {
    let previous = ACTIVE.with(|active| active.replace(next));
    if previous != next {
        bump_style_state();
    }
    previous
}
fn focus_changed() -> u64 {
    FOCUS_SEQUENCE.with(|sequence| {
        let next = sequence.get().wrapping_add(1);
        sequence.set(next);
        next
    })
}
/// Captured construction avoids guest constructor/property lookups during focus mutation.
fn focus_event_with_origin(
    scope: &mut v8::PinScope,
    node: v8::Local<v8::Object>,
    ty: &str,
    related: Option<v8::Local<v8::Object>>,
    removal: bool,
) {
    let node = v8::Local::new(scope, node);
    let related = related.map(|node| v8::Local::new(scope, node));
    let _owner = DomScope::for_object(scope, node);
    let owner = DOM_ID.with(std::cell::Cell::get);
    let context = DOM_CONTEXTS
        .with(|contexts| {
            contexts
                .borrow()
                .get(&owner)
                .and_then(|context| context.to_local(scope))
        })
        .or_else(|| node.get_creation_context(scope));
    let Some(context) = context else {
        return;
    };
    let Some(factory) = context
        .get_slot::<FocusEventFactory>()
        .and_then(|slot| slot.0.to_local(scope))
    else {
        return;
    };
    let scope = &mut v8::ContextScope::new(scope, context);
    let name = v8::String::new(scope, ty).unwrap();
    let bubbles = v8::Boolean::new(scope, matches!(ty, "focusin" | "focusout"));
    let related: v8::Local<v8::Value> = related
        .map(Into::into)
        .unwrap_or_else(|| v8::null(scope).into());
    let removal = v8::Boolean::new(scope, removal);
    let receiver = v8::undefined(scope);
    if let Some(event) = factory
        .call(
            scope,
            receiver.into(),
            &[name.into(), bubbles.into(), related, removal.into()],
        )
        .and_then(|value| v8::Local::<v8::Object>::try_from(value).ok())
    {
        touch_device::focus_origin(scope, event);
        dispatch_host_event(scope, event, node);
    }
}

fn focus_event(
    scope: &mut v8::PinScope,
    node: v8::Local<v8::Object>,
    ty: &str,
    related: Option<v8::Local<v8::Object>>,
) {
    focus_event_with_origin(scope, node, ty, related, false);
}
fn focus_removal_event(scope: &mut v8::PinScope, node: v8::Local<v8::Object>, ty: &str) {
    focus_event_with_origin(scope, node, ty, None, true);
}

/// Focus removal runs before detachment. The caller revalidates its original parent after
/// author listeners: a blur listener may move or adopt the node instead of removing it.
fn focus_removal_target(root: Handle, include_root: bool) -> Option<Handle> {
    let active = ACTIVE.with(|active| *active.borrow());
    active.filter(|&active| {
        with_tree(|tree| {
            if !is_connected(tree, active) || (!include_root && active == root) {
                return false;
            }
            let mut ancestor = Some(active);
            while let Some(node) = ancestor {
                if node == root {
                    return true;
                }
                ancestor = tree.parent(node).or_else(|| tree.shadow_host(node));
            }
            false
        })
        .unwrap_or(false)
    })
}
fn focus_removal_begin<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    root: Handle,
    include_root: bool,
) -> Option<v8::Local<'s, v8::Object>> {
    focus_removal_start(scope, root, include_root, true)
}
fn focus_removal_start<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    root: Handle,
    include_root: bool,
    new_sequence: bool,
) -> Option<v8::Local<'s, v8::Object>> {
    let active = focus_removal_target(root, include_root)?;
    // Pin the wrapper through both events even if the first listener detaches/collects it.
    let node = wrap(scope, active);
    set_active(None);
    if new_sequence {
        focus_changed();
    }
    if let Some(document) = document_stream::focus_child_document(scope, node) {
        retire_frame_focus(scope, document);
        return None;
    }
    focus_removal_event(scope, node, "blur");
    Some(node)
}

fn focus_removal_end(scope: &mut v8::PinScope, node: v8::Local<v8::Object>) {
    let _owner = DomScope::for_object(scope, node);
    if handle_of(scope, node).is_some() {
        focus_removal_event(scope, node, "focusout");
    }
}
fn focus_removing(scope: &mut v8::PinScope, root: Handle, include_root: bool) {
    if let Some(node) = focus_removal_begin(scope, root, include_root) {
        focus_removal_end(scope, node);
    }
}

/// Native `HTMLElement.focus()` — like a real browser / jsdom: blur the previously-focused element
/// (blur + bubbling focusout), make this the activeElement, then fire focus + bubbling focusin. The
/// bubbling focusout/focusin reach React's delegated onBlur/onFocus at the root container. userEvent
/// drives blur-on-tab purely through native focus(), so this must dispatch the events itself.
fn retire_frame_focus(scope: &mut v8::PinScope, document: v8::Local<v8::Object>) {
    let mut current = Some(v8::Local::new(scope, document));
    let mut visited = std::collections::HashSet::new();
    while let Some(document) = current {
        let _owner = DomScope::for_object(scope, document);
        if !visited.insert(dom_id_of(scope, document)) {
            return;
        }
        current = set_active(None).and_then(|handle| {
            let node = wrap(scope, handle);
            document_stream::focus_child_document(scope, node)
        });
    }
}

fn focus_child_blur<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    frame: v8::Local<'s, v8::Object>,
) -> bool {
    let Some(document) = document_stream::focus_child_document(scope, frame) else {
        return false;
    };
    let mut document = document;
    let mut ancestors = Vec::new();
    let mut visited = std::collections::HashSet::new();
    loop {
        let _owner = DomScope::for_object(scope, document);
        if !visited.insert(dom_id_of(scope, document)) {
            return true;
        }
        let active = ACTIVE
            .with(|value| *value.borrow())
            .map(|handle| wrap(scope, handle));
        if let Some(child) =
            active.and_then(|node| document_stream::focus_child_document(scope, node))
        {
            ancestors.push((document, active.expect("active frame")));
            document = child;
            continue;
        }
        let sequence = FOCUS_SEQUENCE.with(std::cell::Cell::get);
        set_active(None);
        if let Some(node) = active {
            focus_event(scope, node, "blur", None);
            focus_event(scope, node, "focusout", None);
        }
        if FOCUS_SEQUENCE.with(std::cell::Cell::get) == sequence {
            for (document, frame) in ancestors {
                let _owner = DomScope::for_object(scope, document);
                if ACTIVE.with(|value| *value.borrow()) == handle_of(scope, frame) {
                    set_active(None);
                }
            }
        }
        return true;
    }
}
fn focus_frame_chain(scope: &mut v8::PinScope) -> bool {
    let Some(root) = with_tree(|tree| tree.root()) else {
        return false;
    };
    let mut document = wrap(scope, root);
    let mut visited = std::collections::HashSet::new();
    loop {
        let _document_owner = DomScope::for_object(scope, document);
        if !visited.insert(dom_id_of(scope, document)) {
            return false;
        }
        let Some(frame) = document_stream::focus_parent_frame(scope, document) else {
            return true;
        };
        if document_stream::focus_child_document(scope, frame) != Some(document) {
            return false;
        }
        let _owner = DomScope::for_object(scope, frame);
        let frame_owner = dom_id_of(scope, frame);
        if !node_has_window_owner(scope, frame) {
            return false;
        }
        let Some(handle) = handle_of(scope, frame)
            .filter(|&node| with_tree(|tree| is_connected(tree, node)).unwrap_or(false))
        else {
            return false;
        };
        let sequence = FOCUS_SEQUENCE.with(std::cell::Cell::get);
        let previous = set_active(None);
        if let Some(previous) = previous.filter(|&node| node != handle) {
            let node = wrap(scope, previous);
            if !focus_child_blur(scope, node) {
                focus_event(scope, node, "blur", None);
                focus_event(scope, node, "focusout", None);
            }
        }
        if FOCUS_SEQUENCE.with(std::cell::Cell::get) != sequence {
            return false;
        }
        // The parent blur may move/adopt/remove the as-yet-unfocused frame without
        // changing the focus sequence. Resolve its genuine identity and edge again.
        let _current_owner = DomScope::for_object(scope, frame);
        if dom_id_of(scope, frame) != frame_owner
            || !node_has_window_owner(scope, frame)
            || document_stream::focus_child_document(scope, frame) != Some(document)
            || document_stream::focus_parent_frame(scope, document) != Some(frame)
        {
            return false;
        }
        let Some(handle) = handle_of(scope, frame)
            .filter(|&node| with_tree(|tree| is_connected(tree, node)).unwrap_or(false))
        else {
            return false;
        };
        set_active(Some(handle));
        document = wrap(
            scope,
            with_tree(|tree| tree.root()).expect("installed parent"),
        );
    }
}

/// Existing disconnection policies run before focus removal: interest/popover
/// state must already reflect the removing steps while blur handlers still see a connected node.
fn disconnect_node<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    node: v8::Local<'s, v8::Object>,
    include_root: bool,
) {
    let _owner = DomScope::for_object(scope, node);
    if let Some(handle) = handle_of(scope, node) {
        html_popover::disconnect(scope, handle, include_root);
    }
    let _current_owner = DomScope::for_object(scope, node);
    if let Some(handle) = handle_of(scope, node) {
        focus_removing(scope, handle, include_root);
    }
    #[cfg(feature = "host-internals")]
    frame_removal::before_removal(scope, node, include_root);
}

fn focus_continuation_sequence(sequence: u64) -> u64 {
    if ACTIVE.with(|active| active.borrow().is_none()) {
        FOCUS_SEQUENCE.with(std::cell::Cell::get)
    } else {
        sequence
    }
}

fn el_focus<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    _rv: v8::ReturnValue,
) {
    let _dom = DomScope::for_object(scope, args.this());
    let Some(h) = receiver_handle(scope, &args, &[1]) else {
        return;
    };
    if !node_has_window_owner(scope, args.this())
        || !with_tree(|tree| is_connected(tree, h)).unwrap_or(false)
        || html_dialog::blocks_focus(h)
    {
        return;
    }
    let prev = ACTIVE.with(|a| *a.borrow());
    if prev == Some(h) {
        return;
    }
    let previous = prev
        .filter(|&p| with_tree(|t| is_connected(t, p)).unwrap_or(false))
        .map(|handle| wrap(scope, handle));
    let node = args.this();
    let previous_frame = previous
        .is_some_and(|previous| document_stream::focus_child_document(scope, previous).is_some());
    if !previous_frame {
        set_active(None);
    }
    let mut sequence = focus_changed();
    let previous = previous.filter(|&previous| !focus_child_blur(scope, previous));
    if previous_frame && FOCUS_SEQUENCE.with(std::cell::Cell::get) == sequence {
        set_active(None);
    }
    if let Some(p) = previous {
        focus_event(scope, p, "blur", Some(node));
        // A nested focus that was cleared no longer owns the focus change.
        sequence = focus_continuation_sequence(sequence);
        let related = (FOCUS_SEQUENCE.with(std::cell::Cell::get) == sequence).then_some(node);
        focus_event(scope, p, "focusout", related);
        sequence = focus_continuation_sequence(sequence);
    }
    if FOCUS_SEQUENCE.with(std::cell::Cell::get) != sequence {
        return;
    }
    let _current_owner = DomScope::for_object(scope, node);
    let expected_owner = dom_id_of(scope, node);
    if handle_of(scope, node)
        .is_some_and(|handle| with_tree(|tree| is_connected(tree, handle)).unwrap_or(false))
    {
        if !focus_frame_chain(scope) {
            return;
        }
        if FOCUS_SEQUENCE.with(std::cell::Cell::get) != sequence {
            return;
        }
        let _latest_owner = DomScope::for_object(scope, node);
        if dom_id_of(scope, node) != expected_owner || !node_has_window_owner(scope, node) {
            return;
        }
        let Some(handle) = handle_of(scope, node)
            .filter(|&handle| with_tree(|tree| is_connected(tree, handle)).unwrap_or(false))
        else {
            return;
        };
        set_active(Some(handle));
        focus_event(scope, node, "focus", previous);
        if FOCUS_SEQUENCE.with(std::cell::Cell::get) == sequence {
            focus_event(scope, node, "focusin", previous);
        }
    }
    selection::focused(scope, args.this());
}
fn el_blur<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    _rv: v8::ReturnValue,
) {
    let _dom = DomScope::for_object(scope, args.this());
    let Some(h) = receiver_handle(scope, &args, &[1]) else {
        return;
    };
    if ACTIVE.with(|a| *a.borrow()) != Some(h) {
        return;
    }
    set_active(None);
    focus_changed();
    focus_event(scope, args.this(), "blur", None);
    focus_event(scope, args.this(), "focusout", None);
}
/// `document.activeElement` → the focused element, or `<body>`.
fn get_active_element(
    scope: &mut v8::PinScope,
    _name: v8::Local<v8::Name>,
    args: v8::PropertyCallbackArguments,
    mut rv: v8::ReturnValue<v8::Value>,
) {
    let _dom = DomScope::for_object(scope, args.holder());
    // Real DOM resets focus to <body> when the active element is removed from the tree. If our
    // tracked handle is detached (e.g. the focused input of a prior, now-unmounted React tree —
    // testing-library cleanup leaves the JS ACTIVE pointer dangling), drop it so the stale node
    // never leaks into the next test's focus/userEvent logic.
    let active = ACTIVE.with(|a| *a.borrow());
    let active = active.filter(|&h| with_tree(|t| is_connected(t, h)).unwrap_or(false));
    if active.is_none() {
        set_active(None);
    }
    // Focus inside shadow trees is retargeted to the document-level host.
    let active = active.and_then(|h| with_tree(|t| shadow_html::retarget(t, h, t.root())));
    let h = active.or_else(|| with_tree(|t| t.query_selector("body")).flatten());
    if let Some(h) = h {
        let node = wrap(scope, h);
        rv.set(node.into());
    }
}
/// Native `HTMLElement.click()` — dispatch a bubbling, cancelable click event so React's delegated
/// onClick at the root container fires. Tests call `el.click()` directly (no userEvent).
fn el_click(scope: &mut v8::PinScope, args: v8::FunctionCallbackArguments, _rv: v8::ReturnValue) {
    let _dom = DomScope::for_object(scope, args.this());
    let Some(h) = receiver_handle(scope, &args, &[1]) else {
        return;
    };
    synthetic_click(scope, args.this(), h, false);
}

/// Fire a synthetic pointer `click` (click() and label activation); a disabled control or
/// one already running its click-in-progress steps ignores it.
fn synthetic_click(
    scope: &mut v8::PinScope,
    receiver: v8::Local<v8::Object>,
    h: Handle,
    trusted: bool,
) {
    if html_invokers::disabled_control(h) {
        return;
    }
    let name = v8::String::new(scope, "turbo-dom.click.active").unwrap();
    let key = v8::Private::for_api(scope, Some(name));
    if receiver
        .get_private(scope, key)
        .is_some_and(|value| value.is_true())
    {
        return;
    }
    let active = v8::Boolean::new(scope, true);
    receiver.set_private(scope, key, active.into());
    if let Some(context) = receiver.get_creation_context(scope) {
        let context_scope = &mut v8::ContextScope::new(scope, context);
        dispatch_synthetic_with_trust(context_scope, h, "click", true, true, trusted);
    }
    let inactive = v8::Boolean::new(scope, false);
    receiver.set_private(scope, key, inactive.into());
}
fn el_scroll_into_view(
    scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    _rv: v8::ReturnValue,
) {
    let _dom = DomScope::for_object(scope, args.this());
    receiver_handle(scope, &args, &[1]);
}

// Form-control methods with no headless effect (no constraint-validation UI, no text
// selection). They must EXIST though: React's hydration/commit calls `setCustomValidity`
// / `setSelectionRange` on inputs, and without the method the NON_MASKING interceptor
// returns `undefined` → "x is not a function" throws mid-hydration → React discards the
// SSR tree and client-renders the whole root (#425), losing server-rendered content.
fn el_noop(scope: &mut v8::PinScope, args: v8::FunctionCallbackArguments, _rv: v8::ReturnValue) {
    let _dom = DomScope::for_object(scope, args.this());
    receiver_handle(scope, &args, &[1]);
}

fn el_get_bounding_client_rect(
    scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    mut rv: v8::ReturnValue,
) {
    let _dom = DomScope::for_object(scope, args.this());
    if receiver_handle(scope, &args, &[1]).is_none() {
        return;
    }
    let o = v8::Object::new(scope);
    for k in [
        "x", "y", "top", "left", "right", "bottom", "width", "height",
    ] {
        // invariant: engine-built name, far below V8's string length limit
        let key = v8::String::new(scope, k).unwrap();
        let zero = v8::Number::new(scope, 0.0);
        o.set(scope, key.into(), zero.into());
    }
    rv.set(o.into());
}

/// `append(...nodes)` / `prepend(...)` / `remove()` (DOM ChildNode/ParentNode mixins).
fn el_append<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    _rv: v8::ReturnValue,
) {
    parent_insert(scope, &args, false);
}
fn el_prepend<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    _rv: v8::ReturnValue,
) {
    parent_insert(scope, &args, true);
}
fn parent_insert<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: &v8::FunctionCallbackArguments<'s>,
    prepend: bool,
) {
    let _dom = DomScope::for_object(scope, args.this());
    let Some(parent) = receiver_handle(scope, args, &[1, 9, 11]) else {
        return;
    };
    let Some(nodes) = resolve_nodes(scope, args, 0) else {
        return;
    };
    let Some(nodes) = dom_mutations::convert_parent_inputs(
        scope,
        parent,
        &nodes,
        if prepend { "prepend" } else { "append" },
    ) else {
        return;
    };
    let _current_owner = DomScope::for_object(scope, args.this());
    let parent = handle_of(scope, args.this()).expect("retained destination");
    let reference = if prepend {
        with_tree(|tree| tree.first_child(parent)).flatten()
    } else {
        None
    };
    dom_mutations::insert_inputs_named(
        scope,
        parent,
        &nodes,
        reference,
        &[],
        if prepend { "prepend" } else { "append" },
    );
}
fn el_remove_self<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    _rv: v8::ReturnValue,
) {
    let _dom = DomScope::for_object(scope, args.this());
    let Some(h) = receiver_handle(scope, &args, &[1, 3, 4, 7, 8, 10]) else {
        return;
    };
    let parent = with_tree(|t| NodeRef::new(t, h).parent().map(|p| p.handle())).flatten();
    if let Some(p) = parent {
        let parent_node = wrap(scope, p);
        if !dom_mutations::disconnect_for_removal(scope, args.this(), true) {
            return;
        }
        let _current_owner = DomScope::for_object(scope, args.this());
        let h = handle_of(scope, args.this()).expect("retained removal node");
        let current_parent = (dom_id_of(scope, parent_node) == dom_id_of(scope, args.this()))
            .then(|| handle_of(scope, parent_node))
            .flatten();
        if current_parent
            .is_none_or(|p| with_tree(|tree| tree.parent(h) != Some(p)).unwrap_or(true))
        {
            throw_dom_error(scope, "NotFoundError", "Failed to execute 'remove' on 'Element': The node to be removed is no longer a child of this node. Perhaps it was moved in a 'blur' event handler?");
            return;
        }
        let p = current_parent.expect("revalidated parent");
        range_live::removing(scope, h);
        with_tree_mut(|t| t.remove_child(p, h));
        form_checked_state::owner_changes();
    }
}

// document native methods (reliable — no JS-bootstrap dependency).
fn doc_create_element_ns<'s, 'i>(
    scope: &mut v8::PinScope<'s, 'i>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue,
) {
    let _dom = DomScope::for_object(scope, args.this());
    if receiver_handle(scope, &args, &[9]).is_none() {
        return;
    }
    if !require_arguments(scope, &args, 2) {
        return;
    }
    let Some(namespace) = namespace_units_argument(scope, &args) else {
        return;
    };
    let Some(qualified) = dom_units(scope, args.get(1)) else {
        return;
    };
    let qualified = match validate_namespace_name(
        namespace
            .as_deref()
            .map(String::from_utf16_lossy)
            .as_deref(),
        &String::from_utf16_lossy(&qualified),
        false,
    ) {
        Ok(effective) => effective.map_or(qualified, |name| name.encode_utf16().collect()),
        Err(error) => {
            throw_dom_error(scope, error, "Invalid namespace or qualified name");
            return;
        }
    };
    let made = with_tree_new_node(|tree| {
        tree.create_element_namespace_units(namespace.as_deref(), &qualified)
    });
    if let Some(h) = made {
        let node = wrap(scope, h);
        rv.set(node.into());
    }
}
fn doc_create_fragment(
    scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    mut rv: v8::ReturnValue,
) {
    let _dom = DomScope::for_object(scope, args.this());
    if receiver_handle(scope, &args, &[9]).is_none() {
        return;
    }
    if let Some(h) = with_tree_new_node(|t| t.create_document_fragment()) {
        let node = wrap(scope, h);
        rv.set(node.into());
    }
}
fn doc_create_comment(
    scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    mut rv: v8::ReturnValue,
) {
    let _dom = DomScope::for_object(scope, args.this());
    if receiver_handle(scope, &args, &[9]).is_none() || !require_arguments(scope, &args, 1) {
        return;
    }
    let Some(data) = dom_units(scope, args.get(0)) else {
        return;
    };
    if let Some(h) = with_tree_new_node(|t| t.create_comment_utf16(&data)) {
        let node = wrap(scope, h);
        rv.set(node.into());
    }
}

/// Clone native nodes with an explicit traversal stack for deeply nested input.
fn clone_subtree(t: &mut Tree, h: Handle, deep: bool) -> Handle {
    fn shallow(t: &mut Tree, h: Handle) -> Handle {
        let nt = t.node_type_id(h);
        let new_h = match nt {
            2 => {
                // invariant: value produced by engine code, never page input
                let data = t.attribute_data_units(h).unwrap();
                t.create_attribute_units(
                    data.namespace.as_deref(),
                    &data.qualified_name,
                    &t.node_value_utf16(h).unwrap_or_default(),
                )
            }
            3 => t.create_text_node_utf16(&t.node_value_utf16(h).unwrap_or_default()),
            4 => t.create_cdata_section_utf16(&t.node_value_utf16(h).unwrap_or_default()),
            7 => {
                let target = t.processing_instruction_target_utf16(h).unwrap_or_default();
                t.create_processing_instruction_units(
                    &target,
                    &t.node_value_utf16(h).unwrap_or_default(),
                )
            }
            8 => t.create_comment_utf16(&t.node_value_utf16(h).unwrap_or_default()),
            10 => {
                let name = t.doctype_name_utf16(h).unwrap_or_default();
                let public = t.doctype_public_id_utf16(h).unwrap_or_default();
                let system = t.doctype_system_id_utf16(h).unwrap_or_default();
                t.create_document_type_units(&name, &public, &system)
            }
            11 => t.create_document_fragment(),
            _ => {
                let tag = t
                    .qualified_name_utf16(h)
                    .unwrap_or_else(|| "div".encode_utf16().collect());
                let namespace = t.namespace_uri_utf16(h);
                let attributes = t.attributes_units(h);
                let e = t.create_element_namespace_units(namespace.as_deref(), &tag);
                for attribute in attributes {
                    t.set_attribute_ns_units(
                        e,
                        attribute.namespace.as_deref(),
                        &attribute.qualified_name,
                        &attribute.value,
                    );
                }
                // a clone keeps the source's `is` value: undefined until upgraded (turbo-dom#24)
                let state = t.custom_element_copy_state(h);
                if state != turbo_dom_parser::rtdom::tree::CustomElementState::Uncustomized {
                    t.set_custom_element_state(e, state);
                }
                e
            }
        };
        new_h
    }
    let root = shallow(t, h);
    if !deep {
        return root;
    }
    let mut pending = vec![(h, root)];
    while let Some((source, target)) = pending.pop() {
        for child in t.children(source) {
            let copy = shallow(t, child);
            t.append_child(target, copy);
            pending.push((child, copy));
        }
    }
    root
}

/// `getRootNode()` → the topmost ancestor (the document root if connected). jest-dom's
/// `toBeInTheDocument` compares `ownerDocument === getRootNode()`.
fn el_get_root_node(
    scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    mut rv: v8::ReturnValue,
) {
    let _dom = DomScope::for_object(scope, args.this());
    let Some(h) = receiver_handle(scope, &args, &[]) else {
        return;
    };
    let composed = v8::Local::<v8::Object>::try_from(args.get(0))
        .ok()
        .is_some_and(|options| {
            let key = v8::String::new(scope, "composed").unwrap();
            options
                .get(scope, key.into())
                .is_some_and(|value| value.boolean_value(scope))
        });
    let root = with_tree(|t| {
        let mut cur = h;
        while let Some(parent) = t
            .parent(cur)
            .or_else(|| composed.then(|| t.shadow_host(cur)).flatten())
        {
            cur = parent;
        }
        cur
    });
    if let Some(r) = root {
        let node = wrap(scope, r);
        rv.set(node.into());
    }
}

/// Clone a document into its own native tree, preserving its realm and metadata.
fn clone_document<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    source: v8::Local<'s, v8::Object>,
    deep: bool,
) -> Option<v8::Local<'s, v8::Object>> {
    let context = source.get_creation_context(scope)?;
    let scope = &mut v8::ContextScope::new(scope, context);
    let (content_type, url) = dom_implementation::clone_metadata(scope, source)?;
    let prototype = dom_implementation::clone_prototype(scope, source);
    let (standards, children, base_override) = {
        let _owner = DomScope::for_object(scope, source);
        let root = handle_of(scope, source)?;
        let (standards, children) = with_tree(|tree| {
            (
                tree.compat_mode() == "CSS1Compat",
                if deep {
                    tree.children(root)
                } else {
                    Vec::new()
                },
            )
        })?;
        (
            standards,
            children
                .into_iter()
                .map(|node| wrap(scope, node))
                .collect::<Vec<_>>(),
            // DOM-DEVIATION:xml-document-clone-base: Chrome drops the shallow XML base override.
            (content_type != "text/html"
                && with_tree(|tree| {
                    tree.dom_conformance()
                        .uses_standard(DomDecision::XmlDocumentCloneBase)
                })
                .unwrap_or(false))
            .then(document_base::url),
        )
    };
    let clone = parse_html_document(scope, if standards { "<!doctype html>" } else { "" }, false);
    {
        let _owner = DomScope::for_object(scope, clone);
        with_tree_mut(|tree| {
            let root = tree.root();
            for child in tree.children(root) {
                tree.remove_child(root, child);
            }
        })?;
    }
    dom_implementation::initialize(scope, clone, &content_type)?;
    let url_value = v8::String::new(scope, &url)?;
    dom_implementation::seed_url(scope, clone, url_value.into())?;
    dom_implementation::seed_declarative(scope, clone)?;
    {
        let _owner = DomScope::for_object(scope, clone);
        event_handlers::set_document_url(&url);
        if let Some(base_override) = base_override {
            document_base::set_clone_override(base_override);
        }
    }
    if let Some(proto) = prototype {
        if clone.set_prototype(scope, proto) != Some(true) {
            return None;
        }
        dom_implementation::seed_clone_prototype(scope, clone, proto)?;
    }
    for child in children {
        let copy = import_document_node_with_construction(scope, clone, child, true, false).ok()?;
        let _owner = DomScope::for_object(scope, clone);
        let child = handle_of(scope, copy)?;
        with_tree_mut(|tree| tree.append_child(tree.root(), child))?;
    }
    Some(clone)
}

fn el_clone_node<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue,
) {
    let _dom = DomScope::for_object(scope, args.this());
    let Some(h) = receiver_handle(scope, &args, &[]) else {
        return;
    };
    if with_tree(|t| t.is_shadow_root(h)).unwrap_or(false) {
        throw_dom_error(scope, "NotSupportedError", "A shadow root cannot be cloned");
        return;
    }
    let deep = args.get(0).boolean_value(scope);
    if with_tree(|tree| tree.node_type_id(h)) == Some(9) {
        if let Some(doc) = clone_document(scope, args.this(), deep) {
            rv.set(doc.into());
        }
        return;
    }
    if let Some(new_h) = with_tree_mut(|t| clone_subtree(t, h, deep)) {
        document_basics::clone_nonces(h, new_h, deep);
        let source = wrap(scope, h);
        let clone = wrap(scope, new_h);
        script_state::copy(scope, source, clone, deep);
        template_contents::copy_contents(scope, source, clone, deep);
        // turbo-dom#131: copied open attributes run the details attribute changed steps.
        user_activation_gates::created_details(scope, &[new_h]);
        let node = wrap(scope, new_h);
        // wrap projects the clone's native interface, independent of source mutations.
        copy_control_state(scope, args.this(), node, deep);
        custom_elements::cloned(scope, source, node, deep);
        shadow_html::clone_roots(scope, source, node, deep);
        rv.set(node.into());
    }
}

/// whether `h`'s root (walking parents) is the document root → attached to the document.
fn is_connected(t: &Tree, h: Handle) -> bool {
    let root = t.root();
    let mut cur = Some(h);
    while let Some(c) = cur {
        if c == root {
            return true;
        }
        cur = t.parent(c).or_else(|| t.shadow_host(c));
    }
    false
}

fn get_is_connected(
    scope: &mut v8::PinScope,
    _name: v8::Local<v8::Name>,
    args: v8::PropertyCallbackArguments,
    mut rv: v8::ReturnValue<v8::Value>,
) {
    let (_dom, h) = enter_holder(scope, &args);
    let c = with_tree(|t| is_connected(t, h)).unwrap_or(false);
    rv.set(v8::Boolean::new(scope, c).into());
}

/// Native Attr snapshot backing the public live NamedNodeMap projection.
fn get_attributes(
    scope: &mut v8::PinScope,
    _name: v8::Local<v8::Name>,
    args: v8::PropertyCallbackArguments,
    mut rv: v8::ReturnValue<v8::Value>,
) {
    let (_dom, h) = enter_holder(scope, &args);
    let attrs = with_tree_mut(|tree| {
        let records = tree.attributes_units(h);
        records
            .into_iter()
            .filter_map(|data| {
                tree.attribute_node_units(h, data.namespace.as_deref(), &data.local_name)
            })
            .collect::<Vec<_>>()
    })
    .unwrap_or_default();
    let arr = node_array(scope, attrs);
    rv.set(arr.into());
}

/// `closest(selector)` → nearest ancestor (incl. self) that matches, or null.
fn el_closest<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue,
) {
    let _dom = DomScope::for_object(scope, args.this());
    let Some(h) = receiver_handle(scope, &args, &[1]) else {
        return;
    };
    let Some(selector) = selector_argument(scope, &args, h, "closest") else {
        return;
    };
    let h = selector.node;
    let sel = selector.text();
    let units = selector.units.as_slice();
    let unit_path = selector.unit_path;
    let found = with_tree(|tree| {
        if unit_path {
            tree.closest_units(h, units)
        } else {
            tree.closest(h, sel)
        }
    })
    .flatten();
    let v = wrap_opt(scope, found);
    rv.set(v);
}

fn el_matches<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    rv: v8::ReturnValue,
) {
    el_matches_as(scope, args, rv, "matches");
}
/// `matches` under `operation`'s name (`webkitMatchesSelector` shares the matcher).
pub(super) fn el_matches_as<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue,
    operation: &str,
) {
    let _dom = DomScope::for_object(scope, args.this());
    let Some(h) = receiver_handle(scope, &args, &[1]) else {
        return;
    };
    let Some(selector) = selector_argument(scope, &args, h, operation) else {
        return;
    };
    let h = selector.node;
    let sel = selector.text();
    let units = selector.units.as_slice();
    let unit_path = selector.unit_path;
    let m = with_tree(|t| {
        if unit_path {
            t.matches_units(h, units)
        } else {
            t.matches(h, sel)
        }
    })
    .unwrap_or(false);
    rv.set(v8::Boolean::new(scope, m).into());
}

fn el_contains(
    scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    mut rv: v8::ReturnValue,
) {
    let _dom = DomScope::for_object(scope, args.this());
    let Some(h) = receiver_handle(scope, &args, &[]) else {
        return;
    };
    if !require_arguments(scope, &args, 1) {
        return;
    }
    let value = args.get(0);
    let other = if value.is_null_or_undefined() {
        None
    } else {
        let node = v8::Local::<v8::Object>::try_from(value)
            .ok()
            .and_then(|object| handle_of(scope, object).map(|node| (object, node)));
        let Some((object, node)) = node else {
            attr_type_error(
                scope,
                "Failed to execute 'contains' on 'Node': parameter 1 is not of type 'Node'.",
            );
            return;
        };
        // A node of another document is never an inclusive descendant.
        (dom_id_of(scope, object) == DOM_ID.with(|id| id.get())).then_some(node)
    };
    let contains = match other {
        Some(o) => with_tree(|t| {
            // walk up from `o` to see if `h` is an ancestor (or equal).
            let mut cur = Some(o);
            while let Some(c) = cur {
                if c == h {
                    return true;
                }
                cur = NodeRef::new(t, c).parent().map(|p| p.handle());
            }
            false
        })
        .unwrap_or(false),
        None => false,
    };
    rv.set(v8::Boolean::new(scope, contains).into());
}

/// `node.hasChildNodes()` — true when the node has at least one child. Without this
/// native method the NON_MASKING interceptor returns `undefined`, so React's
/// hydration/commit path (which calls `hasChildNodes()` while diffing) throws
/// "hasChildNodes is not a function" and aborts the client-render fallback.
fn el_has_child_nodes(
    scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    mut rv: v8::ReturnValue,
) {
    let _dom = DomScope::for_object(scope, args.this());
    let Some(h) = receiver_handle(scope, &args, &[]) else {
        return;
    };
    let has = with_tree(|t| NodeRef::new(t, h).first_child().is_some()).unwrap_or(false);
    rv.set(v8::Boolean::new(scope, has).into());
}

#[path = "fast_read_lifecycle.rs"]
mod fast_read_lifecycle;

#[path = "token_contains.rs"]
mod token_contains;

#[cfg(all(test, feature = "host-internals"))]
#[path = "token_contains_tests.rs"]
mod token_contains_tests;

// V8 12.6+ permits a CallbackScope in a fast callback. Keep the same callback
// boundary as ownership_callback: DOM reads can deliver queued reactions.
// Only the registered non-reentrant read bodies may use this helper: no guest
// callbacks or native mutations. Pending work still uses the full boundary.
fn fast_dom_value<T: Copy>(
    receiver: v8::Local<v8::Object>,
    options: &v8::fast_api::FastApiCallbackOptions,
    diagnostic: &'static str,
    fallback: T,
    body: impl FnOnce(&mut v8::PinScope, v8::Local<v8::Object>) -> T,
) -> T {
    // SAFETY: V8 invokes this function with live FastApiCallbackOptions. Its
    // isolate is the current isolate for the duration of this callback.
    let callback = std::pin::pin!(unsafe { v8::CallbackScope::new(options) });
    let scope = &mut callback.init();
    let caught = std::pin::pin!(v8::TryCatch::new(scope));
    let scope = &mut caught.init();
    #[cfg(all(test, feature = "host-internals"))]
    let _diagnostic = sampler_diagnostics::callback(scope, diagnostic);
    #[cfg(not(all(test, feature = "host-internals")))]
    let _ = diagnostic;
    let clean = fast_read_lifecycle::clean(scope);
    let owners = dom_ownership::pin_fast_read_owners(scope, receiver, clean);
    termination_checkpoint(scope, "method:pinned");
    if scope.has_terminated() {
        scope.rethrow();
        return fallback;
    }
    if scope.is_execution_terminating() {
        return fallback;
    }
    let reactions = (!clean).then(|| custom_elements::reactions(scope));
    let value = body(scope, receiver);
    // Pinning and the body may trigger GC or throw. Recheck before skipping the
    // epilogue; the document pins remain live through either path.
    if fast_read_lifecycle::can_skip_epilogue(
        scope,
        clean,
        scope.has_terminated(),
        scope.has_caught(),
    ) {
        return value;
    }
    let reactions = reactions.unwrap_or_else(|| custom_elements::reactions(scope));
    termination_checkpoint(scope, "method:called");
    if scope.has_terminated() {
        scope.rethrow();
        return fallback;
    }
    if scope.is_execution_terminating() {
        return fallback;
    }
    let exception = scope.exception();
    if exception.is_some() {
        scope.reset();
    }
    mutation_observers::flush(scope);
    html_media::flush(scope);
    reactions.flush(scope);
    termination_checkpoint(scope, "method:flushed");
    #[cfg(test)]
    TERMINATION_STATE_AFTER_CANCEL.with(|state| {
        if state.get().is_some() {
            state.set(Some((
                scope.has_terminated(),
                scope.is_execution_terminating(),
            )));
        }
    });
    if scope.has_terminated() || scope.is_execution_terminating() {
        scope.rethrow();
        return fallback;
    }
    dom_ownership::reconcile_after_call(scope, &owners);
    termination_checkpoint(scope, "method:reconciled");
    if scope.has_terminated() {
        scope.rethrow();
        return fallback;
    }
    if let Some(exception) = exception {
        scope.throw_exception(exception);
        scope.rethrow();
    }
    value
}

fn fast_has_child_nodes(
    receiver: v8::Local<v8::Object>,
    options: &v8::fast_api::FastApiCallbackOptions,
) -> bool {
    #[cfg(feature = "native-entry-profile")]
    crate::native_entry_profile::record(|| "fast:Node.hasChildNodes".to_owned());
    #[cfg(test)]
    FAST_HAS_CHILD_NODES_CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    fast_dom_value(
        receiver,
        options,
        "fast_has_child_nodes",
        false,
        |scope, receiver| {
            let _dom = DomScope::for_object(scope, receiver);
            let Some(h) = receiver_handle_object(scope, receiver, &[]) else {
                return false;
            };
            with_tree(|t| NodeRef::new(t, h).first_child().is_some()).unwrap_or(false)
        },
    )
}

#[cfg(test)]
static FAST_HAS_CHILD_NODES_CALLS: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);

static FAST_HAS_CHILD_NODES_ARGS: [v8::fast_api::CTypeInfo; 2] = [
    v8::fast_api::Type::V8Value.as_info(),
    v8::fast_api::Type::CallbackOptions.as_info(),
];

struct StaticFastInfo(v8::fast_api::CFunctionInfo);
// SAFETY: each descriptor points at an immutable static argument array, and
// V8 only reads fast-call type descriptors.
unsafe impl Sync for StaticFastInfo {}

static FAST_HAS_CHILD_NODES_INFO: StaticFastInfo =
    StaticFastInfo(v8::fast_api::CFunctionInfo::new(
        v8::fast_api::Type::Bool.as_info(),
        &FAST_HAS_CHILD_NODES_ARGS,
        v8::fast_api::Int64Representation::Number,
    ));

const FAST_HAS_CHILD_NODES: v8::fast_api::CFunction =
    v8::fast_api::CFunction::new(fast_has_child_nodes as _, &FAST_HAS_CHILD_NODES_INFO.0);

struct StaticFastOverloads([v8::fast_api::CFunction; 1]);
// SAFETY: the descriptor contains only pointers to the immutable function and
// type information above. V8 retains and reads it for the template lifetime.
unsafe impl Sync for StaticFastOverloads {}
static FAST_HAS_CHILD_NODES_OVERLOADS: StaticFastOverloads =
    StaticFastOverloads([FAST_HAS_CHILD_NODES]);

static FAST_HAS_ATTRIBUTE_ARGS: [v8::fast_api::CTypeInfo; 3] = [
    v8::fast_api::Type::V8Value.as_info(),
    v8::fast_api::Type::SeqOneByteString.as_info(),
    v8::fast_api::Type::CallbackOptions.as_info(),
];
static FAST_HAS_ATTRIBUTE_INFO: StaticFastInfo = StaticFastInfo(v8::fast_api::CFunctionInfo::new(
    v8::fast_api::Type::Bool.as_info(),
    &FAST_HAS_ATTRIBUTE_ARGS,
    v8::fast_api::Int64Representation::Number,
));
const FAST_HAS_ATTRIBUTE: v8::fast_api::CFunction =
    v8::fast_api::CFunction::new(fast_has_attribute as _, &FAST_HAS_ATTRIBUTE_INFO.0);
static FAST_HAS_ATTRIBUTE_OVERLOADS: StaticFastOverloads =
    StaticFastOverloads([FAST_HAS_ATTRIBUTE]);

fn fast_cssom_epoch(
    receiver: v8::Local<v8::Object>,
    options: &v8::fast_api::FastApiCallbackOptions,
) -> f64 {
    #[cfg(feature = "native-entry-profile")]
    crate::native_entry_profile::record(|| "fast:cssom_epoch".to_owned());
    #[cfg(test)]
    FAST_CSSOM_EPOCH_CALLS.with(|calls| calls.set(calls.get() + 1));
    fast_dom_value(receiver, options, "fast_cssom_epoch", 0.0, |_, _| {
        CSSOM_EPOCH.with(|epoch| epoch.get() as f64)
    })
}

#[cfg(test)]
thread_local! {
    static FAST_CSSOM_EPOCH_CALLS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

static FAST_CSSOM_EPOCH_ARGS: [v8::fast_api::CTypeInfo; 2] = [
    v8::fast_api::Type::V8Value.as_info(),
    v8::fast_api::Type::CallbackOptions.as_info(),
];
static FAST_CSSOM_EPOCH_INFO: StaticFastInfo = StaticFastInfo(v8::fast_api::CFunctionInfo::new(
    v8::fast_api::Type::Float64.as_info(),
    &FAST_CSSOM_EPOCH_ARGS,
    v8::fast_api::Int64Representation::Number,
));
const FAST_CSSOM_EPOCH: v8::fast_api::CFunction =
    v8::fast_api::CFunction::new(fast_cssom_epoch as _, &FAST_CSSOM_EPOCH_INFO.0);
static FAST_CSSOM_EPOCH_OVERLOADS: StaticFastOverloads = StaticFastOverloads([FAST_CSSOM_EPOCH]);

fn fast_style_state_epoch(
    receiver: v8::Local<v8::Object>,
    options: &v8::fast_api::FastApiCallbackOptions,
) -> f64 {
    #[cfg(feature = "native-entry-profile")]
    crate::native_entry_profile::record(|| "fast:style_state_epoch".to_owned());
    #[cfg(test)]
    FAST_STYLE_STATE_EPOCH_CALLS.with(|calls| calls.set(calls.get() + 1));
    fast_dom_value(receiver, options, "fast_style_state_epoch", 0.0, |_, _| {
        STYLE_STATE_EPOCH.with(|epoch| epoch.get() as f64)
    })
}

#[cfg(test)]
thread_local! {
    static FAST_STYLE_STATE_EPOCH_CALLS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

static FAST_STYLE_STATE_EPOCH_ARGS: [v8::fast_api::CTypeInfo; 2] = [
    v8::fast_api::Type::V8Value.as_info(),
    v8::fast_api::Type::CallbackOptions.as_info(),
];
static FAST_STYLE_STATE_EPOCH_INFO: StaticFastInfo =
    StaticFastInfo(v8::fast_api::CFunctionInfo::new(
        v8::fast_api::Type::Float64.as_info(),
        &FAST_STYLE_STATE_EPOCH_ARGS,
        v8::fast_api::Int64Representation::Number,
    ));
const FAST_STYLE_STATE_EPOCH: v8::fast_api::CFunction =
    v8::fast_api::CFunction::new(fast_style_state_epoch as _, &FAST_STYLE_STATE_EPOCH_INFO.0);
static FAST_STYLE_STATE_EPOCH_OVERLOADS: StaticFastOverloads =
    StaticFastOverloads([FAST_STYLE_STATE_EPOCH]);

fn fast_cssom_structure_epoch(
    receiver: v8::Local<v8::Object>,
    options: &v8::fast_api::FastApiCallbackOptions,
) -> f64 {
    #[cfg(feature = "native-entry-profile")]
    crate::native_entry_profile::record(|| "fast:cssom_structure_epoch".to_owned());
    #[cfg(test)]
    FAST_CSSOM_STRUCTURE_EPOCH_CALLS.with(|calls| calls.set(calls.get() + 1));
    fast_dom_value(
        receiver,
        options,
        "fast_cssom_structure_epoch",
        0.0,
        |_, _| CSSOM_STRUCTURE_EPOCH.with(|epoch| epoch.get() as f64),
    )
}

#[cfg(test)]
thread_local! {
    static FAST_CSSOM_STRUCTURE_EPOCH_CALLS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

static FAST_CSSOM_STRUCTURE_EPOCH_ARGS: [v8::fast_api::CTypeInfo; 2] = [
    v8::fast_api::Type::V8Value.as_info(),
    v8::fast_api::Type::CallbackOptions.as_info(),
];
static FAST_CSSOM_STRUCTURE_EPOCH_INFO: StaticFastInfo =
    StaticFastInfo(v8::fast_api::CFunctionInfo::new(
        v8::fast_api::Type::Float64.as_info(),
        &FAST_CSSOM_STRUCTURE_EPOCH_ARGS,
        v8::fast_api::Int64Representation::Number,
    ));
const FAST_CSSOM_STRUCTURE_EPOCH: v8::fast_api::CFunction = v8::fast_api::CFunction::new(
    fast_cssom_structure_epoch as _,
    &FAST_CSSOM_STRUCTURE_EPOCH_INFO.0,
);
static FAST_CSSOM_STRUCTURE_EPOCH_OVERLOADS: StaticFastOverloads =
    StaticFastOverloads([FAST_CSSOM_STRUCTURE_EPOCH]);

fn el_query_selector_all<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue,
) {
    let _dom = DomScope::for_object(scope, args.this());
    let Some(h) = receiver_handle(scope, &args, &[1, 11]) else {
        return;
    };
    let Some(selector) = selector_argument(scope, &args, h, "querySelectorAll") else {
        return;
    };
    let h = selector.node;
    let sel = selector.text();
    let units = selector.units.as_slice();
    let unit_path = selector.unit_path;
    let handles = with_tree(|t| {
        if unit_path {
            t.query_selector_all_from_units(h, units).to_vec()
        } else {
            NodeRef::new(t, h)
                .query_selector_all(sel)
                .into_iter()
                .map(|n| n.handle())
                .collect::<Vec<_>>()
        }
    })
    .unwrap_or_default();
    let arr = node_array(scope, handles);
    rv.set(arr.into());
}

// ---- element accessors -----------------------------------------------------------------------
// Getter sig: (scope, name, PropertyCallbackArguments, ReturnValue<Value>).
// Setter sig: (scope, name, Local<Value>, PropertyCallbackArguments, ReturnValue<()>).

fn get_tag_name(
    scope: &mut v8::PinScope,
    _name: v8::Local<v8::Name>,
    args: v8::PropertyCallbackArguments,
    mut rv: v8::ReturnValue<v8::Value>,
) {
    let (_dom, h) = enter_holder(scope, &args);
    let tag = with_tree(|t| t.tag_name_utf16(h))
        .flatten()
        .unwrap_or_default();
    rv.set(unit_string(scope, &tag).into());
}

fn get_text_content(
    scope: &mut v8::PinScope,
    _name: v8::Local<v8::Name>,
    args: v8::PropertyCallbackArguments,
    mut rv: v8::ReturnValue<v8::Value>,
) {
    let (_dom, h) = enter_holder(scope, &args);
    // A document's and a doctype's textContent is null and setting it does nothing
    // (https://dom.spec.whatwg.org/#dom-node-textcontent).
    if with_tree(|t| matches!(t.node_type_id(h), 9 | 10)).unwrap_or(false) {
        rv.set_null();
        return;
    }
    let txt = with_tree(|t| t.text_content_utf16(h)).unwrap_or_default();
    rv.set(unit_string(scope, &txt).into());
}

fn set_text_content<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    _name: v8::Local<'s, v8::Name>,
    value: v8::Local<'s, v8::Value>,
    args: v8::PropertyCallbackArguments<'s>,
    _rv: v8::ReturnValue<()>,
) {
    let (_dom, h) = enter_holder(scope, &args);
    // textContent is a nullable DOMString: undefined converts to null before
    // Trusted Types processing, just like an explicit null.
    let value = if value.is_undefined() {
        v8::null(scope).into()
    } else {
        value
    };
    let Some(units) = trusted_types::script_units(scope, args.holder(), value, "textContent", true)
    else {
        return;
    };
    if with_tree(|t| matches!(t.node_type_id(h), 9 | 10)).unwrap_or(false) {
        return;
    }
    let txt = String::from_utf16_lossy(&units);
    if !dom_mutations::disconnect_for_removal(scope, args.holder(), false) {
        return;
    }
    let _current_owner = DomScope::for_object(scope, args.holder());
    let h = handle_of(scope, args.holder()).expect("retained text target");
    html_popover::attribute_node_change(scope, h, Some(&txt));
    if with_tree(|tree| matches!(tree.node_type_id(h), 3 | 4 | 7 | 8)).unwrap_or(false) {
        range_live::replacing_data(scope, h, 0, character_units(h).len(), units.len());
    } else {
        range_live::replacing_children(scope, h);
    }
    set_character_data_units(h, &units);
    element_relations::attribute_node_changed(scope, h);
    css_policy::invalidate_sheet(h);
}

fn get_id(
    scope: &mut v8::PinScope,
    _name: v8::Local<v8::Name>,
    args: v8::PropertyCallbackArguments,
    mut rv: v8::ReturnValue<v8::Value>,
) {
    let (_dom, h) = enter_holder(scope, &args);
    let id = with_tree(|t| t.get_attribute_utf16(h, "id"))
        .flatten()
        .unwrap_or_default();
    rv.set(unit_string(scope, &id).into());
}

fn set_id(
    scope: &mut v8::PinScope,
    _name: v8::Local<v8::Name>,
    value: v8::Local<v8::Value>,
    args: v8::PropertyCallbackArguments,
    _rv: v8::ReturnValue<()>,
) {
    let (_dom, h) = enter_holder(scope, &args);
    let Some(v) = dom_units(scope, value) else {
        return;
    };
    with_tree_mut(|t| t.set_attribute_utf16(h, "id", &v));
    let node = wrap(scope, h);
    element_relations::attribute_changed(scope, node, "id");
}

fn get_class_name(
    scope: &mut v8::PinScope,
    _name: v8::Local<v8::Name>,
    args: v8::PropertyCallbackArguments,
    mut rv: v8::ReturnValue<v8::Value>,
) {
    let (_dom, h) = enter_holder(scope, &args);
    let c = with_tree(|t| t.get_attribute_utf16(h, "class"))
        .flatten()
        .unwrap_or_default();
    rv.set(unit_string(scope, &c).into());
}

fn set_class_name(
    scope: &mut v8::PinScope,
    _name: v8::Local<v8::Name>,
    value: v8::Local<v8::Value>,
    args: v8::PropertyCallbackArguments,
    _rv: v8::ReturnValue<()>,
) {
    let (_dom, h) = enter_holder(scope, &args);
    let Some(v) = dom_units(scope, value) else {
        return;
    };
    with_tree_mut(|t| t.set_attribute_utf16(h, "class", &v));
}

// `element.contentEditable` IDL property — reflects the `contenteditable` content attribute as the
// enumerated string 'true' | 'false' | 'plaintext-only' | 'inherit'. Lexical reads this property
// (NOT the attribute) to decide the root is editable and to wire up its beforeinput pipeline; with
// it missing (undefined) Lexical treats the editor as non-editable and never emits onChange.
fn get_content_editable(
    scope: &mut v8::PinScope,
    _name: v8::Local<v8::Name>,
    args: v8::PropertyCallbackArguments,
    mut rv: v8::ReturnValue<v8::Value>,
) {
    let (_dom, h) = enter_holder(scope, &args);
    let attr =
        with_tree(|tree| tree.get_attribute(h, "contenteditable").map(str::to_owned)).flatten();
    let out = match attr.as_deref() {
        Some("") | Some("true") => "true",
        Some("false") => "false",
        Some("plaintext-only") => "plaintext-only",
        _ => "inherit",
    };
    // invariant: one of four engine literals, far below V8's string length limit
    rv.set(v8::String::new(scope, out).unwrap().into());
}

// `element.isContentEditable` — true when the element itself is editable (contenteditable=""|"true")
// or it inherits editability from an ancestor.

fn get_parent_node(
    scope: &mut v8::PinScope,
    _name: v8::Local<v8::Name>,
    args: v8::PropertyCallbackArguments,
    mut rv: v8::ReturnValue<v8::Value>,
) {
    let (_dom, h) = enter_holder(scope, &args);
    let found = with_tree(|t| NodeRef::new(t, h).parent().map(|x| x.handle())).flatten();
    let v = wrap_opt(scope, found);
    rv.set(v);
}

fn get_first_child(
    scope: &mut v8::PinScope,
    _name: v8::Local<v8::Name>,
    args: v8::PropertyCallbackArguments,
    mut rv: v8::ReturnValue<v8::Value>,
) {
    let (_dom, h) = enter_holder(scope, &args);
    let found = with_tree(|t| NodeRef::new(t, h).first_child().map(|x| x.handle())).flatten();
    let v = wrap_opt(scope, found);
    rv.set(v);
}

fn get_next_sibling(
    scope: &mut v8::PinScope,
    _name: v8::Local<v8::Name>,
    args: v8::PropertyCallbackArguments,
    mut rv: v8::ReturnValue<v8::Value>,
) {
    let (_dom, h) = enter_holder(scope, &args);
    let found = with_tree(|t| NodeRef::new(t, h).next_sibling().map(|x| x.handle())).flatten();
    let v = wrap_opt(scope, found);
    rv.set(v);
}

// ---- events: real dispatch (addEventListener/removeEventListener/dispatchEvent) --------------
// React attaches one delegated listener at the root container and relies on bubbling; fireEvent /
// userEvent call `node.dispatchEvent(new Event(type, {bubbles:true}))`. So we store JS listeners
// per (handle, type) and walk target→ancestors firing them, with target/currentTarget set on the
// event object (the `Event` class lives in the JS bootstrap).

thread_local! {
    /// (node handle, event type) → registered JS listeners (function, capture-phase flag).
    static LISTENERS: RefCell<HashMap<(Handle, String), Vec<event_listeners::Listener>>> = RefCell::new(HashMap::new());
}

/// How a reported listener was registered.
#[cfg(feature = "host-internals")]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ListenerSource {
    /// Registered through a genuine `addEventListener` call.
    AddEventListener,
    /// A JS-property-assigned `on*` handler (`el.onclick = fn`) with no content attribute
    /// backing it. The setter registers a wrapper listener in the host table marked
    /// `inline_handler`; when no `onclick="…"` content-attribute source is recorded for it, the
    /// accessor reports it here. An `on*` wrapper that DOES have a content-attribute source is
    /// excluded from the accessor entirely (the embedder reads attribute handlers separately),
    /// so no reported entry is ever double-counted.
    Property,
}

/// A host-internals read of ONE live event listener the binding tracks: the event type, the
/// three observable flags, and how it was registered, with NO function identity, id, signal
/// or node — nothing that could leak a callback handle or its source text. Exposed publicly
/// from [`host_internals`].
#[cfg(feature = "host-internals")]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ListenerInfo {
    pub event_type: String,
    pub capture: bool,
    pub passive: bool,
    pub once: bool,
    pub source: ListenerSource,
}

/// All LIVE listeners registered on `handle` (one [`ListenerInfo`] per listener, so the caller
/// can count), gathered across every event type keyed on that handle. Listeners pending
/// removal (`removed == true`) are excluded. Deterministic: sorted by (event type, then the
/// binding's listener id, which is not exposed). Backs [`host_internals::listeners_for`].
#[cfg(feature = "host-internals")]
pub(crate) fn listeners_for_handle(handle: Handle) -> Vec<ListenerInfo> {
    LISTENERS.with(|listeners| {
        let listeners = listeners.borrow();
        let mut rows: Vec<(u32, ListenerInfo)> = Vec::new();
        for ((node, ty), list) in listeners.iter() {
            if *node != handle {
                continue;
            }
            for listener in list {
                if listener.removed.get() {
                    continue;
                }
                let Some(source) = listener_info_source(*node, ty, listener.inline_handler) else {
                    continue;
                };
                rows.push((
                    listener.id,
                    ListenerInfo {
                        event_type: ty.clone(),
                        capture: listener.capture,
                        passive: listener.passive,
                        once: listener.once,
                        source,
                    },
                ));
            }
        }
        rows.sort_by(|a, b| a.1.event_type.cmp(&b.1.event_type).then(a.0.cmp(&b.0)));
        rows.into_iter().map(|(_, info)| info).collect()
    })
}

/// How a live listener on `node` for event `ty` is sourced, or `None` when the accessor must
/// exclude it. A genuine `addEventListener` is always [`ListenerSource::AddEventListener`]. A
/// GlobalEventHandlers `on*` wrapper (`inline_handler`) is [`ListenerSource::Property`] when no
/// `on{ty}` content-attribute source is recorded for the node, and excluded (returns `None`)
/// when one is — the embedder reads content-attribute handlers statically elsewhere, so an
/// attribute-derived wrapper must be neither relabelled Property nor double-reported.
#[cfg(feature = "host-internals")]
fn listener_info_source(node: Handle, ty: &str, inline_handler: bool) -> Option<ListenerSource> {
    if !inline_handler {
        return Some(ListenerSource::AddEventListener);
    }
    if event_handlers::has_attribute_source(node, &format!("on{ty}")) {
        return None;
    }
    Some(ListenerSource::Property)
}

/// The whole live listener table grouped by node handle: every handle that has at least one
/// live listener maps to its [`ListenerInfo`]s (same ordering as [`listeners_for_handle`]). A
/// handle whose listeners are all pending removal does not appear. Backs
/// [`host_internals::listeners_summary`].
#[cfg(feature = "host-internals")]
pub(crate) fn listeners_summary_table() -> HashMap<Handle, Vec<ListenerInfo>> {
    LISTENERS.with(|listeners| {
        let listeners = listeners.borrow();
        let mut rows: HashMap<Handle, Vec<(u32, ListenerInfo)>> = HashMap::new();
        for ((node, ty), list) in listeners.iter() {
            for listener in list {
                if listener.removed.get() {
                    continue;
                }
                let Some(source) = listener_info_source(*node, ty, listener.inline_handler) else {
                    continue;
                };
                rows.entry(*node).or_default().push((
                    listener.id,
                    ListenerInfo {
                        event_type: ty.clone(),
                        capture: listener.capture,
                        passive: listener.passive,
                        once: listener.once,
                        source,
                    },
                ));
            }
        }
        rows.into_iter()
            .map(|(handle, mut list)| {
                list.sort_by(|a, b| a.1.event_type.cmp(&b.1.event_type).then(a.0.cmp(&b.0)));
                (handle, list.into_iter().map(|(_, info)| info).collect())
            })
            .collect()
    })
}

fn get_prop<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    object: v8::Local<v8::Object>,
    name: &str,
) -> Option<v8::Local<'s, v8::Value>> {
    let key = v8::String::new(scope, name)?;
    object.get(scope, key.into())
}
fn listener_options<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: &v8::FunctionCallbackArguments,
    remove: bool,
) -> Option<v8::Local<'s, v8::Object>> {
    if args.length() < 2 {
        let message =
            v8::String::new(scope, "Event listener registration requires 2 arguments").unwrap();
        let error = v8::Exception::type_error(scope, message);
        scope.throw_exception(error);
        return None;
    }
    let top = with_tree(|tree| {
        handle_of(scope, args.this()).is_some_and(|node| {
            if tree.node_type_id(node) == 9 {
                return true;
            }
            let document_element = tree
                .children(tree.root())
                .into_iter()
                .find(|&child| tree.node_type_id(child) == 1);
            let body = document_element.and_then(|element| {
                tree.children(element).into_iter().find(|&child| {
                    tree.namespace_id(child) == 0
                        && matches!(tree.local_name(child), Some("body" | "frameset"))
                })
            });
            document_element == Some(node) || body == Some(node)
        })
    })
    .unwrap_or(false);
    event_listeners::options(scope, args, remove, top)
}
fn el_add_event_listener<'s, 'i>(
    scope: &mut v8::PinScope<'s, 'i>,
    args: v8::FunctionCallbackArguments<'s>,
    _rv: v8::ReturnValue,
) {
    add_event_listener_impl(scope, args, false);
}
/// The marked variant of [`el_add_event_listener`] that the GlobalEventHandlers `on*` IDL
/// setter calls (bound to JS as `__inlineHandlerAdd`). It is byte-for-byte the plain add except
/// the registered listener carries `inline_handler: true`, which only the host-internals
/// accessor reads — dispatch and removal are identical. Both the property path (`el.onclick =
/// fn`) and the lazily compiled content-attribute path install through that one setter, so both
/// come here (turbo-dom#172); the accessor then separates property from attribute by whether a
/// content-attribute source is recorded.
fn el_add_inline_handler<'s, 'i>(
    scope: &mut v8::PinScope<'s, 'i>,
    args: v8::FunctionCallbackArguments<'s>,
    _rv: v8::ReturnValue,
) {
    add_event_listener_impl(scope, args, true);
}
fn add_event_listener_impl<'s, 'i>(
    scope: &mut v8::PinScope<'s, 'i>,
    args: v8::FunctionCallbackArguments<'s>,
    inline_handler: bool,
) {
    let _dom = DomScope::for_object(scope, args.this());
    let Some(node) = receiver_handle(scope, &args, &[]) else {
        return;
    };
    let Some(options) = listener_options(scope, &args, false) else {
        return;
    };
    let ty = get_str_prop(scope, options, "type").unwrap_or_default();
    let Some(callback) = get_prop(scope, options, "callback")
        .and_then(|value| v8::Local::<v8::Object>::try_from(value).ok())
    else {
        return;
    };
    let capture = get_bool_prop(scope, options, "capture");
    let once = get_bool_prop(scope, options, "once");
    let passive = get_bool_prop(scope, options, "passive");
    let signal = get_prop(scope, options, "signal")
        .and_then(|value| v8::Local::<v8::Object>::try_from(value).ok())
        .map(|value| v8::Weak::new(scope, value));
    if signal
        .as_ref()
        .is_some_and(|signal| event_listeners::aborted(scope, signal))
    {
        return;
    }
    if ty == "unload" {
        let context = DOM_CONTEXTS
            .with(|contexts| {
                contexts
                    .borrow()
                    .get(&DOM_ID.with(std::cell::Cell::get))
                    .and_then(|context| context.to_local(scope))
            })
            .or_else(|| args.this().get_creation_context(scope));
        let Some(context) = context else {
            return;
        };
        if !event_listeners::unload_allowed(scope, context) {
            return;
        }
    }
    event_handlers::refresh(scope, node, &format!("on{ty}"));
    let duplicate = LISTENERS.with(|listeners| {
        let mut listeners = listeners.borrow_mut();
        let list = listeners.entry((node, ty.clone())).or_default();
        list.retain(|listener| !listener.removed.get());
        list.iter().any(|listener| {
            listener.capture == capture
                && dom_ownership::local(scope, &listener.callback).eq(&callback)
        })
    });
    if duplicate {
        return;
    }
    let signal_local = signal.as_ref().and_then(|signal| signal.to_local(scope));
    let Some(id) = event_listeners::own_listener(scope, args.this(), callback, signal_local) else {
        return;
    };
    let mut listener = event_listeners::Listener {
        callback: v8::Weak::new(scope, callback),
        id,
        node: v8::Weak::new(scope, args.this()),
        capture,
        once,
        passive,
        signal,
        removed: std::rc::Rc::new(std::cell::Cell::new(false)),
        abort_hook: None,
        inline_handler,
    };
    event_listeners::attach(scope, args.this(), &ty, &mut listener);
    LISTENERS.with(|listeners| {
        listeners
            .borrow_mut()
            .entry((node, ty))
            .or_default()
            .push(listener)
    });
}
fn el_remove_event_listener(
    scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    _rv: v8::ReturnValue,
) {
    let _dom = DomScope::for_object(scope, args.this());
    let Some(node) = receiver_handle(scope, &args, &[]) else {
        return;
    };
    let Some(options) = listener_options(scope, &args, true) else {
        return;
    };
    let ty = get_str_prop(scope, options, "type").unwrap_or_default();
    let Some(callback) = get_prop(scope, options, "callback")
        .and_then(|value| v8::Local::<v8::Object>::try_from(value).ok())
    else {
        return;
    };
    let capture = get_bool_prop(scope, options, "capture");
    let removed = LISTENERS.with(|listeners| {
        let mut removed = Vec::new();
        if let Some(list) = listeners.borrow_mut().get_mut(&(node, ty)) {
            list.retain(|listener| {
                let matching = listener.capture == capture
                    && dom_ownership::local(scope, &listener.callback).eq(&callback);
                if matching {
                    listener.removed.set(true);
                    removed.push(listener.clone());
                }
                !matching
            });
        }
        removed
    });
    for listener in removed {
        event_listeners::detach(scope, &listener);
    }
}

struct EventRecordAccessor(v8::Weak<v8::Function>);
struct InputCapabilityBrand(v8::Weak<v8::Function>);
struct HostEventDispatcher(v8::Weak<v8::Function>);
/// Sets an `on*` IDL attribute through the setter installed at bootstrap, never a
/// page-replaced one (turbo-dom#172).
struct InlineHandlerSetter(v8::Weak<v8::Function>);

fn event_record<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    event: v8::Local<v8::Object>,
) -> Option<v8::Local<'s, v8::Object>> {
    let context = event.get_creation_context(scope)?;
    let accessor = context.get_slot::<EventRecordAccessor>()?;
    let function = dom_ownership::local(scope, &accessor.0);
    let receiver = v8::undefined(scope).into();
    v8::Local::<v8::Object>::try_from(function.call(scope, receiver, &[event.into()])?).ok()
}

fn lookup_event_record(
    scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    mut rv: v8::ReturnValue,
) {
    let Ok(event) = v8::Local::<v8::Object>::try_from(args.get(0)) else {
        return;
    };
    if let Some(record) = event_record(scope, event) {
        rv.set(record.into());
    }
}

/// Ask the value's creation realm to check its captured host capability brand.
fn native_input_capability_brand(
    scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    mut rv: v8::ReturnValue,
) {
    let Ok(object) = v8::Local::<v8::Object>::try_from(args.get(0)) else {
        return;
    };
    let Some(context) = object.get_creation_context(scope) else {
        return;
    };
    let Some(accessor) = context.get_slot::<InputCapabilityBrand>() else {
        return;
    };
    let Some(function) = accessor.0.to_local(scope) else {
        return;
    };
    let receiver = v8::undefined(scope).into();
    if let Some(value) = function.call(scope, receiver, &[object.into()]) {
        rv.set(value);
    }
}

/// Genuine Window globals are tied to an installed DOM context, not guest prototypes.
fn is_window_native(
    scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    mut rv: v8::ReturnValue,
) {
    let valid = v8::Local::<v8::Object>::try_from(args.get(0))
        .ok()
        .and_then(|object| {
            object
                .get_creation_context(scope)
                .map(|context| (object, context))
        })
        .is_some_and(|(object, context)| {
            context.get_slot::<DomContextId>().is_some() && object == context.global(scope)
        });
    rv.set(v8::Boolean::new(scope, valid).into());
}

fn queue_microtask_run(
    scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    _rv: v8::ReturnValue,
) {
    let Ok(callback) = v8::Local::<v8::Function>::try_from(args.data()) else {
        return;
    };
    let Some(context) = callback.get_creation_context(scope) else {
        return;
    };
    let scope = &mut v8::ContextScope::new(scope, context);
    let receiver = v8::undefined(scope);
    v8::tc_scope!(let scope, scope);
    if callback.call(scope, receiver.into(), &[]).is_none() {
        if scope.has_terminated() {
            scope.rethrow();
            return;
        }
        if let Some(error) = scope.exception() {
            scope.reset();
            custom_elements::report_value(scope, error);
        }
    }
}

fn queue_microtask(
    scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    _rv: v8::ReturnValue,
) {
    let receiver = args.this();
    let valid = receiver.get_creation_context(scope).is_some_and(|context| {
        let owner = context.get_slot::<DomContextId>().map_or(0, |id| id.0);
        let registered = DOM_CONTEXTS.with(|contexts| {
            contexts
                .borrow()
                .get(&owner)
                .and_then(|entry| entry.to_local(scope))
                == Some(context)
        });
        registered && receiver == context.global(scope)
    });
    let callback = v8::Local::<v8::Function>::try_from(args.get(0));
    if !valid || callback.is_err() {
        let message = v8::String::new(scope, "Invalid queueMicrotask invocation").unwrap();
        let error = v8::Exception::type_error(scope, message);
        scope.throw_exception(error);
        return;
    }
    let callback = callback.unwrap();
    if let Some(task) = v8::Function::builder(ext!(FunctionCallback, queue_microtask_run))
        .data(callback.into())
        .build(scope)
    {
        scope.enqueue_microtask(task);
    }
}

/// Mark an engine-created event before callbacks inspect it. Script dispatch
/// always clears trust; host dispatch uses a separate private entry point.
pub fn mark_event_trusted(
    scope: &mut v8::PinScope,
    event: v8::Local<v8::Object>,
    timestamp: Option<f64>,
) {
    if let Some(record) = event_record(scope, event) {
        let yes = v8::Boolean::new(scope, true);
        set_prop(scope, record, "trusted", yes.into());
        if let Some(timestamp) = timestamp {
            let timestamp = v8::Number::new(scope, timestamp);
            set_prop(scope, record, "timeStamp", timestamp.into());
        }
    }
}

/// Dispatch an engine-originated event without invoking a guest override of
/// dispatchEvent. Only the host can obtain this dispatch capability.
pub fn dispatch_host_event(
    scope: &mut v8::PinScope,
    event: v8::Local<v8::Object>,
    target: v8::Local<v8::Object>,
) {
    // turbo-dom#151: never deliver an event (or consume the termination) while a
    // termination is pending.
    if scope.is_execution_terminating() {
        return;
    }
    if handle_of(scope, target).is_some() {
        let host = v8::Boolean::new(scope, true);
        if let Some(function) =
            v8::FunctionTemplate::builder(ext!(FunctionCallback, el_dispatch_event))
                .data(host.into())
                .constructor_behavior(v8::ConstructorBehavior::Throw)
                .build(scope)
                .get_function(scope)
        {
            function.call(scope, target.into(), &[event.into()]);
        }
    } else if let Some(context) = target.get_creation_context(scope) {
        if let Some(dispatcher) = context.get_slot::<HostEventDispatcher>() {
            let function = dom_ownership::local(scope, &dispatcher.0);
            let receiver = v8::undefined(scope).into();
            function.call(scope, receiver, &[event.into(), target.into()]);
        }
    }
}

/// [`dispatch_host_event`], returning the DOM dispatch's legacy-output-did-listeners-throw flag:
/// whether a listener (or event handler) invoked by this dispatch threw. The exception is
/// reported either way, like Chrome 156: a trusted, cancelable `ErrorEvent` at the listener's
/// window, before the next listener runs (turbo-dom#301). Listeners of
/// events dispatched from inside the listeners (nested dispatches) do not count. IndexedDB
/// aborts the transaction when a request's `success` / `error` listener threw
/// ("Uncaught exception in event handler.", turbo-surf#148).
pub fn dispatch_host_event_did_listeners_throw(
    scope: &mut v8::PinScope,
    event: v8::Local<v8::Object>,
    target: v8::Local<v8::Object>,
) -> bool {
    let Some(record) = event_record(scope, event) else {
        dispatch_host_event(scope, event, target);
        return false;
    };
    let no = v8::Boolean::new(scope, false);
    set_prop(scope, record, "threw", no.into());
    dispatch_host_event(scope, event, target);
    get_bool_prop(scope, record, "threw")
}

/// Dispatch a fresh host event and distinguish failure from listener errors.
/// Returns `None` if the private record or dispatcher is unavailable, the
/// dispatch fails, or the host-dispatch mark is not set.
pub fn dispatch_host_event_checked(
    scope: &mut v8::PinScope,
    event: v8::Local<v8::Object>,
    target: v8::Local<v8::Object>,
) -> Option<bool> {
    dispatch_checked(scope, event, target, false)
}

fn dispatch_checked(
    scope: &mut v8::PinScope,
    event: v8::Local<v8::Object>,
    target: v8::Local<v8::Object>,
    touch_button: bool,
) -> Option<bool> {
    if scope.is_execution_terminating() {
        return None;
    }
    let record = event_record(scope, event)?;
    let trusted_key = v8::String::new(scope, "trusted")?;
    if !record.get(scope, trusted_key.into())?.is_false() {
        return None;
    }
    let threw_key = v8::String::new(scope, "threw")?;
    let no = v8::Boolean::new(scope, false);
    if record.set(scope, threw_key.into(), no.into()) != Some(true) {
        return None;
    }
    if handle_of(scope, target).is_some() {
        let host = v8::Boolean::new(scope, true);
        let function = v8::FunctionTemplate::builder(ext!(FunctionCallback, el_dispatch_event))
            .data(host.into())
            .constructor_behavior(v8::ConstructorBehavior::Throw)
            .build(scope)
            .get_function(scope)?;
        let clip = v8::Boolean::new(scope, touch_button);
        function.call(scope, target.into(), &[event.into(), clip.into()])?;
    } else {
        let context = target.get_creation_context(scope)?;
        if target != context.global(scope) {
            return None;
        }
        let dispatcher = context.get_slot::<HostEventDispatcher>()?;
        let function = dispatcher.0.to_local(scope)?;
        let receiver = v8::undefined(scope);
        function.call(scope, receiver.into(), &[event.into(), target.into()])?;
    }
    if scope.is_execution_terminating() || !record.get(scope, trusted_key.into())?.is_true() {
        return None;
    }
    let threw = record.get(scope, threw_key.into())?;
    threw.is_boolean().then(|| threw.is_true())
}

/// Report a host callback exception to the current Window's error handler.
/// Embedders should call this only after clearing the caught V8 exception.
pub fn report_host_exception(scope: &mut v8::PinScope, error: v8::Local<v8::Value>) {
    if !scope.is_execution_terminating() {
        custom_elements::report_value(scope, error);
    }
}

/// turbo-dom#484 timer regression: bracket an engine-task entry so the
/// per-listener microtask drain fires for a dispatch inside `callback` even
/// when it looks like a page-script `target.dispatchEvent` (Chrome 156's HTML
/// "clean up after running a callback" — the realm IS at the top of the
/// script settings stack while the engine itself runs the task). Embeddings
/// (surf's `__runLocalTimers`, V8-native AbortSignal.timeout fire path) wrap
/// their timer callback invocations with this. Without it, V8-native
/// `AbortSignal.timeout(0)` listeners batch their microtasks at the end of
/// the task instead of interleaving per listener (surf oracle
/// `abort_signal_any_and_timeout_match_chrome156`).
///
/// `callback` receives no arguments; its return value is propagated. The JS
/// hook wraps the call in try/finally so the counter is always restored (a
/// throwing callback rethrows here).
///
/// Enter this scope at every native task-to-callback handoff, including timers
/// owned by an embedding runtime rather than the page's `setTimeout` runner.
/// A retained callback that invokes `AbortController.abort` needs the bracket
/// during that invocation: checkpointing only after it returns cannot interleave
/// its listeners. Page-originated aborts must remain outside the bracket.
pub fn engine_task_scope<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    callback: v8::Local<v8::Function>,
) -> Option<v8::Local<'s, v8::Value>> {
    if scope.is_execution_terminating() {
        return None;
    }
    let context = scope.get_current_context();
    let scope_fn = context.get_slot::<EngineTaskScope>()?;
    let function = dom_ownership::local(scope, &scope_fn.0);
    let receiver = v8::undefined(scope).into();
    function.call(scope, receiver, &[callback.into()])
}

/// Enter or leave an engine-delivered callback on a non-DOM target.
pub fn event_callback_state(
    scope: &mut v8::PinScope,
    event: v8::Local<v8::Object>,
    target: v8::Local<v8::Object>,
    active: bool,
) {
    let Some(record) = event_record(scope, event) else {
        return;
    };
    let flag = v8::Boolean::new(scope, active);
    let phase = v8::Integer::new(scope, if active { 2 } else { 0 });
    let current: v8::Local<v8::Value> = if active {
        target.into()
    } else {
        v8::null(scope).into()
    };
    let values = if active {
        vec![target.into()]
    } else {
        Vec::new()
    };
    let path = v8::Array::new_with_elements(scope, &values);
    if active {
        set_prop(scope, record, "target", target.into());
        let trusted = v8::Boolean::new(scope, true);
        set_prop(scope, record, "trusted", trusted.into());
    }
    set_prop(scope, record, "currentTarget", current);
    set_prop(scope, record, "eventPhase", phase.into());
    set_prop(scope, record, "path", path.into());
    set_prop(scope, record, "dispatching", flag.into());
    if !active {
        for key in ["stop", "stopImmediate"] {
            set_prop(scope, record, key, flag.into());
        }
    }
}

struct EventPathContext<'s> {
    related_value: Option<v8::Local<'s, v8::Value>>,
    related_node: Option<Handle>,
    path_entries: Vec<EventPathEntry>,
    window: Option<v8::Local<'s, v8::Object>>,
    skip: bool,
    shadow: bool,
}

fn build_event_path<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    record: v8::Local<'s, v8::Object>,
    target: Handle,
    ty: &str,
) -> EventPathContext<'s> {
    let composed = get_bool_prop(scope, record, "composed");
    let related_value =
        get_prop(scope, record, "relatedTarget").filter(|value| !value.is_null_or_undefined());
    let related_node = related_value
        .and_then(|value| v8::Local::<v8::Object>::try_from(value).ok())
        .and_then(|object| handle_of(scope, object));
    let path_entries = event_path(scope, target, ty, composed, related_node);
    let window = path_entries
        .iter()
        .any(|entry| entry.node.is_none())
        .then(|| event_listeners::window(scope))
        .flatten();
    let path_entries: Vec<EventPathEntry> = path_entries
        .into_iter()
        .filter(|entry| entry.node.is_some() || window.is_some())
        .collect();
    let skip = related_node.is_some_and(|related| {
        related != target
            && with_tree(|tree| shadow_html::retarget(tree, related, target)) == Some(target)
    });
    let shadow = with_tree(|tree| {
        path_entries
            .iter()
            .any(|entry| entry.node.is_some_and(|node| tree.is_shadow_root(node)))
    })
    .unwrap_or(false);
    EventPathContext {
        related_value,
        related_node,
        path_entries,
        window,
        skip,
        shadow,
    }
}

fn validate_dispatch_event<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    event: v8::Local<'s, v8::Value>,
) -> Option<(v8::Local<'s, v8::Object>, v8::Local<'s, v8::Object>, String)> {
    let Ok(event_obj) = v8::Local::<v8::Object>::try_from(event) else {
        let message = v8::String::new(scope, "dispatchEvent requires an Event").unwrap();
        let error = v8::Exception::type_error(scope, message);
        scope.throw_exception(error);
        return None;
    };
    let Some(record) = event_record(scope, event_obj) else {
        let message = v8::String::new(scope, "Argument must be an Event").unwrap();
        let error = v8::Exception::type_error(scope, message);
        scope.throw_exception(error);
        return None;
    };
    let ty = get_str_prop(scope, record, "type").unwrap_or_default();
    if get_prop(scope, record, "initialized").is_some_and(|value| value.is_false())
        || get_bool_prop(scope, record, "dispatching")
    {
        throw_dom_error(
            scope,
            "InvalidStateError",
            "The event is already being dispatched or uninitialized",
        );
        return None;
    }
    Some((event_obj, record, ty))
}

fn run_dispatch_phases(
    scope: &mut v8::PinScope,
    record: v8::Local<v8::Object>,
    event_obj: v8::Local<v8::Object>,
    path_entries: &[EventPathEntry],
    bubbles: bool,
    terminated: &std::cell::Cell<bool>,
    fire: &mut dyn FnMut(&mut v8::PinScope, usize, bool, bool) -> bool,
    set_targets: &dyn Fn(&mut v8::PinScope, usize),
) {
    let reached_target = run_capture_phase(
        scope,
        record,
        event_obj,
        path_entries,
        terminated,
        fire,
        set_targets,
    );
    run_bubble_phase(
        scope,
        record,
        event_obj,
        path_entries,
        bubbles,
        reached_target,
        terminated,
        fire,
        set_targets,
    );
}

/// Capture phase: fire listeners from the outermost ancestor toward the target. Returns
/// whether the target was actually reached (`stop` or termination can short-circuit).
fn run_capture_phase(
    scope: &mut v8::PinScope,
    record: v8::Local<v8::Object>,
    event_obj: v8::Local<v8::Object>,
    path_entries: &[EventPathEntry],
    terminated: &std::cell::Cell<bool>,
    fire: &mut dyn FnMut(&mut v8::PinScope, usize, bool, bool) -> bool,
    set_targets: &dyn Fn(&mut v8::PinScope, usize),
) -> bool {
    let mut reached_target = false;
    for index in (0..path_entries.len()).rev() {
        let entry = path_entries[index];
        if terminated.get() || get_bool_prop(scope, record, "stop") {
            break;
        }
        reached_target |= index == 0;
        set_targets(scope, index);
        match entry.node {
            None => event_listeners::phase(scope, event_obj, true),
            Some(_) => {
                fire(scope, index, true, entry.adjusted.is_some());
            }
        }
    }
    reached_target
}

/// Bubble phase: fire listeners from the target back out. Non-adjusted ancestors are visited
/// only when the event bubbles.
#[allow(clippy::too_many_arguments)]
fn run_bubble_phase(
    scope: &mut v8::PinScope,
    record: v8::Local<v8::Object>,
    event_obj: v8::Local<v8::Object>,
    path_entries: &[EventPathEntry],
    bubbles: bool,
    reached_target: bool,
    terminated: &std::cell::Cell<bool>,
    fire: &mut dyn FnMut(&mut v8::PinScope, usize, bool, bool) -> bool,
    set_targets: &dyn Fn(&mut v8::PinScope, usize),
) {
    for (index, entry) in path_entries.iter().copied().enumerate() {
        if terminated.get() || !reached_target || get_bool_prop(scope, record, "stop") {
            break;
        }
        if index != 0 && entry.adjusted.is_none() && !bubbles {
            continue;
        }
        set_targets(scope, index);
        match entry.node {
            None => event_listeners::phase(scope, event_obj, false),
            Some(_) => {
                fire(scope, index, false, entry.adjusted.is_some());
            }
        }
    }
}

fn finalize_dispatch_targets(
    scope: &mut v8::PinScope,
    record: v8::Local<v8::Object>,
    path_entries: &[EventPathEntry],
    related_value: Option<v8::Local<v8::Value>>,
    clear: bool,
    set_targets: &dyn Fn(&mut v8::PinScope, usize),
) {
    let Some(index) = path_entries
        .iter()
        .rposition(|entry| entry.adjusted.is_some())
    else {
        return;
    };
    set_targets(scope, index);
    if clear {
        let null = v8::null(scope);
        set_prop(scope, record, "target", null.into());
        if related_value.is_some() {
            set_prop(scope, record, "adjustedRelatedTarget", null.into());
        }
    }
}

/// An event path is fixed before listeners run. Keep its genuine wrappers, not raw
/// source-owner handles: adoption plus collection may reclaim those old aliases.
struct RetainedEventEntry<'s> {
    node: Option<v8::Local<'s, v8::Object>>,
    adjusted: Option<v8::Local<'s, v8::Object>>,
    related: Option<v8::Local<'s, v8::Object>>,
    closed_scope: Option<usize>,
    in_shadow_tree: bool,
}
struct ClosedEventScope {
    parent: Option<usize>,
    depth: usize,
}
struct RetainedEventPath<'s> {
    entries: Vec<RetainedEventEntry<'s>>,
    scopes: Vec<ClosedEventScope>,
    clear: bool,
}
// Memoize physical tree roots across one retained event path. This avoids walking
// the same deep ancestor chain for each listener target.
fn cached_event_tree_root(
    tree: &Tree,
    node: Handle,
    roots: &mut HashMap<Handle, Handle>,
) -> Handle {
    let mut current = node;
    let mut visited = Vec::new();
    let root = loop {
        if let Some(root) = roots.get(&current) {
            break *root;
        }
        visited.push(current);
        match tree.parent(current) {
            Some(parent) => current = parent,
            None => break current,
        }
    };
    for node in visited {
        roots.insert(node, root);
    }
    root
}
fn closed_event_scope(
    first: Handle,
    cache: &mut HashMap<Handle, Option<usize>>,
    scopes: &mut Vec<ClosedEventScope>,
    roots: &mut HashMap<Handle, Handle>,
) -> Option<usize> {
    with_tree(|tree| {
        let mut root = first;
        let mut lineage = Vec::new();
        let mut parent = loop {
            if let Some(scope) = cache.get(&root) {
                break *scope;
            }
            if !tree.is_shadow_root(root) {
                cache.insert(root, None);
                break None;
            }
            let closed = DOM.with(|dom| {
                dom.borrow()
                    .as_ref()
                    .and_then(|dom| dom.shadow_modes.get(&root))
                    .is_some_and(|mode| mode == "closed")
            });
            lineage.push((root, closed));
            let host = tree
                .shadow_host(root)
                .expect("a genuine shadow root retains its host");
            root = cached_event_tree_root(tree, host, roots);
        };
        for (root, closed) in lineage.into_iter().rev() {
            if closed {
                let depth = parent.map_or(0, |index| scopes[index].depth + 1);
                let index = scopes.len();
                scopes.push(ClosedEventScope { parent, depth });
                parent = Some(index);
            }
            cache.insert(root, parent);
        }
        cache[&first]
    })
    .flatten()
}
fn retained_event_visible(path: &RetainedEventPath, item: usize, current: usize) -> bool {
    let Some(wanted) = path.entries[item].closed_scope else {
        return true;
    };
    let depth = path.scopes[wanted].depth;
    let mut current = path.entries[current].closed_scope;
    while let Some(scope) = current {
        if scope == wanted {
            return true;
        }
        if path.scopes[scope].depth <= depth {
            return false;
        }
        current = path.scopes[scope].parent;
    }
    false
}
fn retain_event_path<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    entries: &[EventPathEntry],
    shadow: bool,
) -> RetainedEventPath<'s> {
    // Only shadow paths build a temporary tree-scope index. The retained snapshot
    // stores entries plus distinct enclosing closed scopes: each entry points to
    // its innermost scope, sharing ancestors even beyond a noncomposed path.
    // No DOM traversal or visibility matrix survives into callbacks.
    let mut scopes = Vec::new();
    let mut cache = HashMap::new();
    let mut roots = HashMap::new();
    let nodes = entries
        .iter()
        .map(|entry| {
            let node = entry.node.map(|handle| wrap(scope, handle));
            let adjusted = entry.adjusted.map(|handle| {
                if Some(handle) == entry.node {
                    node.expect("same path node")
                } else {
                    wrap(scope, handle)
                }
            });
            let related = entry.related.map(|handle| {
                if Some(handle) == entry.node {
                    node.expect("same path node")
                } else if Some(handle) == entry.adjusted {
                    adjusted.expect("same adjusted node")
                } else {
                    wrap(scope, handle)
                }
            });
            let root = if shadow {
                entry.node.and_then(|node| {
                    with_tree(|tree| cached_event_tree_root(tree, node, &mut roots))
                })
            } else {
                None
            };
            let closed_scope =
                root.and_then(|root| closed_event_scope(root, &mut cache, &mut scopes, &mut roots));
            RetainedEventEntry {
                node,
                adjusted,
                related,
                closed_scope,
                in_shadow_tree: root.is_some_and(|root| {
                    with_tree(|tree| tree.is_shadow_root(root)).unwrap_or(false)
                }),
            }
        })
        .collect::<Vec<_>>();
    let clear = entries
        .iter()
        .rev()
        .find(|entry| entry.adjusted.is_some())
        .is_some_and(|entry| {
            with_tree(|tree| {
                [entry.adjusted, entry.related]
                    .into_iter()
                    .flatten()
                    .any(|node| tree.is_shadow_root(shadow_html::tree_root(tree, node)))
            })
            .unwrap_or(false)
        });
    RetainedEventPath {
        entries: nodes,
        scopes,
        clear,
    }
}

struct ClickActivation {
    activation_target: Option<Handle>,
    #[cfg(feature = "host-internals")]
    hyperlink_target: Option<Handle>,
    checked_target: Handle,
    click_check: Option<CheckKind>,
    check_snapshot: Option<Vec<(Handle, bool)>>,
    check_was: Option<bool>,
    indeterminate_was: Option<bool>,
}

/// PRE-CLICK ACTIVATION: a checkbox/radio toggles `checked` BEFORE the click listeners run (per
/// the activation-behavior spec), so React's ChangeEventPlugin — which detects checkbox change on
/// the `click` event by reading node.checked — sees the new value. Reverted below if the click is
/// canceled. `change`/`input` DOM events fire afterward (also below).
/// Only a MouseEvent click has an activation target (the target or a bubbling ancestor).
fn begin_click_activation(
    scope: &mut v8::PinScope,
    event_obj: v8::Local<v8::Object>,
    target: Handle,
    ty: &str,
) -> ClickActivation {
    let activation_target = if ty == "click" {
        html_invokers::activation_target(scope, event_obj, target)
    } else {
        None
    };
    #[cfg(feature = "host-internals")]
    let hyperlink_target = hyperlink_activation::target(scope, event_obj, activation_target);
    let checked_target = activation_target.unwrap_or(target);
    let click_check = activation_target.and_then(checkable_kind);
    let check_snapshot = click_check.map(|_| form_checked_state::snapshot(checked_target));
    let check_was = click_check.map(|_| form_checked_state::checked(checked_target));
    let indeterminate_was = (click_check == Some(CheckKind::Checkbox))
        .then(|| input_members::pre_activation(checked_target));
    if let (Some(kind), Some(was)) = (click_check, check_was) {
        let next = if kind == CheckKind::Radio { true } else { !was };
        form_checked_state::set(checked_target, next);
    }
    ClickActivation {
        activation_target,
        #[cfg(feature = "host-internals")]
        hyperlink_target,
        checked_target,
        click_check,
        check_snapshot,
        check_was,
        indeterminate_was,
    }
}

/// DEFAULT ACTION: a non-prevented click on a submit control fires the form's `submit` event
/// (jsdom does this natively; userEvent/fireEvent.click rely on it for form submission).
fn dispatch_default_submission(
    scope: &mut v8::PinScope,
    not_prevented: bool,
    activation_target: Option<Handle>,
) {
    let submission_blocked = DOM.with(|dom| {
        dom.borrow()
            .as_ref()
            .is_some_and(|dom| dom.form_submission_blocked)
    });
    let submitter = activation_target
        .filter(|&node| is_submit_control(node) && !html_invokers::disabled_control(node));
    let (true, Some(submitter), false) = (not_prevented, submitter, submission_blocked) else {
        return;
    };
    let Some(form) = closest_form(submitter) else {
        return;
    };
    let form = wrap(scope, form);
    let submitter = wrap(scope, submitter);
    let Some(context) = form.get_creation_context(scope) else {
        return;
    };
    let Some(dispatcher) = context.get_slot::<FormSubmissionDispatcher>() else {
        return;
    };
    let dispatcher = dom_ownership::local(scope, &dispatcher.0);
    let receiver = v8::undefined(scope);
    v8::tc_scope!(let call_scope, scope);
    dispatcher.call(
        call_scope,
        receiver.into(),
        &[form.into(), submitter.into()],
    );
    if !call_scope.has_terminated() {
        if let Some(error) = call_scope.exception() {
            call_scope.reset();
            custom_elements::report_value(call_scope, error);
        }
    }
}

/// Finish the checkbox/radio activation: a canceled click reverts the pre-toggle; otherwise fire
/// the DOM `input` + `change` events (jsdom does this; some libs listen for them directly).
fn finish_click_activation(
    scope: &mut v8::PinScope,
    not_prevented: bool,
    checked_node: Option<v8::Local<v8::Object>>,
    click_check: Option<CheckKind>,
    check_was: Option<bool>,
    restore: (Option<v8::Local<v8::Object>>, Option<bool>),
) {
    let (checked_peer, indeterminate_was) = restore;
    if click_check.is_none() || check_was.is_none() {
        return;
    }
    if not_prevented {
        let Some(node) = checked_node else { return };
        let _owner = DomScope::for_object(scope, node);
        let Some(current) = handle_of(scope, node) else {
            return;
        };
        if !with_tree(|tree| tree.is_live(current) && is_connected(tree, current)).unwrap_or(false)
        {
            return;
        }
        let should_fire = match checkable_kind(current) {
            Some(CheckKind::Checkbox) => true,
            Some(CheckKind::Radio) => {
                check_was == Some(false) && form_checked_state::checked(current)
            }
            None => false,
        };
        if !should_fire {
            return;
        }
        DISPATCH_TERMINATED.with(|flag| flag.set(false));
        dispatch_synthetic(scope, current, "input", true, false);
        if scope.is_execution_terminating() || DISPATCH_TERMINATED.with(std::cell::Cell::get) {
            return;
        }
        // An input listener may adopt the node before change is dispatched.
        let _current_owner = DomScope::for_object(scope, node);
        if let Some(current) = handle_of(scope, node) {
            dispatch_synthetic(scope, current, "change", true, false);
        }
    } else {
        // Canceled activation uses the input's current type, after listeners run.
        if let Some(node) = checked_node {
            let _owner = DomScope::for_object(scope, node);
            let Some(current) = handle_of(scope, node) else {
                return;
            };
            let Some(kind) = checkable_kind(current) else {
                return;
            };
            if Some(kind) != click_check {
                let value = kind == CheckKind::Checkbox && check_was.unwrap_or(false);
                form_checked_state::set(current, value);
                input_members::cancel_activation(current, false);
                return;
            }
        }
        // A radio's former checked peer is restored in its current document. If
        // it moved to another group, the activated radio stays checked.
        let restore_node = if click_check == Some(CheckKind::Radio) {
            checked_peer.or(checked_node)
        } else {
            checked_node
        };
        let Some(node) = restore_node else { return };
        let _owner = DomScope::for_object(scope, node);
        let Some(current) = handle_of(scope, node) else {
            return;
        };
        let value = if click_check == Some(CheckKind::Radio) && checked_peer.is_some() {
            true
        } else {
            check_was.unwrap_or(false)
        };
        form_checked_state::set(current, value);
        if let Some(previous) = indeterminate_was {
            input_members::cancel_activation(current, previous);
        }
    }
}

fn el_dispatch_event<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue,
) {
    #[cfg(feature = "native-entry-profile")]
    crate::native_entry_profile::record(|| "dispatch:el_dispatch_event".to_owned());
    let _dom = DomScope::for_object(scope, args.this());
    let Some(target) = receiver_handle(scope, &args, &[]) else {
        rv.set(v8::Boolean::new(scope, true).into());
        return;
    };
    let event = args.get(0);
    let Some((event_obj, record, ty)) = validate_dispatch_event(scope, event) else {
        return;
    };
    #[cfg(feature = "host-internals")]
    hyperlink_activation::reset(scope, event_obj);
    event_handlers::refresh(scope, target, &format!("on{ty}"));
    let bubbles = get_bool_prop(scope, record, "bubbles");
    let trusted = args.data().is_true();
    if trusted {
        focus_selector::before_dispatch(scope, record, &ty);
    }
    let yes = v8::Boolean::new(scope, true);
    let no = v8::Boolean::new(scope, false);
    let trusted = v8::Boolean::new(scope, trusted);
    set_prop(scope, record, "dispatching", yes.into());
    set_prop(scope, record, "trusted", trusted.into());
    let target_node = wrap(scope, target);
    set_prop(scope, record, "target", target_node.into());
    // The dispatch target before shadow retargeting: light dismiss reads the hit-tested node
    // after the dispatch (turbo-dom#119).
    set_prop(scope, record, "hitTarget", target_node.into());

    let ClickActivation {
        activation_target,
        #[cfg(feature = "host-internals")]
        hyperlink_target,
        checked_target,
        click_check,
        check_snapshot,
        check_was,
        indeterminate_was,
    } = begin_click_activation(scope, event_obj, target, &ty);
    // Keep the activation node and former radio peer across possible adoption.
    let checked_node = click_check.map(|_| wrap(scope, checked_target));
    let checked_peer = check_snapshot.as_ref().and_then(|rows| {
        rows.iter()
            .find(|(node, was)| *node != checked_target && *was)
            .map(|(node, _)| wrap(scope, *node))
    });

    // The event path (DOM "dispatch", turbo-dom#66): from the target up through its tree;
    // a slotted node passes through its assigned slot, a shadow root through its host unless
    // the event is not composed and the root is the target's own, a document to the window.
    // Each struct keeps its shadow-adjusted target (non-null where the path enters a tree:
    // the target and each host it crosses) and its retargeted relatedTarget.
    let EventPathContext {
        related_value,
        related_node,
        mut path_entries,
        window,
        skip,
        shadow,
    } = build_event_path(scope, record, target, &ty);
    // Only the native touch dispatcher can request a disabled-control boundary.
    if args.data().is_true() && args.get(1).is_true() {
        touch_device::clip_disabled_ancestors(&mut path_entries);
    }
    let retained = retain_event_path(scope, &path_entries, shadow);
    let set_path = |scope: &mut v8::PinScope<'_, '_>, current: Option<Handle>| {
        let current = path_entries
            .iter()
            .position(|entry| entry.node == current)
            .unwrap_or(0);
        let values = retained
            .entries
            .iter()
            .enumerate()
            .filter(|(index, _)| retained_event_visible(&retained, *index, current))
            .filter_map(|(_, entry)| match (entry.node, window) {
                (Some(node), _) => Some(node.into()),
                (None, Some(window)) => Some(window.into()),
                (None, None) => None,
            })
            .collect::<Vec<v8::Local<v8::Value>>>();
        let path = v8::Array::new_with_elements(scope, &values);
        set_prop(scope, record, "path", path.into());
    };
    // Before invoking path entry `index`: the target is the shadow-adjusted target of the
    // nearest entry at or below it that has one; the relatedTarget is the entry's own.
    let set_targets = |scope: &mut v8::PinScope<'_, '_>, index: usize| {
        let value = retained.entries[..=index]
            .iter()
            .rev()
            .find_map(|entry| entry.adjusted)
            .unwrap_or(target_node);
        set_prop(scope, record, "target", value.into());
        if let Some(original) = related_value {
            let related = match (retained.entries[index].related, related_node) {
                (Some(node), Some(_)) => node.into(),
                _ => original,
            };
            set_prop(scope, record, "adjustedRelatedTarget", related);
            let yes = v8::Boolean::new(scope, true);
            set_prop(scope, record, "relatedAdjusted", yes.into());
        }
        if shadow {
            set_path(scope, path_entries[index].node);
        }
    };
    set_path(scope, Some(target));
    // turbo-dom#153: handlers on the path whose compile failed report it now.
    let nodes = path_entries
        .iter()
        .filter_map(|entry| entry.node)
        .collect::<Vec<_>>();
    event_handlers::report_dispatch(scope, &nodes, &ty);

    // Set when a listener's call ended by execution termination: the dispatch stops there.
    let terminated = std::cell::Cell::new(false);
    let mut fire =
        |scope: &mut v8::PinScope, index: usize, want_capture: bool, at_target: bool| -> bool {
            if get_bool_prop(scope, record, "stop") && !at_target {
                return false;
            }
            let cur_node = retained.entries[index]
                .node
                .expect("native invocation target");
            let _current_owner = DomScope::for_object(scope, cur_node);
            let Some(node_h) = handle_of(scope, cur_node) else {
                return false;
            };
            let listeners: Vec<event_listeners::Listener> = LISTENERS.with(|m| {
                m.borrow()
                    .get(&(node_h, ty.clone()))
                    .cloned()
                    .unwrap_or_default()
            });
            set_prop(scope, record, "currentTarget", cur_node.into());
            let phase = v8::Integer::new(
                scope,
                if at_target {
                    2
                } else if want_capture {
                    1
                } else {
                    3
                },
            );
            set_prop(scope, record, "eventPhase", phase.into());
            for listener in listeners {
                // at the target, both capture and bubble listeners fire; elsewhere only the phase's.
                if listener.capture != want_capture || listener.removed.get() {
                    continue;
                }
                if get_bool_prop(scope, record, "stopImmediate") {
                    break;
                }
                if listener
                    .signal
                    .as_ref()
                    .is_some_and(|signal| event_listeners::aborted(scope, signal))
                {
                    listener.removed.set(true);
                    continue;
                }
                let Some(callback) = listener.callback.to_local(scope) else {
                    continue;
                };
                if listener.once {
                    listener.removed.set(true);
                    LISTENERS.with(|listeners| {
                        if let Some(list) = listeners.borrow_mut().get_mut(&(node_h, ty.clone())) {
                            list.retain(|entry| {
                                !std::rc::Rc::ptr_eq(&entry.removed, &listener.removed)
                            });
                        }
                    });
                    event_listeners::detach(scope, &listener);
                }
                let passive = v8::Boolean::new(scope, listener.passive);
                set_prop(scope, record, "passive", passive.into());
                // A listener's exception is reported and the dispatch goes on (turbo-dom#301);
                // a terminated one ends the dispatch (no further listener runs).
                let called = event_listeners::call_listener(
                    scope,
                    event_obj,
                    callback.into(),
                    cur_node.into(),
                    &[event],
                    !retained.entries[index].in_shadow_tree,
                );
                let passive = v8::Boolean::new(scope, false);
                set_prop(scope, record, "passive", passive.into());
                if matches!(called, event_listeners::Called::Terminated) {
                    terminated.set(true);
                    break;
                }
            }

            true
        };

    // CAPTURE: window → target (capture listeners; entries with a shadow-adjusted target are
    // AT_TARGET), then BUBBLE: target → window (non-capture listeners; AT_TARGET entries always,
    // the rest only for bubbling events). A stop set in the target's capture listeners also
    // skips its bubble listeners, as in Chrome 156 (turbo-dom#157).
    if !skip {
        run_dispatch_phases(
            scope,
            record,
            event_obj,
            &path_entries,
            bubbles,
            &terminated,
            &mut fire,
            &set_targets,
        );
    }
    // After dispatch the target / relatedTarget are the outermost entry's, cleared when either
    // is still inside a shadow tree.
    finalize_dispatch_targets(
        scope,
        record,
        &path_entries,
        related_value,
        retained.clear,
        &set_targets,
    );
    let not_prevented = !get_bool_prop(scope, record, "defaultPrevented");
    let null = v8::null(scope);
    let phase = v8::Integer::new(scope, 0);
    let path = v8::Array::new(scope, 0);
    set_prop(scope, record, "currentTarget", null.into());
    set_prop(scope, record, "eventPhase", phase.into());
    set_prop(scope, record, "path", path.into());
    for key in ["dispatching", "stop", "stopImmediate", "passive"] {
        set_prop(scope, record, key, no.into());
    }
    if terminated.get() {
        // A terminated dispatch runs no default action. The isolate's
        // IsExecutionTerminating flag can appear to drop between the terminated
        // listener and now: V8 158 surfaces the TerminateExecution lazily via
        // the next JS entry, and subsequent Object::Get / Object::Set traffic
        // on the event record can clear the scheduled termination exception
        // before the caller sees it. Re-request termination and record the
        // terminated dispatch on the thread so every outer hook that reads it
        // (synthetic input/change, popover hide, …) stops without racing V8's
        // surfacing (turbo-dom#680).
        scope.terminate_execution();
        DISPATCH_TERMINATED.with(|flag| flag.set(true));
        return;
    }

    #[cfg(feature = "host-internals")]
    hyperlink_activation::dispatch(scope, event_obj, hyperlink_target, not_prevented);
    dispatch_default_submission(scope, not_prevented, activation_target);

    if let (true, Some(activation)) = (not_prevented, activation_target) {
        html_invokers::activate(scope, event_obj, activation, target);
    }
    if args.data().is_true() {
        let _current_target_owner = DomScope::for_object(scope, target_node);
        let Some(target) = handle_of(scope, target_node) else {
            return;
        };
        interest_invokers::observe(scope, event_obj, target, &ty);
        if not_prevented && ty == "keydown" {
            focus_group::keydown(scope, event_obj, target);
        }
        if not_prevented && ty == "mousedown" {
            focus_selector::pointer_pressed();
        }
    }

    finish_click_activation(
        scope,
        not_prevented,
        checked_node,
        click_check,
        check_was,
        (checked_peer, indeterminate_was),
    );

    rv.set(v8::Boolean::new(scope, not_prevented).into());
}

/// One struct of the event path (DOM "dispatch"): the invocation target (`None` = the
/// window), its shadow-adjusted target and its retargeted relatedTarget node.
#[derive(Clone, Copy)]
struct EventPathEntry {
    node: Option<Handle>,
    adjusted: Option<Handle>,
    related: Option<Handle>,
}

/// The node's "get the parent" for an event (turbo-dom#66): `None` ends the path,
/// `Some(None)` is the window.
fn event_parent(
    scope: &mut v8::PinScope,
    node: Handle,
    ty: &str,
    composed: bool,
    first_root: Handle,
) -> Option<Option<Handle>> {
    let (shadow_host, node_type, parent) = with_tree(|tree| {
        (
            tree.is_shadow_root(node)
                .then(|| tree.shadow_host(node))
                .flatten(),
            tree.node_type_id(node),
            tree.parent(node),
        )
    })?;
    if let Some(host) = shadow_host {
        return (composed || node != first_root).then_some(Some(host));
    }
    if node_type == 9 {
        return (ty != "load").then_some(None);
    }
    let parent = parent?;
    if with_tree(|tree| tree.shadow_root(parent).is_some()).unwrap_or(false) {
        if let Some(slot) = shadow_slots::event_slot(scope, node) {
            return Some(Some(slot));
        }
    }
    Some(Some(parent))
}

/// Is `ancestor` a shadow-including inclusive ancestor of `node`?
fn shadow_including_ancestor(tree: &Tree, ancestor: Handle, node: Handle) -> bool {
    let mut cursor = Some(node);
    while let Some(current) = cursor {
        if current == ancestor {
            return true;
        }
        cursor = tree.parent(current).or_else(|| tree.shadow_host(current));
    }
    false
}

/// The event path of an event dispatched at `target` (DOM "dispatch" steps 5.4-5.9, without
/// touch targets): retargeting at each shadow boundary it crosses, stopping where the
/// retargeted relatedTarget is the host it would enter.
fn event_path(
    scope: &mut v8::PinScope,
    target: Handle,
    ty: &str,
    composed: bool,
    related: Option<Handle>,
) -> Vec<EventPathEntry> {
    let retarget = |node: Handle, against: Option<Handle>| {
        with_tree(|tree| shadow_html::retarget(tree, node, against.unwrap_or_else(|| tree.root())))
            .unwrap_or(node)
    };
    let first_root = with_tree(|tree| shadow_html::tree_root(tree, target)).unwrap_or(target);
    let mut entries = vec![EventPathEntry {
        node: Some(target),
        adjusted: Some(target),
        related: related.map(|node| retarget(node, Some(target))),
    }];
    let (mut current, mut node) = (target, target);
    for _ in 0..65_536 {
        let Some(parent) = event_parent(scope, node, ty, composed, first_root) else {
            break;
        };
        let related = related.map(|related| retarget(related, parent));
        let inside = parent.is_none_or(|parent| {
            with_tree(|tree| {
                shadow_including_ancestor(tree, shadow_html::tree_root(tree, current), parent)
            })
            .unwrap_or(false)
        });
        if inside {
            entries.push(EventPathEntry {
                node: parent,
                adjusted: None,
                related,
            });
        } else if parent.is_some() && related == parent {
            break;
        } else {
            current = parent.unwrap_or(current);
            entries.push(EventPathEntry {
                node: parent,
                adjusted: parent,
                related,
            });
        }
        let Some(parent) = parent else {
            break;
        };
        node = parent;
    }
    entries
}

/// Does `composedPath()` called while `current` (`None` = the window) is the current target
/// include `item`: every closed shadow root `item` is inside must also hold `current`.

#[derive(PartialEq, Eq, Clone, Copy)]
enum CheckKind {
    Checkbox,
    Radio,
}

/// `<input type=checkbox|radio>` → its kind, else None (drives the click toggle default action).
fn checkable_kind(h: Handle) -> Option<CheckKind> {
    with_tree(|t| {
        if t.node_type_id(h) != 1
            || !t
                .tag_name(h)
                .unwrap_or_default()
                .eq_ignore_ascii_case("INPUT")
        {
            return None;
        }
        match t
            .get_attribute(h, "type")
            .map(|s| s.to_ascii_lowercase())
            .as_deref()
        {
            Some("checkbox") => Some(CheckKind::Checkbox),
            Some("radio") => Some(CheckKind::Radio),
            _ => None,
        }
    })
    .flatten()
}

/// A `<button>` (type submit or unset — submit is the default) or `<input type=submit>`.
fn is_submit_control(h: Handle) -> bool {
    with_tree(|t| {
        if t.node_type_id(h) != 1 {
            return false;
        }
        let tag = t.tag_name(h).unwrap_or_default().to_ascii_uppercase();
        let ty = t.get_attribute(h, "type").map(|s| s.to_ascii_lowercase());
        match tag.as_str() {
            "BUTTON" => match ty.as_deref() {
                Some("submit") => true,
                Some("button" | "reset") => false,
                // Auto state: an invoker button with a missing/invalid type never submits.
                _ => !t.has_attribute(h, "command") && !t.has_attribute(h, "commandfor"),
            },
            "INPUT" => matches!(ty.as_deref(), Some("submit" | "image")),
            _ => false,
        }
    })
    .unwrap_or(false)
}

fn form_checked_receiver_error(scope: &mut v8::PinScope) {
    let message = v8::String::new(scope, "Illegal invocation").unwrap();
    let error = v8::Exception::type_error(scope, message);
    scope.throw_exception(error);
}
fn form_checked_native(
    scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    mut rv: v8::ReturnValue,
) {
    let Ok(node) = v8::Local::<v8::Object>::try_from(args.get(1)) else {
        form_checked_receiver_error(scope);
        return;
    };
    let _dom = DomScope::for_object(scope, node);
    let Some(handle) = handle_of(scope, node) else {
        form_checked_receiver_error(scope);
        return;
    };
    let valid = with_tree(|tree| {
        tree.namespace_id(handle) == 0 && tree.local_name(handle) == Some("input")
    })
    .unwrap_or(false);
    if !valid {
        form_checked_receiver_error(scope);
        return;
    }
    let operation = args.get(0).int32_value(scope).unwrap_or(0);
    let prop = turbo_dom_parser::rtdom::tree::FormProp::Checked;
    if operation == 1 {
        let value = args.get(2).boolean_value(scope);
        form_checked_state::set(handle, value);
    }
    if operation == 2 {
        with_tree_mut(|tree| tree.clear_form_property(handle, prop));
        form_checked_state::group(handle);
    }
    if operation == 4 {
        form_checked_state::group(handle);
    }
    if operation == 3 {
        rv.set_bool(with_tree(|tree| tree.form_property(handle, prop).is_some()).unwrap_or(false));
        return;
    }
    rv.set_bool(
        with_tree(|tree| {
            tree.form_property(handle, prop)
                .unwrap_or_else(|| tree.get_attribute(handle, "checked").is_some())
        })
        .unwrap_or(false),
    );
}

// Chromium retains a canonical serialization even when a special URL is invalid.
fn invalid_form_action(raw: &str) -> String {
    let cleaned = raw
        .trim_matches(|ch| ch <= '\u{20}')
        .replace(['\t', '\n', '\r'], "");
    let raw = cleaned.as_str();
    let Some((scheme, rest)) = raw.split_once("://") else {
        return url::Url::parse(raw).map_or_else(|_| String::new(), |url| url.into());
    };
    if !matches!(
        scheme.to_ascii_lowercase().as_str(),
        "http" | "https" | "ftp" | "ws" | "wss"
    ) {
        return raw.to_owned();
    }
    if rest.is_empty() {
        return format!("{}:", scheme.to_ascii_lowercase());
    }
    let rest = rest.replace('\\', "/");
    let split = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (authority, suffix) = rest.split_at(split);
    let mut result = format!("{}://", scheme.to_ascii_lowercase());
    // The host still canonicalizes: ASCII letters lowercase, %-escapes of unreserved
    // characters decode, other escapes keep uppercase hex, a lone `%` escapes (turbo-dom#159).
    let mut chars = authority.char_indices();
    while let Some((index, ch)) = chars.next() {
        let escape = (ch == '%')
            .then(|| authority.get(index + 1..index + 3))
            .flatten()
            .filter(|hex| hex.bytes().all(|byte| byte.is_ascii_hexdigit()))
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        match (ch, escape) {
            ('%', Some(byte)) => {
                chars.nth(1);
                if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
                    result.push(char::from(byte.to_ascii_lowercase()));
                } else {
                    result.push_str(&format!("%{byte:02X}"));
                }
            }
            ('%', None) => result.push_str("%25"),
            (' ', _) => result.push_str("%20"),
            _ => result.push(ch.to_ascii_lowercase()),
        }
    }
    append_invalid_form_suffix(&mut result, scheme, suffix);
    result
}

fn append_invalid_form_suffix(result: &mut String, scheme: &str, suffix: &str) {
    let normalized = url::Url::parse(&format!("{scheme}://placeholder.invalid{suffix}"))
        .expect("a special URL with a fixed valid authority and a path/query/fragment suffix");
    result.push_str(normalized.path());
    if let Some(query) = normalized.query() {
        result.push('?');
        result.push_str(query);
    }
    if let Some(fragment) = normalized.fragment() {
        result.push('#');
        result.push_str(fragment);
    }
}
fn labels_factory_key<'s>(scope: &mut v8::PinScope<'s, '_>) -> v8::Local<'s, v8::Private> {
    // invariant: engine-built name, far below V8's string length limit
    let name = v8::String::new(scope, "turbo.forms.labels-factory").unwrap();
    v8::Private::for_api(scope, Some(name))
}

/// Set `rv` to the control's live `labels` list from form_collections.js's factory (it
/// caches the list on the element), called in the element's creation context.
fn labels_list(scope: &mut v8::PinScope, node: v8::Local<v8::Object>, rv: &mut v8::ReturnValue) {
    let Some(context) = node.get_creation_context(scope) else {
        return;
    };
    let scope = &mut v8::ContextScope::new(scope, context);
    let global = context.global(scope);
    let key = labels_factory_key(scope);
    if let Some(callback) = global
        .get_private(scope, key)
        .and_then(|value| v8::Local::<v8::Function>::try_from(value).ok())
    {
        let receiver = v8::undefined(scope);
        if let Some(value) = callback.call(scope, receiver.into(), &[node.into()]) {
            rv.set(value);
        }
    }
}

/// The whole `labels` getter in one crossing (0.7.1): brand check, the hidden input's null,
/// then the element's one live list (made once by the JS factory, cached on the element).
fn labels_getter(
    scope: &mut v8::PinScope,
    node: v8::Local<v8::Object>,
    handle: Handle,
    tag: &str,
    rv: &mut v8::ReturnValue,
) {
    let branded = with_tree(|tree| {
        tree.node_type_id(handle) == 1
            && tree.namespace_id(handle) == 0
            && tree.local_name(handle) == Some(tag)
    })
    .unwrap_or(false);
    if !branded {
        let message = v8::String::new(scope, "Illegal invocation").unwrap();
        let error = v8::Exception::type_error(scope, message);
        scope.throw_exception(error);
        return;
    }
    if tag == "input" && control_labels::hidden(handle) {
        rv.set(v8::null(scope).into());
        return;
    }
    // invariant: engine-built name, far below V8's string length limit
    let name = v8::String::new(scope, "turbo.forms.private.control-labels").unwrap();
    let key = v8::Private::for_api(scope, Some(name));
    match node
        .get_private(scope, key)
        .filter(|value| !value.is_undefined())
    {
        Some(value) => rv.set(value),
        None => labels_list(scope, node, rv),
    }
}

fn form_controls_install_labels(
    scope: &mut v8::PinScope,
    node: v8::Local<v8::Object>,
    args: &v8::FunctionCallbackArguments,
) {
    let Some(context) = node.get_creation_context(scope) else {
        return;
    };
    let scope = &mut v8::ContextScope::new(scope, context);
    let global = context.global(scope);
    let key = labels_factory_key(scope);
    global.set_private(scope, key, args.get(2));
}

fn form_controls_private(
    scope: &mut v8::PinScope,
    node: v8::Local<v8::Object>,
    args: &v8::FunctionCallbackArguments,
    rv: &mut v8::ReturnValue,
) {
    let family = args.get(2).to_rust_string_lossy(scope);
    let name = v8::String::new(scope, &format!("turbo.forms.private.{family}")).unwrap();
    let key = v8::Private::for_api(scope, Some(name));
    if !args.get(3).is_undefined() {
        node.set_private(scope, key, args.get(3));
    }
    if let Some(value) = node.get_private(scope, key) {
        rv.set(value);
    }
}

/// Dispatch "active" / "submit" from `form_controls_native`: call the installed
/// submission handler, or fall back to the standalone behaviour when none is installed.
fn form_submission_active_or_submit(
    scope: &mut v8::PinScope,
    operation: &str,
    node: v8::Local<v8::Object>,
    args: &v8::FunctionCallbackArguments,
    rv: &mut v8::ReturnValue,
) {
    let callback = DOM.with(|dom| {
        dom.borrow().as_ref().and_then(|dom| {
            dom.form_submission_handler
                .as_ref()
                .and_then(|callback| callback.to_local(scope))
        })
    });
    let Some(callback) = callback else {
        // Standalone bindings still support validation and canceled submit events.
        rv.set(v8::Boolean::new(scope, operation == "active").into());
        return;
    };
    let Some(context) = callback.get_creation_context(scope) else {
        return;
    };
    let scope = &mut v8::ContextScope::new(scope, context);
    let receiver = v8::undefined(scope);
    let values = [args.get(0), node.into(), args.get(2), args.get(3)];
    if let Some(value) = callback.call(scope, receiver.into(), &values) {
        rv.set(value);
    }
}

fn form_controls_native(
    scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    mut rv: v8::ReturnValue,
) {
    count_crossing();
    let operation = args.get(0).to_rust_string_lossy(scope);
    let Ok(node) = v8::Local::<v8::Object>::try_from(args.get(1)) else {
        return;
    };
    if operation == "install-labels" {
        form_controls_install_labels(scope, node, &args);
        return;
    }
    if operation == "labels-list" {
        labels_list(scope, node, &mut rv);
        return;
    }
    if operation == "private" {
        form_controls_private(scope, node, &args, &mut rv);
        return;
    }
    let _dom = DomScope::for_object(scope, node);
    let Some(handle) = handle_of(scope, node) else {
        return;
    };
    match operation.as_str() {
        "labels-rows" => {
            let rows = control_labels::labels(scope, handle);
            let array = v8::Array::new(scope, rows.len() as i32);
            for (index, row) in rows.into_iter().enumerate() {
                let value = wrap(scope, row);
                array.set_index(scope, index as u32, value.into());
            }
            rv.set(array.into());
        }
        "label-control" => {
            if let Some(target) = control_labels::control(scope, handle) {
                rv.set(wrap(scope, target).into());
            } else {
                rv.set(v8::null(scope).into());
            }
        }
        "associated" => {
            let name = v8::String::new(scope, "turbo.forms.associated-record").unwrap();
            let key = v8::Private::for_api(scope, Some(name));
            if !args.get(2).is_undefined() {
                node.set_private(scope, key, args.get(2));
            }
            if let Some(value) = node.get_private(scope, key) {
                rv.set(value);
            }
        }
        "labels" => {
            let tag = args.get(2).to_rust_string_lossy(scope);
            labels_getter(scope, node, handle, &tag, &mut rv);
        }
        "html-element" => {
            rv.set(
                v8::Boolean::new(
                    scope,
                    with_tree(|tree| {
                        tree.node_type_id(handle) == 1 && tree.namespace_id(handle) == 0
                    })
                    .unwrap_or(false),
                )
                .into(),
            );
        }
        "owner" => {
            if let Some(form) = closest_form(handle) {
                rv.set(wrap(scope, form).into());
            } else {
                rv.set(v8::null(scope).into());
            }
        }
        "value-snapshot" => {
            let id = DOM_ID.with(std::cell::Cell::get);
            let context = DOM_CONTEXTS.with(|contexts| {
                contexts
                    .borrow()
                    .get(&id)
                    .and_then(|context| context.to_local(scope))
            });
            let Some(context) = context else {
                rv.set(v8::null(scope).into());
                return;
            };
            let callback = context
                .get_slot::<FormValueReader>()
                .and_then(|reader| reader.0.to_local(scope));
            let Some(callback) = callback else {
                rv.set(v8::null(scope).into());
                return;
            };
            let scope = &mut v8::ContextScope::new(scope, context);
            let receiver = v8::undefined(scope);
            if let Some(value) = callback.call(scope, receiver.into(), &[args.get(2)]) {
                rv.set(value);
            }
        }
        "active" | "submit" => {
            form_submission_active_or_submit(scope, &operation, node, &args, &mut rv)
        }
        "action-url" | "submitter-action-url" => {
            let document_url = event_handlers::document_url();
            let raw = with_tree(|tree| {
                tree.get_attribute(
                    handle,
                    if operation == "submitter-action-url" {
                        "formaction"
                    } else {
                        "action"
                    },
                )
                .map(|value| value.to_string())
            })
            .flatten()
            .unwrap_or_default();
            let value = if raw.is_empty() {
                document_url
            } else {
                let base = url::Url::parse(&document_base::url()).ok();
                base.and_then(|base| base.join(&raw).ok())
                    .map(|url| url.to_string())
                    .unwrap_or_else(|| invalid_form_action(&raw))
            };
            // turbo-dom#183: fails only past V8's string length limit
            rv.set(utf8_string(scope, &value).into());
        }
        "absolute-url" => {
            let value = args.get(2).to_rust_string_lossy(scope);
            rv.set(v8::Boolean::new(scope, url::Url::parse(&value).is_ok()).into());
        }
        "allowed" => {
            let blocked = DOM.with(|dom| {
                dom.borrow()
                    .as_ref()
                    .is_some_and(|dom| dom.form_submission_blocked)
            });
            rv.set(v8::Boolean::new(scope, !blocked).into());
        }
        "emit" => {
            let Ok(event) = v8::Local::<v8::Object>::try_from(args.get(2)) else {
                return;
            };
            dispatch_host_event(scope, event, node);
            let canceled = event_record(scope, event)
                .is_some_and(|record| get_bool_prop(scope, record, "defaultPrevented"));
            rv.set(v8::Boolean::new(scope, !canceled).into());
        }
        _ => {}
    }
}

/// nearest ancestor `<form>` (incl. self).
fn closest_form(h: Handle) -> Option<Handle> {
    with_tree(|t| {
        if let Some(id) = t.get_attribute_utf16(h, "form") {
            if !is_connected(t, h) || id.is_empty() {
                return None;
            }
            let mut root = h;
            while let Some(parent) = t.parent(root) {
                root = parent;
            }
            let rows = if root == t.root() {
                t.query_selector_all("[id]")
            } else {
                t.query_selector_all_from_units(root, &[91, 105, 100, 93])
            };
            for &candidate in rows.iter() {
                if t.get_attribute_utf16(candidate, "id").as_deref() == Some(id.as_slice()) {
                    return (t.namespace_id(candidate) == 0
                        && t.local_name(candidate) == Some("form"))
                    .then_some(candidate);
                }
            }
            return None;
        }
        let mut cur = Some(h);
        while let Some(c) = cur {
            if t.namespace_id(c) == 0 && t.local_name(c) == Some("form") {
                return Some(c);
            }
            cur = NodeRef::new(t, c).parent().map(|p| p.handle());
        }
        None
    })
    .flatten()
}

/// Construct `new Event(type, {bubbles, cancelable})` and dispatch it on `target` via its native
/// dispatchEvent (re-enters the event system → fires listeners).
fn dispatch_synthetic(
    scope: &mut v8::PinScope,
    target: Handle,
    ty: &str,
    bubbles: bool,
    cancelable: bool,
) {
    dispatch_synthetic_with_trust(scope, target, ty, bubbles, cancelable, true);
}

fn dispatch_synthetic_with_trust(
    scope: &mut v8::PinScope,
    target: Handle,
    ty: &str,
    bubbles: bool,
    cancelable: bool,
    host: bool,
) {
    let global = scope.get_current_context().global(scope);
    let constructor = if ty == "click" {
        "PointerEvent"
    } else {
        "Event"
    };
    let Some(ctor) = v8::String::new(scope, constructor)
        .and_then(|k| global.get(scope, k.into()))
        .and_then(|v| v8::Local::<v8::Function>::try_from(v).ok())
    else {
        return;
    };
    let init = v8::Object::new(scope);
    for (k, val) in [
        ("bubbles", bubbles),
        ("cancelable", cancelable),
        // Chrome's UA focus events are composed, like its trusted clicks.
        (
            "composed",
            matches!(ty, "click" | "focus" | "blur" | "focusin" | "focusout"),
        ),
    ] {
        if let Some(key) = v8::String::new(scope, k) {
            let b = v8::Boolean::new(scope, val);
            init.set(scope, key.into(), b.into());
        }
    }
    if ty == "click" {
        let key = v8::String::new(scope, "pointerId").unwrap();
        let value = v8::Integer::new(scope, -1);
        init.set(scope, key.into(), value.into());
    }
    // invariant: engine-built name, far below V8's string length limit
    let ty_str = v8::String::new(scope, ty).unwrap();
    let Some(ev) = ctor.new_instance(scope, &[ty_str.into(), init.into()]) else {
        return;
    };
    let node = wrap(scope, target);
    if host {
        dispatch_host_event(scope, ev, node);
    } else {
        let flag = v8::Boolean::new(scope, false);
        if let Some(function) =
            v8::FunctionTemplate::builder(ext!(FunctionCallback, el_dispatch_event))
                .data(flag.into())
                .constructor_behavior(v8::ConstructorBehavior::Throw)
                .build(scope)
                .get_function(scope)
        {
            function.call(scope, node.into(), &[ev.into()]);
        }
    }
}

// small prop helpers
fn get_str_prop(
    scope: &mut v8::PinScope,
    obj: v8::Local<v8::Object>,
    name: &str,
) -> Option<String> {
    let key = v8::String::new(scope, name)?;
    let v = obj.get(scope, key.into())?;
    if v.is_string() {
        Some(v.to_rust_string_lossy(scope))
    } else {
        None
    }
}
fn get_bool_prop(scope: &mut v8::PinScope, obj: v8::Local<v8::Object>, name: &str) -> bool {
    v8::String::new(scope, name)
        .and_then(|k| obj.get(scope, k.into()))
        .map(|v| v.boolean_value(scope))
        .unwrap_or(false)
}
fn set_prop(
    scope: &mut v8::PinScope,
    obj: v8::Local<v8::Object>,
    name: &str,
    val: v8::Local<v8::Value>,
) {
    if let Some(k) = v8::String::new(scope, name) {
        obj.set(scope, k.into(), val);
    }
}

fn get_node_type(
    scope: &mut v8::PinScope,
    _name: v8::Local<v8::Name>,
    args: v8::PropertyCallbackArguments,
    mut rv: v8::ReturnValue<v8::Value>,
) {
    let (_dom, h) = enter_holder(scope, &args);
    let nt = with_tree(|t| t.node_type_id(h)).unwrap_or(1);
    rv.set(v8::Integer::new(scope, nt as i32).into());
}

/// `data` / `nodeValue` → text of a text/comment node (null for elements). Serializers call
/// `.replace` on these, so they must be strings (not undefined) for text nodes.
fn get_node_data(
    scope: &mut v8::PinScope,
    _name: v8::Local<v8::Name>,
    args: v8::PropertyCallbackArguments,
    mut rv: v8::ReturnValue<v8::Value>,
) {
    let (_dom, h) = enter_holder(scope, &args);
    let nt = with_tree(|t| t.node_type_id(h)).unwrap_or(1);
    if matches!(nt, 2 | 3 | 4 | 7 | 8) {
        let data = with_tree(|t| t.node_value_utf16(h))
            .flatten()
            .unwrap_or_default();
        rv.set(unit_string(scope, &data).into());
    } else {
        rv.set(v8::null(scope).into());
    }
}
fn set_node_data(
    scope: &mut v8::PinScope,
    name: v8::Local<v8::Name>,
    value: v8::Local<v8::Value>,
    args: v8::PropertyCallbackArguments,
    _rv: v8::ReturnValue<()>,
) {
    let (_dom, h) = enter_holder(scope, &args);
    if !with_tree(|tree| matches!(tree.node_type_id(h), 2 | 3 | 4 | 7 | 8)).unwrap_or(false) {
        return;
    }
    // CharacterData.data uses LegacyNullToEmptyString, while nullable
    // nodeValue maps both null and undefined to the empty string.
    let data = if value.is_null()
        || (value.is_undefined() && name.to_rust_string_lossy(scope) == "nodeValue")
    {
        Vec::new()
    } else {
        let Some(value) = value.to_string(scope) else {
            return;
        };
        // invariant: value produced by engine code, never page input
        dom_units(scope, value.into()).unwrap()
    };
    html_popover::attribute_node_change(scope, h, Some(&String::from_utf16_lossy(&data)));
    range_live::replacing_data(scope, h, 0, character_units(h).len(), data.len());
    set_character_data_units(h, &data);
    element_relations::attribute_node_changed(scope, h);
}

// `Element.localName` — the lowercase local name (rtdom stores tags lowercased). Non-elements have
// no local name (null). React/Next devtools read node.localName in places.
fn get_local_name(
    scope: &mut v8::PinScope,
    _name: v8::Local<v8::Name>,
    args: v8::PropertyCallbackArguments,
    mut rv: v8::ReturnValue<v8::Value>,
) {
    let (_dom, h) = enter_holder(scope, &args);
    match with_tree(|t| t.local_name_utf16(h)).flatten() {
        Some(ln) => rv.set(unit_string(scope, &ln).into()),
        None => rv.set(v8::null(scope).into()),
    }
}

fn get_node_name(
    scope: &mut v8::PinScope,
    _name: v8::Local<v8::Name>,
    args: v8::PropertyCallbackArguments,
    mut rv: v8::ReturnValue<v8::Value>,
) {
    let (_dom, h) = enter_holder(scope, &args);
    if let Some(units) = with_tree(|tree| match tree.node_type_id(h) {
        1 => tree.tag_name_utf16(h),
        2 => tree.qualified_name_utf16(h),
        7 => tree.processing_instruction_target_utf16(h),
        10 => tree.doctype_name_utf16(h),
        _ => None,
    })
    .flatten()
    {
        rv.set(unit_string(scope, &units).into());
        return;
    }
    // Elements, attributes, processing instructions and doctypes named themselves above.
    let name = match with_tree(|t| t.node_type_id(h)) {
        Some(3) => "#text",
        Some(4) => "#cdata-section",
        Some(8) => "#comment",
        Some(9) => "#document",
        Some(11) => "#document-fragment",
        kind => unreachable!("node type {kind:?} has a UTF-16 name"),
    };
    // invariant: engine-built name, far below V8's string length limit
    rv.set(v8::String::new(scope, name).unwrap().into());
}

fn get_child_nodes(
    scope: &mut v8::PinScope,
    _name: v8::Local<v8::Name>,
    args: v8::PropertyCallbackArguments,
    mut rv: v8::ReturnValue<v8::Value>,
) {
    let (_dom, h) = enter_holder(scope, &args);
    let kids = with_tree(|t| t.children(h)).unwrap_or_default();
    let arr = node_array(scope, kids);
    rv.set(arr.into());
}

fn get_owner_document(
    scope: &mut v8::PinScope,
    _name: v8::Local<v8::Name>,
    args: v8::PropertyCallbackArguments,
    mut rv: v8::ReturnValue<v8::Value>,
) {
    let (_dom, handle) = enter_holder(scope, &args);
    if with_tree(|tree| tree.node_type_id(handle)) == Some(9) {
        rv.set_null();
        return;
    }
    if let Some(root) = with_tree(|t| t.root()) {
        let doc = wrap(scope, root);
        rv.set(doc.into());
    }
}

thread_local! {
    /// per-element `style` object (a plain JS object React reads/writes); cleared per file.
    static STYLE: RefCell<HashMap<Handle, v8::Weak<v8::Object>>> = RefCell::new(HashMap::new());
}

/// Inline declarations are cached by native node and use the context's shared
/// CSSStyleDeclaration factory, which keeps values private and reflects mutations
/// to this element's actual style content attribute.
fn get_style(
    scope: &mut v8::PinScope,
    _name: v8::Local<v8::Name>,
    args: v8::PropertyCallbackArguments,
    mut rv: v8::ReturnValue<v8::Value>,
) {
    let receiver = args.holder();
    let context = receiver
        .get_creation_context(scope)
        .unwrap_or_else(|| scope.get_current_context());
    let scope = &mut v8::ContextScope::new(scope, context);
    let _dom = DomScope::for_object(scope, receiver);
    let h = holder_handle(scope, &args);
    if let Some(object) = STYLE.with(|s| s.borrow().get(&h).and_then(|weak| weak.to_local(scope))) {
        rv.set(object.into());
        return;
    }
    let Some(namespace) = engine_namespace(scope) else {
        return;
    };
    let key = v8::String::new(scope, "makeInlineStyleDeclaration").unwrap();
    let Some(factory) = namespace
        .get(scope, key.into())
        .and_then(|v| v8::Local::<v8::Function>::try_from(v).ok())
    else {
        return;
    };
    let node = wrap(scope, h);
    let Some(declaration) = factory
        .call(scope, namespace.into(), &[node.into()])
        .and_then(|v| v.to_object(scope))
    else {
        return;
    };
    dom_ownership::link_style(scope, node, declaration);
    let saved = v8::Weak::new(scope, declaration);
    STYLE.with(|s| {
        s.borrow_mut().insert(h, saved);
    });
    rv.set(declaration.into());
}

// ---- document methods ------------------------------------------------------------------------

fn doc_create_element<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue,
) {
    let _dom = DomScope::for_object(scope, args.this());
    if receiver_handle(scope, &args, &[9]).is_none() {
        return;
    }
    let Some(tag) = dom_units(scope, args.get(0)) else {
        return;
    };
    let xml = dom_implementation::is_xml_document(scope, args.this());
    let namespace = dom_implementation::default_element_namespace(scope, args.this());
    let Some(h) = with_tree_new_node(|tree| {
        if xml {
            let namespace = if namespace.is_some() {
                turbo_dom_parser::rtdom::tree::Namespace::Html
            } else {
                turbo_dom_parser::rtdom::tree::Namespace::Other
            };
            tree.create_element_ns_units(&tag, namespace)
        } else {
            tree.create_element_units(&tag)
        }
    }) else {
        return;
    };
    let node = wrap(scope, h);
    rv.set(node.into());
}

fn doc_create_text_node(
    scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    mut rv: v8::ReturnValue,
) {
    let _dom = DomScope::for_object(scope, args.this());
    if receiver_handle(scope, &args, &[9]).is_none() {
        return;
    }
    if !require_arguments(scope, &args, 1) {
        return;
    }
    let Some(data) = dom_units(scope, args.get(0)) else {
        return;
    };
    let Some(h) = with_tree_new_node(|t| t.create_text_node_utf16(&data)) else {
        return;
    };
    let node = wrap(scope, h);
    rv.set(node.into());
}

fn doc_get_element_by_id<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue,
) {
    let _dom = DomScope::for_object(scope, args.this());
    if receiver_handle(scope, &args, &[9]).is_none() {
        return;
    }
    if !require_arguments(scope, &args, 1) {
        return;
    }
    let Some(id) = dom_units(scope, args.get(0)) else {
        return;
    };
    let found = with_tree(|t| {
        String::from_utf16(&id).map_or_else(
            |_| t.get_element_by_id_units(&id),
            |id| t.get_element_by_id(&id),
        )
    })
    .flatten();
    let v = wrap_opt(scope, found);
    rv.set(v);
}

fn doc_query_selector<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue,
) {
    let _dom = DomScope::for_object(scope, args.this());
    let Some(h) = receiver_handle(scope, &args, &[9]) else {
        return;
    };
    let Some(selector) = selector_argument(scope, &args, h, "querySelector") else {
        return;
    };
    let h = selector.node;
    let sel = selector.text();
    let units = selector.units.as_slice();
    let unit_path = selector.unit_path;
    let found = with_tree(|t| {
        if unit_path {
            t.query_selector_units(units)
        } else {
            t.query_selector(sel)
        }
    })
    .flatten();
    let v = wrap_opt(scope, found);
    rv.set(v);
}

fn doc_query_selector_all<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue,
) {
    let _dom = DomScope::for_object(scope, args.this());
    let Some(h) = receiver_handle(scope, &args, &[9]) else {
        return;
    };
    let Some(selector) = selector_argument(scope, &args, h, "querySelectorAll") else {
        return;
    };
    let h = selector.node;
    let sel = selector.text();
    let units = selector.units.as_slice();
    let unit_path = selector.unit_path;
    let handles: Vec<Handle> = with_tree(|t| {
        if unit_path {
            t.query_selector_all_units(units).to_vec()
        } else {
            t.query_selector_all(sel).to_vec()
        }
    })
    .unwrap_or_default();
    let arr = node_array(scope, handles);
    rv.set(arr.into());
}

// ---- install ---------------------------------------------------------------------------------

fn method_arity(name: &str) -> i32 {
    match name {
        "appendChild"
        | "removeChild"
        | "getAttribute"
        | "createAttribute"
        | "setAttributeNodeNS"
        | "getAttributeNode"
        | "setAttributeNode"
        | "removeAttributeNode"
        | "hasAttribute"
        | "removeAttribute"
        | "querySelector"
        | "querySelectorAll"
        | "dispatchEvent"
        | "matches"
        | "closest"
        | "contains"
        | "setCustomValidity"
        | "setRangeText"
        | "appendData"
        | "splitText"
        | "toggleAttribute"
        | "item"
        | "namedItem"
        | "getPropertyValue"
        | "getPropertyPriority"
        | "removeProperty"
        | "createElement"
        | "createTextNode"
        | "getElementById"
        | "createComment"
        | "__cascadeProp"
        | "__parseCssNative"
        | "containsNode"
        | "attachShadow" => 1,
        "insertBefore"
        | "replaceChild"
        | "setAttribute"
        | "addEventListener"
        | "removeEventListener"
        | "setSelectionRange"
        | "insertData"
        | "deleteData"
        | "substringData"
        | "insertAdjacentElement"
        | "insertAdjacentHTML"
        | "createAttributeNS"
        | "getAttributeNodeNS"
        | "hasAttributeNS"
        | "removeAttributeNS"
        | "getAttributeNS"
        | "setProperty"
        | "createElementNS" => 2,
        "replaceData" | "set" | "setAttributeNS" => 3,
        _ => 0,
    }
}

fn ownership_callback<'s, 'i, F>(
    scope: &mut v8::PinScope<'s, 'i>,
    args: v8::FunctionCallbackArguments<'s>,
    rv: v8::ReturnValue<'s>,
) where
    F: v8::MapFnTo<v8::FunctionCallback>
        + for<'a, 'b> Fn(
            &mut v8::PinScope<'a, 'b>,
            v8::FunctionCallbackArguments<'a>,
            v8::ReturnValue<'a>,
        ),
{
    #[cfg(feature = "native-entry-profile")]
    crate::native_entry_profile::record(|| format!("method:{}", std::any::type_name::<F>()));
    #[cfg(test)]
    profile_native_entry(std::any::type_name::<F>());
    #[cfg(all(test, feature = "fast-api-profile"))]
    let mut timing_since = fast_timing_start();
    #[cfg(all(test, feature = "fast-api-profile"))]
    let mut timing_phases = [0; 6];
    let caught = std::pin::pin!(v8::TryCatch::new(scope));
    let scope = &mut caught.init();
    #[cfg(all(test, feature = "host-internals"))]
    let _diagnostic = sampler_diagnostics::callback(scope, std::any::type_name::<F>());
    // Source documents can lose their last node edge during adoption. Keep
    // their actual wrappers/realms alive through private record projection.
    let owners = dom_ownership::pin_callback_owners(
        scope,
        args.this(),
        (0..args.length()).map(|index| args.get(index)),
    );
    #[cfg(all(test, feature = "fast-api-profile"))]
    fast_timing_mark(&mut timing_since, &mut timing_phases, 0);
    termination_checkpoint(scope, "method:pinned");
    if scope.has_terminated() {
        scope.rethrow();
        return;
    }
    if scope.is_execution_terminating() {
        return;
    }
    let reactions = custom_elements::reactions(scope);
    F::get()(scope, args, rv);
    #[cfg(all(test, feature = "fast-api-profile"))]
    fast_timing_mark(&mut timing_since, &mut timing_phases, 1);
    termination_checkpoint(scope, "method:called");
    if scope.has_terminated() {
        scope.rethrow();
        return;
    }
    if scope.is_execution_terminating() {
        return;
    }
    let exception = scope.exception();
    if exception.is_some() {
        scope.reset();
    }
    mutation_observers::flush(scope);
    #[cfg(all(test, feature = "fast-api-profile"))]
    fast_timing_mark(&mut timing_since, &mut timing_phases, 2);
    html_media::flush(scope);
    #[cfg(all(test, feature = "fast-api-profile"))]
    fast_timing_mark(&mut timing_since, &mut timing_phases, 3);
    reactions.flush(scope);
    #[cfg(all(test, feature = "fast-api-profile"))]
    fast_timing_mark(&mut timing_since, &mut timing_phases, 4);
    termination_checkpoint(scope, "method:flushed");
    if scope.has_terminated() || scope.is_execution_terminating() {
        scope.rethrow();
        return;
    }
    dom_ownership::reconcile_after_call(scope, &owners);
    #[cfg(all(test, feature = "fast-api-profile"))]
    fast_timing_mark(&mut timing_since, &mut timing_phases, 5);
    #[cfg(all(test, feature = "fast-api-profile"))]
    fast_timing_finish(timing_phases);
    termination_checkpoint(scope, "method:reconciled");
    if scope.has_terminated() {
        scope.rethrow();
        return;
    }
    if let Some(exception) = exception {
        scope.throw_exception(exception);
        scope.rethrow();
    }
}
fn method_template<'s, F>(
    scope: &mut v8::PinScope<'s, '_>,
    name: &str,
    _f: F,
) -> v8::Local<'s, v8::FunctionTemplate>
where
    F: v8::MapFnTo<v8::FunctionCallback>
        + for<'a, 'i> Fn(
            &mut v8::PinScope<'a, 'i>,
            v8::FunctionCallbackArguments<'a>,
            v8::ReturnValue<'a>,
        ),
{
    // DOM operations are callable methods, not constructors. Enforce that in
    // V8 itself rather than removing a property from a constructible function.
    let template = v8::FunctionTemplate::builder(ext!(FunctionCallback, ownership_callback::<F>))
        .constructor_behavior(v8::ConstructorBehavior::Throw)
        .length(method_arity(name))
        .build(scope);
    // invariant: engine-built name, far below V8's string length limit
    let name = v8::String::new(scope, name).unwrap();
    template.set_class_name(name);
    template.remove_prototype();
    template
}

fn fast_method_template<'s, F>(
    scope: &mut v8::PinScope<'s, '_>,
    name: &str,
    _f: F,
    overloads: &'static StaticFastOverloads,
    args: *const v8::fast_api::CTypeInfo,
) -> v8::Local<'s, v8::FunctionTemplate>
where
    F: v8::MapFnTo<v8::FunctionCallback>
        + for<'a, 'i> Fn(
            &mut v8::PinScope<'a, 'i>,
            v8::FunctionCallbackArguments<'a>,
            v8::ReturnValue<'a>,
        ),
{
    external_refs::record_raw(overloads.0[0].address());
    external_refs::record_raw(overloads.0[0].type_info() as *const _);
    external_refs::record_raw(args);
    external_refs::record_raw(overloads.0.as_ptr());
    let template = v8::FunctionTemplate::builder(ext!(FunctionCallback, ownership_callback::<F>))
        .constructor_behavior(v8::ConstructorBehavior::Throw)
        .length(method_arity(name))
        .build_fast(scope, &overloads.0);
    let name = v8::String::new(scope, name).unwrap();
    template.set_class_name(name);
    template.remove_prototype();
    template
}

fn bind_method<F>(scope: &mut v8::PinScope, obj: v8::Local<v8::Object>, name: &str, f: F)
where
    F: v8::MapFnTo<v8::FunctionCallback>
        + for<'a, 'i> Fn(
            &mut v8::PinScope<'a, 'i>,
            v8::FunctionCallbackArguments<'a>,
            v8::ReturnValue<'a>,
        ),
{
    let tmpl = method_template(scope, name, f);
    // invariant: engine template instantiation (stack_edge_tests covers stack exhaustion)
    let func = tmpl.get_function(scope).unwrap();
    // invariant: engine-built name, far below V8's string length limit
    let key = v8::String::new(scope, name).unwrap();
    func.set_name(key);
    obj.set(scope, key.into(), func.into());
}

/// Set a method (FunctionTemplate) on an object template.
fn tmpl_method<F>(scope: &mut v8::PinScope, tmpl: v8::Local<v8::ObjectTemplate>, name: &str, f: F)
where
    F: v8::MapFnTo<v8::FunctionCallback>
        + for<'a, 'i> Fn(
            &mut v8::PinScope<'a, 'i>,
            v8::FunctionCallbackArguments<'a>,
            v8::ReturnValue<'a>,
        ),
{
    let ft = method_template(scope, name, f);
    // invariant: engine-built name, far below V8's string length limit
    let key = v8::String::new(scope, name).unwrap();
    tmpl.set(key.into(), ft.into());
}

fn tmpl_getter(
    scope: &mut v8::PinScope,
    tmpl: v8::Local<v8::ObjectTemplate>,
    name: &str,
    g: impl v8::MapFnTo<v8::AccessorNameGetterCallback> + Copy,
) {
    // invariant: engine-built name, far below V8's string length limit
    let key = v8::String::new(scope, name).unwrap();
    tmpl.set_accessor(key.into(), ext!(AccessorNameGetterCallback, g));
}

fn ownership_setter<'s, 'i, S>(
    scope: &mut v8::PinScope<'s, 'i>,
    name: v8::Local<'s, v8::Name>,
    value: v8::Local<'s, v8::Value>,
    args: v8::PropertyCallbackArguments<'s>,
    rv: v8::ReturnValue<()>,
) where
    S: v8::MapFnTo<v8::AccessorNameSetterCallback>
        + for<'a, 'b> Fn(
            &mut v8::PinScope<'a, 'b>,
            v8::Local<'a, v8::Name>,
            v8::Local<'a, v8::Value>,
            v8::PropertyCallbackArguments<'a>,
            v8::ReturnValue<()>,
        ),
{
    #[cfg(feature = "native-entry-profile")]
    crate::native_entry_profile::record(|| format!("setter:{}", std::any::type_name::<S>()));
    let caught = std::pin::pin!(v8::TryCatch::new(scope));
    let scope = &mut caught.init();
    let owners = dom_ownership::pin_callback_owners(scope, args.holder(), [value]);
    termination_checkpoint(scope, "setter:pinned");
    if scope.has_terminated() {
        scope.rethrow();
        return;
    }
    if scope.is_execution_terminating() {
        return;
    }
    // Setters are [CEReactions] too (innerHTML, outerHTML, reflected attributes): their
    // custom element reactions run when the setter returns, element by element (turbo-dom#43).
    let reactions = custom_elements::reactions(scope);
    S::get()(scope, name, value, args, rv);
    termination_checkpoint(scope, "setter:called");
    if scope.has_terminated() {
        scope.rethrow();
        return;
    }
    if scope.is_execution_terminating() {
        return;
    }
    let exception = scope.exception();
    if exception.is_some() {
        scope.reset();
    }
    mutation_observers::flush(scope);
    html_media::flush(scope);
    reactions.flush(scope);
    termination_checkpoint(scope, "setter:flushed");
    if scope.has_terminated() || scope.is_execution_terminating() {
        scope.rethrow();
        return;
    }
    dom_ownership::reconcile_after_call(scope, &owners);
    termination_checkpoint(scope, "setter:reconciled");
    if scope.has_terminated() {
        scope.rethrow();
        return;
    }
    if let Some(exception) = exception {
        scope.throw_exception(exception);
        scope.rethrow();
    }
}
fn tmpl_accessor<S>(
    scope: &mut v8::PinScope,
    tmpl: v8::Local<v8::ObjectTemplate>,
    name: &str,
    g: impl v8::MapFnTo<v8::AccessorNameGetterCallback> + Copy,
    _s: S,
) where
    S: v8::MapFnTo<v8::AccessorNameSetterCallback>
        + for<'a, 'b> Fn(
            &mut v8::PinScope<'a, 'b>,
            v8::Local<'a, v8::Name>,
            v8::Local<'a, v8::Value>,
            v8::PropertyCallbackArguments<'a>,
            v8::ReturnValue<()>,
        ),
{
    // invariant: engine-built name, far below V8's string length limit
    let key = v8::String::new(scope, name).unwrap();
    tmpl.set_accessor_with_setter(
        key.into(),
        ext!(AccessorNameGetterCallback, g),
        ext!(AccessorNameSetterCallback, ownership_setter::<S>),
    );
}

/// Build the shared element template (methods + accessors).
fn build_el_template<'s>(scope: &mut v8::PinScope<'s, '_>) -> v8::Local<'s, v8::ObjectTemplate> {
    let tmpl = v8::ObjectTemplate::new(scope);
    tmpl.set_internal_field_count(2);

    tmpl_method(scope, tmpl, "attachShadow", el_attach_shadow);
    tmpl_getter(scope, tmpl, "shadowRoot", get_shadow_root);
    tmpl_getter(scope, tmpl, "host", get_shadow_host);
    tmpl_getter(scope, tmpl, "mode", get_shadow_mode);
    tmpl_getter(scope, tmpl, "__isShadowRoot", get_is_shadow_root);
    tmpl_method(scope, tmpl, "appendChild", el_append_child);
    tmpl_method(scope, tmpl, "removeChild", el_remove_child);
    tmpl_method(scope, tmpl, "insertBefore", el_insert_before);
    tmpl_method(scope, tmpl, "replaceChild", el_replace_child);
    tmpl_method(scope, tmpl, "setAttribute", el_set_attribute);
    tmpl_method(scope, tmpl, "getAttribute", el_get_attribute);
    tmpl_method(scope, tmpl, "getAttributeNode", el_get_attribute_node);
    tmpl_method(scope, tmpl, "getAttributeNodeNS", el_get_attribute_node_ns);
    tmpl_method(scope, tmpl, "setAttributeNodeNS", el_set_attribute_node);
    tmpl_accessor(scope, tmpl, "__attrValue", get_node_data, set_attr_value);
    tmpl_getter(scope, tmpl, "__attrOwner", get_attr_owner);
    tmpl_getter(scope, tmpl, "__attrSpecified", get_attr_specified);
    tmpl_method(scope, tmpl, "setAttributeNode", el_set_attribute_node);
    tmpl_method(scope, tmpl, "removeAttributeNode", el_remove_attribute_node);
    let has_attribute = fast_method_template(
        scope,
        "hasAttribute",
        el_has_attribute,
        &FAST_HAS_ATTRIBUTE_OVERLOADS,
        FAST_HAS_ATTRIBUTE_ARGS.as_ptr(),
    );
    let key = v8::String::new(scope, "hasAttribute").unwrap();
    tmpl.set(key.into(), has_attribute.into());
    tmpl_method(scope, tmpl, "removeAttribute", el_remove_attribute);
    tmpl_method(scope, tmpl, "querySelector", el_query_selector);
    let fragment_query = method_template(scope, "querySelector", fragment_query_selector);
    let key = v8::String::new(scope, "__fragmentQuerySelector").unwrap();
    tmpl.set(key.into(), fragment_query.into());
    tmpl_method(scope, tmpl, "querySelectorAll", el_query_selector_all);
    tmpl_method(scope, tmpl, "addEventListener", el_add_event_listener);
    tmpl_method(scope, tmpl, "removeEventListener", el_remove_event_listener);
    tmpl_method(scope, tmpl, "dispatchEvent", el_dispatch_event);
    tmpl_method(scope, tmpl, "matches", el_matches);
    tmpl_method(scope, tmpl, "closest", el_closest);
    tmpl_method(scope, tmpl, "contains", el_contains);
    let has_child_nodes = fast_method_template(
        scope,
        "hasChildNodes",
        el_has_child_nodes,
        &FAST_HAS_CHILD_NODES_OVERLOADS,
        FAST_HAS_CHILD_NODES_ARGS.as_ptr(),
    );
    let key = v8::String::new(scope, "hasChildNodes").unwrap();
    tmpl.set(key.into(), has_child_nodes.into());
    tmpl_method(scope, tmpl, "cloneNode", el_clone_node);
    tmpl_method(scope, tmpl, "getRootNode", el_get_root_node);
    tmpl_method(scope, tmpl, "append", el_append);
    tmpl_method(scope, tmpl, "prepend", el_prepend);
    tmpl_method(scope, tmpl, "remove", el_remove_self);
    tmpl_method(scope, tmpl, "focus", el_focus);
    tmpl_method(scope, tmpl, "blur", el_blur);
    tmpl_method(scope, tmpl, "click", el_click);
    tmpl_method(scope, tmpl, "scrollIntoView", el_scroll_into_view);
    // Form-control methods (no headless effect, but must exist so React's commit path
    // doesn't throw "not a function" and discard the SSR tree — see el_noop).
    tmpl_method(scope, tmpl, "setCustomValidity", el_noop);
    tmpl_method(scope, tmpl, "setSelectionRange", el_noop);
    tmpl_method(scope, tmpl, "setRangeText", el_noop);
    tmpl_method(scope, tmpl, "select", el_noop);
    tmpl_method(scope, tmpl, "scrollTo", el_noop);
    tmpl_method(scope, tmpl, "scrollBy", el_noop);
    tmpl_method(
        scope,
        tmpl,
        "getBoundingClientRect",
        el_get_bounding_client_rect,
    );
    // Text.splitText — native over rtdom's text storage (CharacterData's data methods are
    // document_basics.js's, over the native replaceCharacterData).
    tmpl_method(scope, tmpl, "splitText", el_split_text);
    // native cascade lookup (inherited-property resolution) used by getComputedStyle.
    tmpl_method(scope, tmpl, "__cascadeProp", el_cascade_prop);
    // ChildNode / ParentNode manipulation + insertAdjacent* + toggleAttribute + getAttributeNS (native).
    tmpl_method(scope, tmpl, "before", el_before);
    tmpl_method(scope, tmpl, "after", el_after);
    tmpl_method(scope, tmpl, "replaceWith", el_replace_with);
    tmpl_method(scope, tmpl, "replaceChildren", el_replace_children);
    tmpl_method(
        scope,
        tmpl,
        "insertAdjacentElement",
        el_insert_adjacent_element,
    );
    tmpl_method(scope, tmpl, "insertAdjacentHTML", el_insert_adjacent_html);
    tmpl_method(scope, tmpl, "toggleAttribute", el_toggle_attribute);
    tmpl_method(scope, tmpl, "getAttributeNS", el_get_attribute_ns);
    tmpl_method(scope, tmpl, "hasAttributeNS", el_has_attribute_ns);
    tmpl_method(scope, tmpl, "setAttributeNS", el_set_attribute_ns);
    tmpl_method(scope, tmpl, "removeAttributeNS", el_remove_attribute_ns);

    tmpl_getter(scope, tmpl, "tagName", get_tag_name);
    tmpl_getter(scope, tmpl, "parentNode", get_parent_node);
    tmpl_getter(scope, tmpl, "firstChild", get_first_child);
    tmpl_getter(scope, tmpl, "nextSibling", get_next_sibling);
    tmpl_getter(scope, tmpl, "style", get_style);
    tmpl_getter(scope, tmpl, "nodeType", get_node_type);
    tmpl_getter(scope, tmpl, "activeElement", get_active_element);
    tmpl_accessor(scope, tmpl, "data", get_node_data, set_node_data);
    tmpl_accessor(scope, tmpl, "nodeValue", get_node_data, set_node_data);
    tmpl_getter(scope, tmpl, "nodeName", get_node_name);
    tmpl_getter(scope, tmpl, "localName", get_local_name);
    tmpl_getter(scope, tmpl, "childNodes", get_child_nodes);
    tmpl_getter(scope, tmpl, "ownerDocument", get_owner_document);
    tmpl_accessor(scope, tmpl, "outerHTML", get_outer_html, set_outer_html);
    tmpl_getter(scope, tmpl, "children", get_children);
    tmpl_getter(scope, tmpl, "parentElement", get_parent_element);
    tmpl_getter(scope, tmpl, "firstElementChild", get_first_element_child);
    tmpl_getter(scope, tmpl, "nextElementSibling", get_next_element_sibling);
    tmpl_getter(scope, tmpl, "namespaceURI", get_namespace_uri);
    tmpl_getter(scope, tmpl, "prefix", get_prefix);
    tmpl_getter(scope, tmpl, "isConnected", get_is_connected);
    tmpl_getter(scope, tmpl, "attributes", get_attributes);
    tmpl_accessor(scope, tmpl, "innerHTML", get_inner_html, set_inner_html);

    tmpl_accessor(
        scope,
        tmpl,
        "textContent",
        get_text_content,
        set_text_content,
    );
    tmpl_accessor(scope, tmpl, "id", get_id, set_id);
    tmpl_accessor(scope, tmpl, "className", get_class_name, set_class_name);
    // editing.js owns contentEditable; it brand-checks through this getter.
    tmpl_getter(scope, tmpl, "contentEditable", get_content_editable);

    // Node-type constants on every node (`node.TEXT_NODE === 3`, …). dom-accessibility-api compares
    // `node.nodeType === node.TEXT_NODE`, so without these the accessible-name walk skips all text
    // nodes → empty names → getByRole({name}) finds nothing.
    for (name, val) in [
        ("ELEMENT_NODE", 1),
        ("ATTRIBUTE_NODE", 2),
        ("TEXT_NODE", 3),
        ("CDATA_SECTION_NODE", 4),
        ("PROCESSING_INSTRUCTION_NODE", 7),
        ("COMMENT_NODE", 8),
        ("DOCUMENT_NODE", 9),
        ("DOCUMENT_TYPE_NODE", 10),
        ("DOCUMENT_FRAGMENT_NODE", 11),
    ] {
        // invariant: engine-built name, far below V8's string length limit
        let key = v8::String::new(scope, name).unwrap();
        let v = v8::Integer::new(scope, val);
        tmpl.set(key.into(), v.into());
    }

    // Ordinary lookup preserves missing/own/inherited properties without a native callback.
    // Keep the diagnostic interceptor only when missing-member recording is enabled.
    let handler = v8::NamedPropertyHandlerConfiguration::new()
        .getter(ext!(NamedPropertyGetterCallback, missing_getter))
        .setter(ext!(NamedPropertySetterCallback, passthrough_setter))
        .flags(
            v8::PropertyHandlerFlags::NON_MASKING
                | v8::PropertyHandlerFlags::ONLY_INTERCEPT_STRINGS,
        );
    if log_enabled() {
        tmpl.set_named_property_handler(handler);
    }
    select_element::indexed_handler(tmpl);

    tmpl
}

fn counter_initial_font_size(scope: &mut v8::PinScope) -> f64 {
    use turbo_dom_parser::rtdom::computed_preferences::{
        default_computed_font_preferences, FontDefaultsPlatform,
    };
    let context = scope.get_current_context();
    context.get_slot::<ComputedFontDefaults>().map_or_else(
        || default_computed_font_preferences(FontDefaultsPlatform::Other).size_px,
        |defaults| defaults.preferences.size_px,
    )
}

#[cfg(test)]
#[path = "counter_math_0812_tests.rs"]
mod counter_math_0812_tests;

#[cfg(test)]
#[path = "fixed_static_origin_wpt_tests.rs"]
mod fixed_static_origin_wpt_tests;

fn parse_css_native(
    scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    mut rv: v8::ReturnValue,
) {
    let _dom = DomScope::for_object(scope, args.this());
    let source = args.get(0).to_rust_string_lossy(scope);
    if args.get(1).is_true() {
        rv.set_bool(cssom_parser::is_supported_property(&source));
        return;
    }
    if args.get(1).is_string() {
        let mode = args.get(1).to_rust_string_lossy(scope);
        if mode == "ordinary-type" {
            let name = args.get(2).to_rust_string_lossy(scope);
            let may_target =
                turbo_dom_parser::rtdom::query::parse_for_cascade(&source).map_or(true, |list| {
                    list.selectors()
                        .iter()
                        .any(|selector| selector.may_target_ordinary_type(&name))
                });
            rv.set_bool(may_target);
            return;
        }
        if parse_css_string_mode(scope, &source, &mode, &mut rv) {
            return;
        }
    }
    if args.get(2).is_true() {
        let parsed = cssom_parser::parse_one(&source);
        if let Some(text) = parsed.and_then(|parsed| v8::String::new(scope, &parsed)) {
            rv.set(text.into());
        } else {
            rv.set(v8::null(scope).into());
        }
        return;
    }
    let parsed = cssom_parser::parse(&source);
    if let Some(text) = v8::String::new(scope, &parsed) {
        rv.set(text.into());
    }
}

/// Handle the string-mode branches of `parse_css_native` (`"specificity"`, `"media"`). Returns
/// true when the mode was recognized and already handled.
fn parse_css_string_mode(
    scope: &mut v8::PinScope,
    source: &str,
    mode: &str,
    rv: &mut v8::ReturnValue,
) -> bool {
    match mode {
        "layer-path" => {
            if let Some(paths) = turbo_dom_layout::style::parse_layer_names(source) {
                if let [components] = paths.as_slice() {
                    let values: Option<Vec<_>> = components
                        .iter()
                        .map(|name| {
                            v8::String::new(scope, name).map(Into::<v8::Local<v8::Value>>::into)
                        })
                        .collect();
                    if let Some(values) = values {
                        rv.set(v8::Array::new_with_elements(scope, &values).into());
                    }
                }
            }
            true
        }
        "specificity" => {
            // turbo-dom#275: the selector list's complex selectors with their Selectors 4
            // specificity, flat as [text, a, b, c, ...]; undefined for an invalid list.
            if let Ok(list) = turbo_dom_parser::rtdom::query::parse_for_cascade(source) {
                let mut items: Vec<v8::Local<v8::Value>> = Vec::new();
                for selector in list.selectors() {
                    let (a, b, c) = selector.specificity();
                    items.push(v8::String::new(scope, selector.text()).unwrap().into());
                    for part in [a, b, c] {
                        items.push(v8::Number::new(scope, f64::from(part)).into());
                    }
                }
                rv.set(v8::Array::new_with_elements(scope, &items).into());
            }
            true
        }
        "counter-name" | "counter-prelude" => {
            let parsed = if mode == "counter-name" {
                cssom_parser::parse_counter_style_name(source)
            } else {
                cssom_parser::parse_counter_style_prelude(source)
            };
            if let Some((name, serialized)) = parsed {
                if let (Some(name), Some(serialized)) = (
                    v8::String::new(scope, &name),
                    v8::String::new(scope, &serialized),
                ) {
                    rv.set(
                        v8::Array::new_with_elements(scope, &[name.into(), serialized.into()])
                            .into(),
                    );
                }
            }
            true
        }
        "counter-descriptor" => {
            // Source is `name\0value`, with the name supplied by trusted JS.
            if let Some((name, value)) = source.split_once('\0') {
                let initial_font_size = counter_initial_font_size(scope);
                if let Some(text) =
                    cssom_parser::parse_counter_descriptor_with_font(name, value, initial_font_size)
                {
                    if let Some(text) = v8::String::new(scope, &text) {
                        rv.set(text.into());
                    }
                }
            }
            true
        }
        "counter-symbols" | "counter-symbol-count" => {
            if let Some((count, text)) = cssom_parser::parse_counter_symbols(source) {
                if mode == "counter-symbol-count" {
                    rv.set(v8::Number::new(scope, count as f64).into());
                } else if let Some(text) = v8::String::new(scope, &text) {
                    rv.set(text.into());
                }
            }
            true
        }
        "counter-system" => {
            if let Some((_, text)) = cssom_parser::parse_counter_system(source) {
                if let Some(text) = v8::String::new(scope, &text) {
                    rv.set(text.into());
                }
            }
            true
        }
        "media" => {
            if let Some(text) = v8::String::new(scope, &cssom_parser::parse_media(source)) {
                rv.set(text.into());
            }
            true
        }
        _ => false,
    }
}

/// Register the native stylesheet grammar parser before running the JS bootstrap.
// A projected prototype accessor must keep using the native tree, rather than
// capturing the instance's initial descriptor value. The uncached view retains
// the original ObjectTemplate callbacks without inheriting projected JS APIs.
fn dom_accessor_dispatch(
    scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    mut rv: v8::ReturnValue,
) {
    count_crossing();
    #[cfg(test)]
    {
        termination_checkpoint(scope, "node-type:entered");
        if scope.is_execution_terminating() {
            return;
        }
    }
    let receiver = args.this();
    let (_dom, handle) = enter_node(scope, receiver);
    let mut buffer = [std::mem::MaybeUninit::<u8>::uninit(); 256];
    let descriptor = args
        .data()
        .to_string(scope)
        .map(|data| data.to_rust_cow_lossy(scope, &mut buffer));
    let descriptor = descriptor.as_deref().unwrap_or("");
    let mut fields = descriptor.split('\0');
    let setter = fields.next() == Some("set");
    let owner = fields.next().unwrap_or("Node");
    let property = fields.next().unwrap_or("");
    #[cfg(feature = "native-entry-profile")]
    crate::native_entry_profile::record(|| {
        format!(
            "accessor:{}:{owner}.{property}",
            if setter { "set" } else { "get" }
        )
    });
    #[cfg(test)]
    profile_native_accessor(setter, owner, property);
    let (valid, kind) = handle
        .and_then(|h| {
            with_tree(|tree| {
                let kind = tree.node_type_id(h);
                let valid = match owner {
                    "Node" => true,
                    "Element" => kind == 1,
                    "Attr" => kind == 2,
                    "DocumentType" => kind == 10,
                    "HTMLElement" => kind == 1 && tree.namespace_id(h) == 0,
                    "SVGElement" => kind == 1 && tree.namespace_id(h) == 1,
                    "MathMLElement" => kind == 1 && tree.namespace_id(h) == 2,
                    "CharacterData" => matches!(kind, 3 | 4 | 7 | 8),
                    "Text" => matches!(kind, 3 | 4),
                    "Document" => kind == 9,
                    "DocumentFragment" => kind == 11,
                    "ShadowRoot" => kind == 11 && tree.is_shadow_root(h),
                    _ => owner.strip_prefix("HTML:").is_some_and(|names| {
                        kind == 1
                            && tree.namespace_id(h) == 0
                            && tree
                                .local_name(h)
                                .is_some_and(|local| names.split('|').any(|name| name == local))
                    }),
                };
                (valid, kind)
            })
        })
        .unwrap_or((false, 0));
    if !valid {
        let message = v8::String::new(scope, "Illegal invocation").unwrap();
        let error = v8::Exception::type_error(scope, message);
        scope.throw_exception(error);
        return;
    }
    // invariant: engine template instantiation (stack_edge_tests covers stack exhaustion)
    let handle = handle.unwrap();
    let Some(context) = receiver.get_creation_context(scope) else {
        return;
    };
    #[cfg(test)]
    {
        termination_checkpoint(scope, "node-type:validated");
        if scope.is_execution_terminating() {
            return;
        }
    }
    #[cfg(test)]
    let force_raw = NODE_TYPE_FORCE_RAW.with(std::cell::Cell::get);
    #[cfg(not(test))]
    let force_raw = false;
    #[cfg(test)]
    if force_raw && !setter && owner == "Node" && property == "nodeType" {
        NODE_TYPE_RAW_CALLS.with(|calls| calls.set(calls.get() + 1));
    }
    if !force_raw && !setter && owner == "Node" && property == "nodeType" {
        #[cfg(test)]
        NODE_TYPE_DIRECT_CALLS.with(|calls| calls.set(calls.get() + 1));
        rv.set(v8::Integer::new(scope, kind as i32).into());
        #[cfg(test)]
        {
            termination_checkpoint(scope, "node-type:direct-return");
        }
        return;
    }
    let scope = &mut v8::ContextScope::new(scope, context);
    #[cfg(test)]
    let tag_name_force_raw = TAG_NAME_FORCE_RAW.with(std::cell::Cell::get);
    #[cfg(not(test))]
    let tag_name_force_raw = false;
    if !setter && owner == "Element" && property == "tagName" {
        #[cfg(test)]
        if tag_name_force_raw {
            TAG_NAME_RAW_CALLS.with(|calls| calls.set(calls.get() + 1));
        }
        if !tag_name_force_raw {
            #[cfg(test)]
            TAG_NAME_DIRECT_CALLS.with(|calls| calls.set(calls.get() + 1));
            let tag = with_tree(|tree| tree.tag_name_utf16(handle))
                .flatten()
                .unwrap_or_default();
            rv.set(unit_string(scope, &tag).into());
            return;
        }
    }
    let pool_key = (
        DOM_ID.with(|id| id.get()),
        DOM.with(|d| d.borrow().as_ref().map_or(0, |state| state.serial)),
    );
    let pooled = RAW_VIEWS.with(|views| {
        let mut views = views.borrow_mut();
        if views.0 != pool_key {
            *views = (pool_key, Vec::new());
        }
        views.1.pop()
    });
    let mut kept = pooled.and_then(|weak| {
        let raw = weak.to_local(scope);
        #[cfg(test)]
        if raw.is_none() {
            RAW_VIEWS_RECLAIMED.with(|reclaimed| reclaimed.set(reclaimed.get() + 1));
        }
        raw.map(|raw| (raw, weak))
    });
    let raw = match &kept {
        Some((raw, _)) => *raw,
        None => {
            // invariant: natives run under the DomScope of an installed DOM
            let template = DOM.with(|d| d.borrow().as_ref().unwrap().el_template.clone());
            let template = dom_ownership::local(scope, template);
            // invariant: engine template instantiation (stack_edge_tests covers stack exhaustion)
            let raw = template.new_instance(scope).unwrap();
            #[cfg(test)]
            RAW_VIEWS_BUILT.with(|built| built.set(built.get() + 1));
            raw
        }
    };
    let handle = v8::Integer::new_from_unsigned(scope, handle.raw());
    raw.set_internal_field(0, handle.into());
    let owner = owner_tag(scope, DOM_ID.with(|id| id.get()));
    raw.set_internal_field(1, owner.into());
    // invariant: engine-built name, far below V8's string length limit
    let key = v8::String::new(scope, property).unwrap();
    if setter {
        raw.set(scope, key.into(), args.get(0));
    } else if let Some(value) = raw.get(scope, key.into()) {
        rv.set(value);
    }
    #[cfg(test)]
    {
        termination_checkpoint(scope, "node-type:raw-return");
        if scope.is_execution_terminating() {
            return;
        }
    }
    // Back to the pool (a reentrant dispatch took another): the view is the caller's again
    // only if the tree it was made for is still current. A pooled view keeps its weak handle.
    let weak = kept
        .take()
        .map_or_else(|| v8::Weak::new(scope, raw), |(_, weak)| weak);
    RAW_VIEWS.with(|views| {
        let mut views = views.borrow_mut();
        if views.0 == pool_key && views.1.len() < 8 {
            views.1.push(weak);
        }
    });
}

#[cfg(test)]
thread_local! {
    /// Engine-JS -> native crossings through the DOM natives the perf gates watch
    /// (`dom_accessor_dispatch`, `document_basics::dispatch`, `form_controls_native`).
    pub(crate) static NATIVE_CROSSINGS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Count one native crossing (tests only; the perf gate in `perf_gates_tests`).
#[inline]
fn count_crossing() {
    #[cfg(test)]
    NATIVE_CROSSINGS.with(|calls| calls.set(calls.get() + 1));
}

#[cfg(test)]
thread_local! {
    static PROFILE_NATIVE_ENTRIES: std::cell::RefCell<Option<HashMap<String, usize>>> =
        const { std::cell::RefCell::new(None) };
}

#[cfg(all(test, feature = "fast-api-profile"))]
thread_local! {
    static FAST_TIMING: std::cell::RefCell<Option<FastTiming>> =
        const { std::cell::RefCell::new(None) };
}

#[cfg(all(test, feature = "fast-api-profile"))]
#[derive(Clone, Copy, Default)]
struct FastTiming {
    phases_ns: [u128; 6],
    conversion_ns: u128,
    calls: u64,
    conversions: u64,
}

#[cfg(all(test, feature = "fast-api-profile"))]
fn fast_timing_start() -> Option<std::time::Instant> {
    FAST_TIMING.with(|timing| timing.borrow().as_ref().map(|_| std::time::Instant::now()))
}

#[cfg(all(test, feature = "fast-api-profile"))]
fn fast_timing_mark(since: &mut Option<std::time::Instant>, phases: &mut [u128; 6], phase: usize) {
    if let Some(start) = since.as_mut() {
        let now = std::time::Instant::now();
        phases[phase] = now.duration_since(*start).as_nanos();
        *start = now;
    }
}

#[cfg(all(test, feature = "fast-api-profile"))]
fn fast_timing_finish(phases: [u128; 6]) {
    FAST_TIMING.with(|timing| {
        if let Some(timing) = timing.borrow_mut().as_mut() {
            timing.calls += 1;
            for (total, sample) in timing.phases_ns.iter_mut().zip(phases) {
                *total += sample;
            }
        }
    });
}

#[cfg(all(test, feature = "fast-api-profile"))]
fn fast_timing_conversion(start: Option<std::time::Instant>) {
    if let Some(start) = start {
        FAST_TIMING.with(|timing| {
            if let Some(timing) = timing.borrow_mut().as_mut() {
                timing.conversions += 1;
                timing.conversion_ns += start.elapsed().as_nanos();
            }
        });
    }
}

#[cfg(test)]
fn profile_native_entry(name: &str) {
    PROFILE_NATIVE_ENTRIES.with(|entries| {
        if let Some(entries) = entries.borrow_mut().as_mut() {
            *entries.entry(name.to_owned()).or_default() += 1;
        }
    });
}

#[cfg(test)]
fn profile_native_accessor(setter: bool, owner: &str, property: &str) {
    PROFILE_NATIVE_ENTRIES.with(|entries| {
        if let Some(entries) = entries.borrow_mut().as_mut() {
            *entries
                .entry(format!("accessor:{setter}:{owner}:{property}"))
                .or_default() += 1;
        }
    });
}

#[cfg(test)]
fn take_native_entry_profile() -> Vec<(String, usize)> {
    PROFILE_NATIVE_ENTRIES.with(|entries| {
        let mut rows: Vec<_> = entries
            .borrow_mut()
            .take()
            .unwrap_or_default()
            .into_iter()
            .collect();
        rows.sort_unstable_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        rows
    })
}

#[cfg(test)]
thread_local! {
    static NODE_TYPE_FORCE_RAW: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static TAG_NAME_FORCE_RAW: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static TAG_NAME_RAW_CALLS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    static TAG_NAME_DIRECT_CALLS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    static NODE_TYPE_RAW_CALLS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    static NODE_TYPE_DIRECT_CALLS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// Raw views `dom_accessor_dispatch` instantiated (the perf gate in `perf_gates_tests`).
    pub(super) static RAW_VIEWS_BUILT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// Pooled raw views collected by V8 before their next reuse.
    pub(super) static RAW_VIEWS_RECLAIMED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

thread_local! {
    /// `dom_accessor_dispatch`'s raw template views for one (DOM id, tree serial): reused
    /// across calls instead of a template instance per call, taken while a call uses one (a
    /// reentrant dispatch takes another). Weak: a view nothing uses is collectable, and none
    /// outlives its isolate.
    static RAW_VIEWS: RefCell<((u64, u64), Vec<v8::Weak<v8::Object>>)> = RefCell::new(((u64::MAX, 0), Vec::new()));
}

fn make_dom_accessor(
    scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    mut rv: v8::ReturnValue,
) {
    let property = args.get(0).to_rust_string_lossy(scope);
    let setter = args.get(1).boolean_value(scope);
    let owner = args.get(2).to_rust_string_lossy(scope);
    let operation = if setter { "set" } else { "get" };
    // invariant: engine-built name, far below V8's string length limit
    let data = v8::String::new(scope, &format!("{operation}\0{owner}\0{property}")).unwrap();
    let template = v8::FunctionTemplate::builder(ext!(FunctionCallback, dom_accessor_dispatch))
        .data(data.into())
        .constructor_behavior(v8::ConstructorBehavior::Throw)
        .length(i32::from(setter))
        .build(scope);
    // invariant: engine-built name, far below V8's string length limit
    let name = v8::String::new(scope, &format!("{operation} {property}")).unwrap();
    template.set_class_name(name);
    template.remove_prototype();
    if let Some(function) = template.get_function(scope) {
        rv.set(function.into());
    }
}

fn native_dom_function_dispatch(
    scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    mut rv: v8::ReturnValue,
) {
    #[cfg(feature = "native-entry-profile")]
    crate::native_entry_profile::record(|| "dispatch:native_dom_function".to_owned());
    let Some(Ok(data)) = template_data::of_call(scope, &args).map(v8::Local::<v8::Array>::try_from)
    else {
        return;
    };
    let Some(delegate) = data
        .get_index(scope, 0)
        .and_then(|value| v8::Local::<v8::Function>::try_from(value).ok())
    else {
        return;
    };
    let require_new = data
        .get_index(scope, 1)
        .is_some_and(|value| value.boolean_value(scope));
    if require_new && !args.is_construct_call() {
        // An interface may name its own call-without-new message (Blink's legacy
        // factory functions say "Failed to construct 'Option': Please use the 'new' …").
        if let Some(message) = data.get_index(scope, 4).and_then(|m| m.to_string(scope)) {
            let error = v8::Exception::type_error(scope, message);
            scope.throw_exception(error);
        }
        return;
    }
    let values: Vec<_> = (0..args.length()).map(|index| args.get(index)).collect();
    let class_construct = data
        .get_index(scope, 2)
        .is_some_and(|value| value.boolean_value(scope));
    if class_construct && args.is_construct_call() {
        let Some(construct) = data
            .get_index(scope, 3)
            .and_then(|value| v8::Local::<v8::Function>::try_from(value).ok())
        else {
            return;
        };
        let arguments = v8::Array::new_with_elements(scope, &values);
        let receiver = v8::undefined(scope).into();
        if let Some(value) = construct.call(
            scope,
            receiver,
            &[delegate.into(), arguments.into(), args.new_target()],
        ) {
            rv.set(value);
        }
        return;
    }
    if let Some(value) = delegate.call(scope, args.this().into(), &values) {
        rv.set(value);
    }
}

/// A trusted host image source's current state for `createPattern`.
/// The host must update this when its bitmap or frame is closed or resized.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(i32)]
pub enum CanvasImageSourceState {
    CssImage = 1,
    ImageBitmap = 2,
    DetachedImageBitmap = 3,
    OffscreenCanvas = 4,
    EmptyOffscreenCanvas = 5,
    VideoFrame = 6,
    ClosedVideoFrame = 7,
    /// A host-loaded SVG image with usable content.
    SvgImage = 8,
    /// An SVG image for which loading is not complete.
    LoadingSvgImage = 9,
    /// An SVG image whose resource could not be decoded.
    BrokenSvgImage = 10,
    /// A genuine HTML video with a host-decoded current frame.
    Video = 11,
    /// A genuine HTML video with no current decoded frame.
    EmptyVideo = 12,
}

/// Set private identity and state on a genuine embedder-owned image source.
/// Never clear the brand on close: detached objects keep their type identity.
pub fn set_canvas_image_source_state(
    scope: &mut v8::PinScope,
    source: v8::Local<v8::Object>,
    state: CanvasImageSourceState,
) {
    let name = v8::String::new(scope, "turbo-dom.CanvasImageSource.brand").unwrap();
    let key = v8::Private::for_api(scope, Some(name));
    let value = v8::Integer::new(scope, state as i32);
    source.set_private(scope, key, value.into());
    // Any lifecycle update invalidates host pixels until the provider publishes
    // a matching immutable snapshot. Existing patterns retain their old record.
    let name = v8::String::new(scope, "turbo-dom.CanvasImageSource.pixels").unwrap();
    let pixels_key = v8::Private::for_api(scope, Some(name));
    let empty = v8::null(scope);
    source.set_private(scope, pixels_key, empty.into());
}

// Captured only in the document-private canvas host record. Page script never
// receives this setter; it is for embedders that own and validate the source.
fn native_canvas_host_set_source_state<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue,
) {
    let Ok(source) = v8::Local::<v8::Object>::try_from(args.get(0)) else {
        return;
    };
    if !args.get(1).is_string() {
        return;
    }
    let state = match args.get(1).to_rust_string_lossy(scope).as_str() {
        "image-bitmap" => CanvasImageSourceState::ImageBitmap,
        "detached-image-bitmap" => CanvasImageSourceState::DetachedImageBitmap,
        "offscreen-canvas" => CanvasImageSourceState::OffscreenCanvas,
        "empty-offscreen-canvas" => CanvasImageSourceState::EmptyOffscreenCanvas,
        "video-frame" => CanvasImageSourceState::VideoFrame,
        "closed-video-frame" => CanvasImageSourceState::ClosedVideoFrame,
        "svg-image" => CanvasImageSourceState::SvgImage,
        "loading-svg-image" => CanvasImageSourceState::LoadingSvgImage,
        "broken-svg-image" => CanvasImageSourceState::BrokenSvgImage,
        "video" => CanvasImageSourceState::Video,
        "empty-video" => CanvasImageSourceState::EmptyVideo,
        _ => return,
    };
    if matches!(
        state,
        CanvasImageSourceState::SvgImage
            | CanvasImageSourceState::LoadingSvgImage
            | CanvasImageSourceState::BrokenSvgImage
    ) {
        let (_dom, handle) = enter_node(scope, source);
        let valid = handle
            .and_then(|id| {
                with_tree(|tree| {
                    tree.node_type_id(id) == 1
                        && tree.namespace_id(id) == 1
                        && tree.local_name(id) == Some("image")
                })
            })
            .unwrap_or(false);
        if !valid {
            return;
        }
    }
    if matches!(
        state,
        CanvasImageSourceState::Video | CanvasImageSourceState::EmptyVideo
    ) {
        let (_dom, handle) = enter_node(scope, source);
        let valid = handle
            .and_then(|id| {
                with_tree(|tree| {
                    tree.node_type_id(id) == 1
                        && tree.namespace_id(id) == 0
                        && tree.local_name(id) == Some("video")
                })
            })
            .unwrap_or(false);
        if !valid {
            return;
        }
    }
    set_canvas_image_source_state(scope, source, state);
    rv.set_bool(true);
}

// Host-only immutable source snapshots. The JS bridge validates and copies the
// bytes before setting this slot; callers cannot obtain this function from a page.
fn native_canvas_host_pixel_record(
    scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    mut rv: v8::ReturnValue,
) {
    let Ok(source) = v8::Local::<v8::Object>::try_from(args.get(0)) else {
        return;
    };
    let name = v8::String::new(scope, "turbo-dom.CanvasImageSource.pixels").unwrap();
    let key = v8::Private::for_api(scope, Some(name));
    if args.length() == 2 {
        source.set_private(scope, key, args.get(1));
    } else if let Some(record) = source.get_private(scope, key).filter(|v| v.is_object()) {
        rv.set(record);
    }
}

// VideoFrame metadata is isolated from mutable page properties and follows the
// object across same-isolate realms, including after its pixel data is closed.
fn native_canvas_frame_record(
    scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    mut rv: v8::ReturnValue,
) {
    let Ok(source) = v8::Local::<v8::Object>::try_from(args.get(0)) else {
        return;
    };
    let name = v8::String::new(scope, "turbo-dom.VideoFrame.metadata").unwrap();
    let key = v8::Private::for_api(scope, Some(name));
    if args.length() == 2 && args.get(1).is_object() {
        source.set_private(scope, key, args.get(1));
    } else if let Some(record) = source.get_private(scope, key).filter(|v| v.is_object()) {
        rv.set(record);
    }
}

// VideoColorSpace metadata uses its own isolate-private key so that genuine
// objects retain their brand across same-isolate realms.
fn native_canvas_color_record(
    scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    mut rv: v8::ReturnValue,
) {
    let Ok(source) = v8::Local::<v8::Object>::try_from(args.get(0)) else {
        return;
    };
    let name = v8::String::new(scope, "turbo-dom.VideoColorSpace.metadata").unwrap();
    let key = v8::Private::for_api(scope, Some(name));
    if args.length() == 2 && args.get(1).is_object() {
        source.set_private(scope, key, args.get(1));
    } else if let Some(record) = source.get_private(scope, key).filter(|v| v.is_object()) {
        rv.set(record);
    }
}

// Freeze only a verified tuple origin, before page script can relax a domain or
// move nodes. Opaque and unknown contexts never share canvas pixels.
fn native_canvas_capture_document_origin(
    scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    _rv: v8::ReturnValue,
) {
    let Ok(document) = v8::Local::<v8::Object>::try_from(args.get(0)) else {
        return;
    };
    let name = v8::String::new(scope, "turbo-dom.CanvasDocument.origin").unwrap();
    let key = v8::Private::for_api(scope, Some(name));
    if document
        .get_private(scope, key)
        .is_some_and(|value| !value.is_undefined())
    {
        return;
    }
    if args.length() < 2 {
        return;
    }
    let verified = document.get_creation_context(scope).and_then(|context| {
        let token = context.get_security_token(scope);
        if !token.is_string() {
            return None;
        }
        let origin = args
            .get(1)
            .is_string()
            .then(|| args.get(1).to_rust_string_lossy(scope));
        (origin.as_deref() == Some(token.to_rust_string_lossy(scope).as_str())
            && origin.as_deref() != Some("null"))
        .then_some(token)
    });
    if let Some(token) = verified {
        document.set_private(scope, key, token);
    } else {
        // Freeze an explicit opaque sentinel. A later token change must not
        // upgrade an opaque document into a tuple origin.
        let opaque = v8::null(scope);
        document.set_private(scope, key, opaque.into());
    }
}

fn native_canvas_same_document_origin(
    scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    mut rv: v8::ReturnValue,
) {
    let (Ok(first), Ok(second)) = (
        v8::Local::<v8::Object>::try_from(args.get(0)),
        v8::Local::<v8::Object>::try_from(args.get(1)),
    ) else {
        rv.set_bool(false);
        return;
    };
    if first.strict_equals(second.into()) {
        rv.set_bool(true);
        return;
    }
    let name = v8::String::new(scope, "turbo-dom.CanvasDocument.origin").unwrap();
    let key = v8::Private::for_api(scope, Some(name));
    let same = first
        .get_private(scope, key)
        .filter(|v| v.is_string())
        .zip(second.get_private(scope, key).filter(|v| v.is_string()))
        .is_some_and(|(a, b)| a.strict_equals(b));
    rv.set_bool(same);
}

// Host image state is copied into a private, null-prototype record by html_image.js.
fn native_canvas_image_readiness<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue,
) {
    if let Ok(image) = v8::Local::<v8::Object>::try_from(args.get(0)) {
        collection_records::image_service_call(scope, image, "ensure");
    }
    let Some(state) = v8::Local::<v8::Object>::try_from(args.get(0))
        .ok()
        .and_then(|image| collection_records::get(scope, image))
        .and_then(|record| v8::Local::<v8::Object>::try_from(record).ok())
        .and_then(|record| {
            let key = v8::String::new(scope, "imageState")?;
            record.get(scope, key.into())
        })
        .and_then(|state| v8::Local::<v8::Object>::try_from(state).ok())
    else {
        rv.set_int32(0);
        return;
    };
    fn read<'s>(
        scope: &mut v8::PinScope<'s, '_>,
        state: v8::Local<'s, v8::Object>,
        name: &str,
    ) -> Option<v8::Local<'s, v8::Value>> {
        let key = v8::String::new(scope, name).unwrap();
        state.get(scope, key.into())
    }
    let complete = read(scope, state, "complete").is_some_and(|v| v.is_true());
    let width = read(scope, state, "naturalWidth")
        .and_then(|v| v.uint32_value(scope))
        .unwrap_or(0);
    let height = read(scope, state, "naturalHeight")
        .and_then(|v| v.uint32_value(scope))
        .unwrap_or(0);
    let source =
        read(scope, state, "currentSrc").is_some_and(|v| !v.to_rust_string_lossy(scope).is_empty());
    rv.set_int32(if complete && width > 0 && height > 0 {
        1
    } else if complete && source {
        2
    } else {
        0
    });
}

fn native_canvas_image_source_brand(
    scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    mut rv: v8::ReturnValue,
) {
    let Ok(source) = v8::Local::<v8::Object>::try_from(args.get(0)) else {
        rv.set_int32(0);
        return;
    };
    let name = v8::String::new(scope, "turbo-dom.CanvasImageSource.brand").unwrap();
    let key = v8::Private::for_api(scope, Some(name));
    let state = source
        .get_private(scope, key)
        .and_then(|value| value.int32_value(scope))
        .unwrap_or(0);
    rv.set_int32(state);
}

// A private slot brands 2D contexts across same-isolate realms.
fn native_canvas_context_owner(
    scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    mut rv: v8::ReturnValue,
) {
    let Ok(context) = v8::Local::<v8::Object>::try_from(args.get(0)) else {
        return;
    };
    let name = v8::String::new(scope, "turbo-dom.Canvas2D.owner").unwrap();
    let key = v8::Private::for_api(scope, Some(name));
    if args.length() > 1 && args.get(1).is_object() {
        context.set_private(scope, key, args.get(1));
    } else if let Some(owner) = context.get_private(scope, key).filter(|v| v.is_object()) {
        rv.set(owner);
    }
}

// Keep pattern state private while allowing same-isolate realm sharing.
fn native_canvas_pattern_record(
    scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    mut rv: v8::ReturnValue,
) {
    let Ok(pattern) = v8::Local::<v8::Object>::try_from(args.get(0)) else {
        return;
    };
    let name = v8::String::new(scope, "turbo-dom.CanvasPattern.record").unwrap();
    let key = v8::Private::for_api(scope, Some(name));
    if args.length() > 1 && args.get(1).is_object() {
        pattern.set_private(scope, key, args.get(1));
    } else if let Some(record) = pattern.get_private(scope, key).filter(|v| v.is_object()) {
        rv.set(record);
    }
}

// A V8 private slot carries the path across same-isolate realms without exposing
// the operation list to script or relying on its prototype.
fn native_path_record(
    scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    mut rv: v8::ReturnValue,
) {
    let Ok(path) = v8::Local::<v8::Object>::try_from(args.get(0)) else {
        return;
    };
    let name = v8::String::new(scope, "turbo-dom.Path2D.record").unwrap();
    let key = v8::Private::for_api(scope, Some(name));
    if args.length() > 1 && args.get(1).is_array() {
        path.set_private(scope, key, args.get(1));
    } else if let Some(record) = path.get_private(scope, key).filter(|v| v.is_array()) {
        rv.set(record);
    }
}

fn native_range_record(
    scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    mut rv: v8::ReturnValue,
) {
    let key_name = v8::String::new(scope, "turbo-dom.Range.record").unwrap();
    let key = v8::Private::for_api(scope, Some(key_name));
    let receiver = if args.get(0).is_undefined() && args.get(1).is_object() {
        let template = v8::ObjectTemplate::new(scope);
        template.set_internal_field_count(1);
        // invariant: engine template instantiation (stack_edge_tests covers stack exhaustion)
        let object = template.new_instance(scope).unwrap();
        if args.get(2).is_object() {
            object.set_prototype(scope, args.get(2));
        }
        Some(object)
    } else {
        v8::Local::<v8::Object>::try_from(args.get(0)).ok()
    };
    if let Some(receiver) = receiver {
        if args.length() > 1 && args.get(1).is_object() {
            let record = args.get(1);
            receiver.set_private(scope, key, record);
            if args.get(0).is_undefined() {
                if let Ok(record) = v8::Local::<v8::Object>::try_from(record) {
                    range_live::register(scope, record);
                }
            }
            rv.set(if args.get(0).is_undefined() {
                receiver.into()
            } else {
                record
            });
            return;
        }
        if let Some(record) = receiver
            .get_private(scope, key)
            .filter(|value| value.is_object())
        {
            if let Ok(record) = v8::Local::<v8::Object>::try_from(record) {
                let operation = args
                    .get(3)
                    .is_string()
                    .then(|| args.get(3).to_rust_string_lossy(scope));
                if operation.as_deref() == Some("copy") {
                    if let Ok(source) = v8::Local::<v8::Object>::try_from(args.get(2)) {
                        if let Some(source) = source
                            .get_private(scope, key)
                            .and_then(|value| v8::Local::<v8::Object>::try_from(value).ok())
                        {
                            range_live::clone_parser_record(scope, source, record);
                        }
                    }
                } else {
                    range_live::read_parser_record(scope, record, operation.as_deref());
                }
            }
            rv.set(record);
            return;
        }
    }
    let message = v8::String::new(scope, "Illegal invocation").unwrap();
    let error = v8::Exception::type_error(scope, message);
    scope.throw_exception(error);
}

/// Interfaces without a constructor: Chrome 156 throws "Illegal constructor" when one is
/// called without `new` (probed on 156.0.8078.47); every other interface constructor says
/// "Failed to construct 'X': Please use the 'new' operator, …".
const ILLEGAL_CONSTRUCTORS: &str =
    "Node Element HTMLDocument ShadowRoot SVGElement SVGSVGElement MathMLElement \
     CharacterData Attr DocumentType CDATASection ProcessingInstruction NodeList \
     HTMLCollection DOMTokenList NamedNodeMap CSSStyleDeclaration CSSRule StyleSheet \
     MediaList MutationRecord HTMLUnknownElement CSSRuleList StyleSheetList \
     CSSStyleRule CSSImportRule TextTrackCueList TextTrack DOMImplementation \
     XMLDocument AbstractRange NodeRange XPathExpression XPathResult ValidityState \
     HTMLFormControlsCollection RadioNodeList HTMLOptionsCollection ElementInternals \
     CustomStateSet FragmentDirective CSSPseudoElement Window";

fn screen_orientation_active(
    scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    mut rv: v8::ReturnValue,
) {
    rv.set_bool(false);
    let Ok(document) = v8::Local::<v8::Object>::try_from(args.get(0)) else {
        return;
    };
    let _owner = DomScope::for_object(scope, document);
    let Some(node) = handle_of(scope, document) else {
        return;
    };
    let is_document = with_tree(|tree| node == tree.root()).unwrap_or(false);
    let id = DOM_ID.with(std::cell::Cell::get);
    rv.set_bool(is_document && frame_identity::document_live(id));
}

// The implementation closure stays in V8's private function data. This is a
// native callable over the facade's live guest state, not a source-string mask.
fn native_function_factory<'s>(scope: &mut v8::PinScope<'s, '_>) -> v8::Local<'s, v8::Function> {
    let global = scope.get_current_context().global(scope);
    let reflect_key = v8::String::new(scope, "Reflect").unwrap();
    let construct_key = v8::String::new(scope, "construct").unwrap();
    // invariant: install-time intrinsic lookup, before page script runs
    let reflect = global.get(scope, reflect_key.into()).unwrap();
    // invariant: install-time intrinsic lookup, before page script runs
    let reflect = v8::Local::<v8::Object>::try_from(reflect).unwrap();
    // invariant: install-time intrinsic lookup, before page script runs
    let construct = reflect.get(scope, construct_key.into()).unwrap();
    // invariant: install-time table entry, before page script runs
    let construct = template_data::key(scope, construct).unwrap();
    v8::FunctionTemplate::builder(ext!(FunctionCallback, make_native_dom_function))
        .data(construct)
        .constructor_behavior(v8::ConstructorBehavior::Throw)
        .build(scope)
        .get_function(scope)
        // invariant: engine template instantiation (stack_edge_tests covers stack exhaustion)
        .unwrap()
}

fn make_native_dom_function(
    scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    mut rv: v8::ReturnValue,
) {
    #[cfg(feature = "native-entry-profile")]
    crate::native_entry_profile::record(|| "dispatch:make_native_dom_function".to_owned());
    let Ok(delegate) = v8::Local::<v8::Function>::try_from(args.get(0)) else {
        let message = v8::String::new(scope, "Expected a function").unwrap();
        let error = v8::Exception::type_error(scope, message);
        scope.throw_exception(error);
        return;
    };
    let name = args.get(1).to_rust_string_lossy(scope);
    let length = args.get(2).int32_value(scope).unwrap_or(0).max(0);
    let constructor = args.get(3).boolean_value(scope);
    let class_construct = args.get(4).boolean_value(scope);
    let require_new = if args.get(5).is_undefined() {
        constructor
    } else {
        args.get(5).boolean_value(scope)
    };
    let require_new = v8::Boolean::new(scope, require_new);
    let class_construct = v8::Boolean::new(scope, class_construct);
    let call_message = if args.get(6).is_string() {
        args.get(6)
    } else {
        // Blink's message for an interface constructor called as a function (turbo-dom#173).
        let message = if ILLEGAL_CONSTRUCTORS
            .split_whitespace()
            .any(|known| known == name)
        {
            "Illegal constructor".to_owned()
        } else {
            format!("Failed to construct '{name}': Please use the 'new' operator, this DOM object constructor cannot be called as a function.")
        };
        // invariant: engine-built name, far below V8's string length limit
        v8::String::new(scope, &message).unwrap().into()
    };
    let Some(construct) = template_data::of_call(scope, &args) else {
        return;
    };
    let data = v8::Array::new_with_elements(
        scope,
        &[
            delegate.into(),
            require_new.into(),
            class_construct.into(),
            construct,
            call_message,
        ],
    );
    let Some(key) = template_data::key(scope, data.into()) else {
        return;
    };
    let template =
        v8::FunctionTemplate::builder(ext!(FunctionCallback, native_dom_function_dispatch))
            .data(key)
            .constructor_behavior(if constructor {
                v8::ConstructorBehavior::Allow
            } else {
                v8::ConstructorBehavior::Throw
            })
            .length(length)
            .build(scope);
    // invariant: engine-built name, far below V8's string length limit
    let name = v8::String::new(scope, &name).unwrap();
    template.set_class_name(name);
    if !constructor {
        template.remove_prototype();
    }
    if let Some(function) = template.get_function(scope) {
        rv.set(function.into());
    }
}

// Named-property objects preserve Web IDL's non-masking lookup rules. The
// dispatch closure owns its guest/host capability state and is only kept in V8
// callback data; no backing map is projected as a JavaScript property.
fn named_dispatch<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: &v8::PropertyCallbackArguments<'s>,
    operation: &str,
    name: Option<v8::Local<'s, v8::Name>>,
    value: Option<v8::Local<'s, v8::Value>>,
) -> Option<v8::Local<'s, v8::Value>> {
    let callback =
        v8::Local::<v8::Function>::try_from(template_data::of_property(scope, args)?).ok()?;
    let operation = v8::String::new(scope, operation)?;
    let name = name
        .map(Into::into)
        .unwrap_or_else(|| v8::undefined(scope).into());
    let value = value.unwrap_or_else(|| v8::undefined(scope).into());
    callback.call(
        scope,
        args.holder().into(),
        &[operation.into(), name, value],
    )
}
/// [`named_dispatch`] for a setter or deleter, which also receives V8's should-throw mode:
/// an exotic object without an indexed setter / deleter throws Blink's TypeError only
/// where the write must throw (strict mode) and refuses quietly otherwise.
fn named_mutation_dispatch<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: &v8::PropertyCallbackArguments<'s>,
    operation: &str,
    name: v8::Local<'s, v8::Name>,
    value: Option<v8::Local<'s, v8::Value>>,
) -> Option<v8::Local<'s, v8::Value>> {
    let callback =
        v8::Local::<v8::Function>::try_from(template_data::of_property(scope, args)?).ok()?;
    let operation = v8::String::new(scope, operation)?;
    let value = value.unwrap_or_else(|| v8::undefined(scope).into());
    let throws = interceptor_mode::should_throw(scope, args);
    let throws = v8::Boolean::new(scope, throws);
    callback.call(
        scope,
        args.holder().into(),
        &[operation.into(), name.into(), value, throws.into()],
    )
}
fn named_getter<'s, 'i>(
    scope: &mut v8::PinScope<'s, 'i>,
    name: v8::Local<'s, v8::Name>,
    args: v8::PropertyCallbackArguments<'s>,
    mut rv: v8::ReturnValue,
) -> v8::Intercepted {
    if let Some(value) = named_dispatch(scope, &args, "get", Some(name), None) {
        if !value.is_undefined() {
            rv.set(value);
            return v8::Intercepted::kYes;
        }
    }
    v8::Intercepted::kNo
}
fn named_query<'s, 'i>(
    scope: &mut v8::PinScope<'s, 'i>,
    name: v8::Local<'s, v8::Name>,
    args: v8::PropertyCallbackArguments<'s>,
    rv: v8::ReturnValue<v8::Integer>,
) -> v8::Intercepted {
    named_query_operation(scope, name, args, rv, "descriptor")
}
// A lookup descriptor is distinct from the descriptor exposed to JavaScript.
// This lets Web IDL ordinary-set lookup ignore virtual named read-only entries.
fn named_query_extended<'s, 'i>(
    scope: &mut v8::PinScope<'s, 'i>,
    name: v8::Local<'s, v8::Name>,
    args: v8::PropertyCallbackArguments<'s>,
    rv: v8::ReturnValue<v8::Integer>,
) -> v8::Intercepted {
    named_query_operation(scope, name, args, rv, "query")
}
fn named_query_operation<'s, 'i>(
    scope: &mut v8::PinScope<'s, 'i>,
    name: v8::Local<'s, v8::Name>,
    args: v8::PropertyCallbackArguments<'s>,
    mut rv: v8::ReturnValue<v8::Integer>,
    operation: &str,
) -> v8::Intercepted {
    if let Some(descriptor) = named_dispatch(scope, &args, operation, Some(name), None)
        .and_then(|value| v8::Local::<v8::Object>::try_from(value).ok())
    {
        let mut attributes = 0;
        for (field, flag) in [("writable", 1), ("enumerable", 2), ("configurable", 4)] {
            // invariant: engine-built name, far below V8's string length limit
            let key = v8::String::new(scope, field).unwrap();
            if descriptor
                .get(scope, key.into())
                .is_some_and(|value| !value.is_true())
            {
                attributes |= flag;
            }
        }
        rv.set_int32(attributes);
        return v8::Intercepted::kYes;
    }
    if named_dispatch(scope, &args, "has", Some(name), None).is_some_and(|value| value.is_true()) {
        rv.set_int32(0);
        return v8::Intercepted::kYes;
    }
    v8::Intercepted::kNo
}
fn named_descriptor<'s, 'i>(
    scope: &mut v8::PinScope<'s, 'i>,
    name: v8::Local<'s, v8::Name>,
    args: v8::PropertyCallbackArguments<'s>,
    mut rv: v8::ReturnValue,
) -> v8::Intercepted {
    if let Some(value) = named_dispatch(scope, &args, "descriptor", Some(name), None) {
        if value.is_object() {
            rv.set(value);
            return v8::Intercepted::kYes;
        }
    }
    v8::Intercepted::kNo
}
fn named_enumerator<'s, 'i>(
    scope: &mut v8::PinScope<'s, 'i>,
    args: v8::PropertyCallbackArguments<'s>,
    mut rv: v8::ReturnValue<v8::Array>,
) {
    if let Some(value) = named_dispatch(scope, &args, "keys", None, None)
        .and_then(|value| v8::Local::<v8::Array>::try_from(value).ok())
    {
        rv.set(value);
    }
}
fn named_setter<'s, 'i, T: 'static>(
    scope: &mut v8::PinScope<'s, 'i>,
    name: v8::Local<'s, v8::Name>,
    value: v8::Local<'s, v8::Value>,
    args: v8::PropertyCallbackArguments<'s>,
    mut rv: v8::ReturnValue<T>,
) -> v8::Intercepted
where
    for<'cb> v8::ReturnValue<'cb, T>: NamedMutationResult,
{
    if let Some(result) = named_mutation_dispatch(scope, &args, "set", name, Some(value)) {
        if result.is_undefined() {
            return v8::Intercepted::kNo;
        }
        rv.set_success(result.is_true());
        return v8::Intercepted::kYes;
    }
    v8::Intercepted::kYes
}
fn named_deleter<'s, 'i>(
    scope: &mut v8::PinScope<'s, 'i>,
    name: v8::Local<'s, v8::Name>,
    args: v8::PropertyCallbackArguments<'s>,
    mut rv: v8::ReturnValue<v8::Boolean>,
) -> v8::Intercepted {
    if let Some(result) = named_mutation_dispatch(scope, &args, "delete", name, None) {
        if result.is_undefined() {
            return v8::Intercepted::kNo;
        }
        rv.set_bool(result.is_true());
    }
    v8::Intercepted::kYes
}
fn named_definer<'s, 'i, T: 'static>(
    scope: &mut v8::PinScope<'s, 'i>,
    name: v8::Local<'s, v8::Name>,
    descriptor: &v8::PropertyDescriptor,
    args: v8::PropertyCallbackArguments<'s>,
    mut rv: v8::ReturnValue<T>,
) -> v8::Intercepted
where
    for<'cb> v8::ReturnValue<'cb, T>: NamedMutationResult,
{
    let object = v8::Object::new(scope);
    let fields = [
        (
            "configurable",
            descriptor.has_configurable(),
            descriptor.configurable(),
        ),
        (
            "enumerable",
            descriptor.has_enumerable(),
            descriptor.enumerable(),
        ),
        ("writable", descriptor.has_writable(), descriptor.writable()),
    ];
    for (name, present, value) in fields {
        if present {
            // invariant: engine-built name, far below V8's string length limit
            let key = v8::String::new(scope, name).unwrap();
            let value = v8::Boolean::new(scope, value);
            object.set(scope, key.into(), value.into());
        }
    }
    for (name, present, value) in [
        (
            "value",
            descriptor.has_value(),
            descriptor.has_value().then(|| descriptor.value()),
        ),
        (
            "get",
            descriptor.has_get(),
            descriptor.has_get().then(|| descriptor.get()),
        ),
        (
            "set",
            descriptor.has_set(),
            descriptor.has_set().then(|| descriptor.set()),
        ),
    ] {
        if present {
            // invariant: engine-built name, far below V8's string length limit
            let key = v8::String::new(scope, name).unwrap();
            // invariant: value produced by engine code, never page input
            object.set(scope, key.into(), value.unwrap());
        }
    }
    // The dispatcher also receives V8's should-throw mode: an interface whose definer rejects a
    // descriptor throws only where the definition must (Object.defineProperty) and reports the
    // Reflect form quietly, as Blink's interceptors do (HTMLOptionsCollection accessors).
    let Some(Ok(callback)) =
        template_data::of_property(scope, &args).map(v8::Local::<v8::Function>::try_from)
    else {
        return v8::Intercepted::kYes;
    };
    let operation = v8::String::new(scope, "define").unwrap();
    let throws = interceptor_mode::should_throw(scope, &args);
    let throws = v8::Boolean::new(scope, throws);
    if let Some(result) = callback.call(
        scope,
        args.holder().into(),
        &[operation.into(), name.into(), object.into(), throws.into()],
    ) {
        if result.is_undefined() {
            return v8::Intercepted::kNo;
        }
        rv.set_success(result.is_true());
    }
    v8::Intercepted::kYes
}
fn indexed_name<'s>(scope: &mut v8::PinScope<'s, '_>, index: u32) -> v8::Local<'s, v8::Name> {
    // invariant: engine-built name, far below V8's string length limit
    v8::String::new(scope, &index.to_string()).unwrap().into()
}
fn indexed_getter<'s, 'i>(
    scope: &mut v8::PinScope<'s, 'i>,
    index: u32,
    args: v8::PropertyCallbackArguments<'s>,
    rv: v8::ReturnValue,
) -> v8::Intercepted {
    let name = indexed_name(scope, index);
    named_getter(scope, name, args, rv)
}
fn indexed_query<'s, 'i>(
    scope: &mut v8::PinScope<'s, 'i>,
    index: u32,
    args: v8::PropertyCallbackArguments<'s>,
    rv: v8::ReturnValue<v8::Integer>,
) -> v8::Intercepted {
    let name = indexed_name(scope, index);
    named_query(scope, name, args, rv)
}
fn indexed_descriptor<'s, 'i>(
    scope: &mut v8::PinScope<'s, 'i>,
    index: u32,
    args: v8::PropertyCallbackArguments<'s>,
    rv: v8::ReturnValue,
) -> v8::Intercepted {
    let name = indexed_name(scope, index);
    named_descriptor(scope, name, args, rv)
}
fn indexed_setter<'s, 'i, T: 'static>(
    scope: &mut v8::PinScope<'s, 'i>,
    index: u32,
    value: v8::Local<'s, v8::Value>,
    args: v8::PropertyCallbackArguments<'s>,
    rv: v8::ReturnValue<T>,
) -> v8::Intercepted
where
    for<'cb> v8::ReturnValue<'cb, T>: NamedMutationResult,
{
    let name = indexed_name(scope, index);
    named_setter(scope, name, value, args, rv)
}
fn indexed_deleter<'s, 'i>(
    scope: &mut v8::PinScope<'s, 'i>,
    index: u32,
    args: v8::PropertyCallbackArguments<'s>,
    rv: v8::ReturnValue<v8::Boolean>,
) -> v8::Intercepted {
    let name = indexed_name(scope, index);
    named_deleter(scope, name, args, rv)
}
fn indexed_definer<'s, 'i, T: 'static>(
    scope: &mut v8::PinScope<'s, 'i>,
    index: u32,
    descriptor: &v8::PropertyDescriptor,
    args: v8::PropertyCallbackArguments<'s>,
    rv: v8::ReturnValue<T>,
) -> v8::Intercepted
where
    for<'cb> v8::ReturnValue<'cb, T>: NamedMutationResult,
{
    let name = indexed_name(scope, index);
    named_definer(scope, name, descriptor, args, rv)
}
fn indexed_enumerator<'s, 'i>(
    scope: &mut v8::PinScope<'s, 'i>,
    args: v8::PropertyCallbackArguments<'s>,
    mut rv: v8::ReturnValue<v8::Array>,
) {
    if let Some(value) = named_dispatch(scope, &args, "indices", None, None)
        .and_then(|value| v8::Local::<v8::Array>::try_from(value).ok())
    {
        rv.set(value);
    }
}
fn make_native_named_object(
    scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    mut rv: v8::ReturnValue,
) {
    if !(args.get(0).is_object() || args.get(0).is_null()) || !args.get(1).is_function() {
        let message =
            v8::String::new(scope, "Expected a prototype and named-property dispatcher").unwrap();
        let error = v8::Exception::type_error(scope, message);
        scope.throw_exception(error);
        return;
    }
    let Some(data) = template_data::key(scope, args.get(1)) else {
        return;
    };
    let template = v8::ObjectTemplate::new(scope);
    let named = v8::NamedPropertyHandlerConfiguration::new()
        .getter(ext!(NamedPropertyGetterCallback, named_getter))
        .setter(ext!(NamedPropertySetterCallback, named_setter));
    let named = if args.get(4).is_true() {
        named.query(ext!(NamedPropertyQueryCallback, named_query_extended))
    } else {
        named.query(ext!(NamedPropertyQueryCallback, named_query))
    };
    template.set_named_property_handler(
        named
            .descriptor(ext!(NamedPropertyDescriptorCallback, named_descriptor))
            .deleter(ext!(NamedPropertyDeleterCallback, named_deleter))
            .enumerator(ext!(NamedPropertyEnumeratorCallback, named_enumerator))
            .definer(ext!(NamedPropertyDefinerCallback, named_definer))
            .data(data)
            .flags(if args.get(3).is_true() {
                v8::PropertyHandlerFlags::ONLY_INTERCEPT_STRINGS
            } else {
                v8::PropertyHandlerFlags::NON_MASKING
                    | v8::PropertyHandlerFlags::ONLY_INTERCEPT_STRINGS
            }),
    );
    if args.get(2).is_true() {
        template.set_indexed_property_handler(
            v8::IndexedPropertyHandlerConfiguration::new()
                .getter(ext!(IndexedPropertyGetterCallback, indexed_getter))
                .setter(ext!(IndexedPropertySetterCallback, indexed_setter))
                .query(ext!(IndexedPropertyQueryCallback, indexed_query))
                .descriptor(ext!(IndexedPropertyDescriptorCallback, indexed_descriptor))
                .deleter(ext!(IndexedPropertyDeleterCallback, indexed_deleter))
                .enumerator(ext!(IndexedPropertyEnumeratorCallback, indexed_enumerator))
                .definer(ext!(IndexedPropertyDefinerCallback, indexed_definer))
                .data(data),
        );
    }
    if let Some(object) = template.new_instance(scope) {
        object.set_prototype(scope, args.get(0));
        rv.set(object.into());
    }
}

fn normalize_computed_color(
    scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    mut rv: v8::ReturnValue,
) {
    let value = arg_str(scope, &args, 0);
    let normalized =
        turbo_dom_parser::rtdom::color::canonicalize_color(&value, true).unwrap_or(value);
    if let Some(value) = v8::String::new(scope, &normalized) {
        rv.set(value.into());
    }
}

/// `__canvasColorNative(text)`: a canvas `fillStyle` / `strokeStyle` / `shadowColor` value
/// parsed with turbo-dom's CSS colour parser and serialized as Chrome reads it back, or
/// `null` for a value the canvas ignores (turbo-dom#108). `currentcolor` is the caller's.
fn canvas_color_native(
    scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    mut rv: v8::ReturnValue,
) {
    let value = arg_str(scope, &args, 0);
    match turbo_dom_parser::rtdom::color::parse_color(&value) {
        Some(color) => {
            if let Some(text) = v8::String::new(scope, &color.canvas_serialization()) {
                rv.set(text.into());
            }
        }
        None => rv.set_null(),
    }
}

// Keep the native creation-context slot's private wrapper identity stable.
struct ComputedFontDefaults {
    preferences: turbo_dom_parser::rtdom::computed_preferences::ComputedFontPreferences<'static>,
}

/// Host font preferences, retained as native scalars rather than guest properties.
/// macOS defaults match the independent Chrome control; other platforms retain
/// the conventional Times New Roman preference pending a matching local oracle.
pub fn set_computed_font_defaults(
    context: v8::Local<v8::Context>,
    family: &str,
    size: f64,
) -> bool {
    use turbo_dom_parser::rtdom::computed_preferences::computed_font_preferences;
    let Ok(preferences) = computed_font_preferences(std::borrow::Cow::Borrowed(family), size)
    else {
        return false;
    };
    context.set_slot(std::rc::Rc::new(ComputedFontDefaults {
        preferences: preferences.into_owned(),
    }));
    true
}

fn computed_font_context<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut result: v8::ReturnValue,
) {
    let Ok(element) = v8::Local::<v8::Object>::try_from(args.get(0)) else {
        return;
    };
    let _owner = DomScope::for_object(scope, element);
    if handle_of(scope, element).is_none() {
        return;
    }
    let Some((document, root)) = with_tree(|tree| {
        let root = tree
            .children(tree.root())
            .into_iter()
            .find(|node| tree.node_type_id(*node) == 1);
        (tree.root(), root)
    }) else {
        return;
    };
    let document = wrap(scope, document);
    let context = document
        .get_creation_context(scope)
        .unwrap_or_else(|| scope.get_current_context());
    let defaults = context.get_slot::<ComputedFontDefaults>();
    use turbo_dom_parser::rtdom::computed_preferences::{
        default_computed_font_preferences, FontDefaultsPlatform,
    };
    let platform = if cfg!(target_os = "macos") {
        FontDefaultsPlatform::MacOs
    } else {
        FontDefaultsPlatform::Other
    };
    let fallback = default_computed_font_preferences(platform);
    let preferences = defaults
        .as_ref()
        .map_or(&fallback, |defaults| &defaults.preferences);
    let family = preferences.family.as_ref();
    let size = preferences.size_px;
    // invariant: engine-built name, far below V8's string length limit
    let family = v8::String::new(scope, family).unwrap();
    let size = v8::Number::new(scope, size);
    let composed_parent = shadow_slots::composed_parent(scope, element).filter(|parent| {
        handle_of(scope, *parent)
            .is_some_and(|handle| with_tree(|tree| tree.node_type_id(handle) == 1).unwrap_or(false))
    });
    let parent = if let Some(parent) = composed_parent {
        parent.into()
    } else {
        v8::null(scope).into()
    };
    let root = if let Some(root) = root {
        wrap(scope, root).into()
    } else {
        v8::null(scope).into()
    };
    let active = DOM.with(|dom| {
        dom.borrow()
            .as_ref()
            .is_some_and(|state| state.browsing_context)
    });
    let active = v8::Boolean::new(scope, active);
    result.set(
        v8::Array::new_with_elements(
            scope,
            &[family.into(), size.into(), parent, root, active.into()],
        )
        .into(),
    );
}

pub fn register_css_parser(scope: &mut v8::PinScope) {
    let global = scope.get_current_context().global(scope);
    if let Some(namespace) = engine_namespace(scope) {
        let own_box = v8::Boolean::new(scope, cfg!(feature = "host-internals"));
        set_prop(scope, namespace, "cachedOwnBoxEnabled", own_box.into());
        token_contains::register(scope, namespace);
    }
    bind_method(scope, global, "__parseCssNative", parse_css_native);
    css_shorthand::register(scope, global);
    bind_method(
        scope,
        global,
        "__computedFontContext",
        computed_font_context,
    );
    bind_method(
        scope,
        global,
        "__normalizeComputedColor",
        normalize_computed_color,
    );
    bind_method(scope, global, "__canvasColorNative", canvas_color_native);
    bind_method(
        scope,
        global,
        "__canvasResetNative",
        image_data::canvas_reset,
    );
    bind_method(scope, global, "__canvasProxyNative", image_data::is_proxy);
    bind_method(scope, global, "__imageDataRecordNative", image_data::record);
    bind_method(
        scope,
        global,
        "__imageDataFloat16Native",
        image_data::float16,
    );
    bind_method(
        scope,
        global,
        "__canvasMeasureTextNative",
        canvas_text::measure_text_native,
    );
    bind_method(
        scope,
        global,
        "__canvasLengthUnitNative",
        canvas_text::length_unit_native,
    );
    bind_method(
        scope,
        global,
        "__computedStyleVersion",
        computed_style_version,
    );
    bind_method(
        scope,
        global,
        "__computedStyleSelectorVersion",
        computed_style_selector_version,
    );
    bind_method(
        scope,
        global,
        "__computedStyleGeneration",
        computed_style_generation,
    );
    bind_method(
        scope,
        global,
        "__computedStyleFilter",
        computed_style_filter,
    );
    bind_method(scope, global, "__computedStyleTouch", computed_style_touch);
    #[cfg(test)]
    bind_method(scope, global, "__noteCascadeRun", note_cascade_run);
    #[cfg(test)]
    bind_method(
        scope,
        global,
        "__notePresentedMembership",
        note_presented_membership,
    );
    #[cfg(test)]
    bind_method(
        scope,
        global,
        "__noteEffectValidation",
        note_effect_validation,
    );
    #[cfg(test)]
    {
        if scope.get_slot::<EffectRefreshCounts>().is_none() {
            scope.set_slot(EffectRefreshCounts {
                values: std::cell::Cell::new([0; 19]),
                action: std::cell::Cell::new(None),
            });
        }
        // Diagnostics must not fabricate CE/observer/ownership epilogues.
        let template = v8::FunctionTemplate::builder(ext!(FunctionCallback, note_effect_refresh))
            .constructor_behavior(v8::ConstructorBehavior::Throw)
            .build(scope);
        template.remove_prototype();
        let function = template.get_function(scope).unwrap();
        let key = v8::String::new(scope, "__noteEffectRefresh").unwrap();
        global.set(scope, key.into(), function.into());
    }
    #[cfg(test)]
    bind_method(scope, global, "__noteCssUpdatePass", note_css_update_pass);
    #[cfg(test)]
    bind_method(scope, global, "__noteStyleLookup", note_style_lookup);
    #[cfg(test)]
    bind_method(scope, global, "__noteEntryBuild", note_entry_build);
    #[cfg(test)]
    bind_method(scope, global, "__noteSheetRead", note_sheet_read);
    #[cfg(test)]
    bind_method(scope, global, "__noteRuleProbe", note_rule_probe);
    #[cfg(test)]
    bind_method(scope, global, "__noteStyleShare", note_style_share);
    #[cfg(test)]
    bind_method(scope, global, "__styleShareOff", style_share_off);
    let template = fast_method_template(
        scope,
        "__cssomEpoch",
        cssom_epoch,
        &FAST_CSSOM_EPOCH_OVERLOADS,
        FAST_CSSOM_EPOCH_ARGS.as_ptr(),
    );
    let function = template.get_function(scope).unwrap();
    let key = v8::String::new(scope, "__cssomEpoch").unwrap();
    function.set_name(key);
    global.set(scope, key.into(), function.into());
    let template = fast_method_template(
        scope,
        "__styleStateEpoch",
        style_state_epoch,
        &FAST_STYLE_STATE_EPOCH_OVERLOADS,
        FAST_STYLE_STATE_EPOCH_ARGS.as_ptr(),
    );
    let function = template.get_function(scope).unwrap();
    let key = v8::String::new(scope, "__styleStateEpoch").unwrap();
    function.set_name(key);
    global.set(scope, key.into(), function.into());
    bind_method(scope, global, "__bumpStyleState", bump_style_state_native);
    bind_method(scope, global, "__bumpCssomEpoch", bump_cssom_epoch);
    let template = fast_method_template(
        scope,
        "__cssomStructureEpoch",
        cssom_structure_epoch,
        &FAST_CSSOM_STRUCTURE_EPOCH_OVERLOADS,
        FAST_CSSOM_STRUCTURE_EPOCH_ARGS.as_ptr(),
    );
    let function = template.get_function(scope).unwrap();
    let key = v8::String::new(scope, "__cssomStructureEpoch").unwrap();
    function.set_name(key);
    global.set(scope, key.into(), function.into());
    bind_method(scope, global, "__bumpCssomStructure", bump_cssom_structure);
}

thread_local! {
    /// The CSSOM epoch getComputedStyle keys a reused computed style on (turbo-test#125). It is
    /// shared by every realm on the thread, not kept per realm (turbo-dom#113): a realm can read
    /// another realm's element (a parent reading an iframe's), and a CSSOM edit runs in the realm
    /// that owns the sheet, so a per-realm epoch left the reader's reuse stale.
    static CSSOM_EPOCH: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    /// The CSSOM structure epoch (turbo-dom#307): bumped with `CSSOM_EPOCH` by every CSSOM change
    /// except a rule declaration write, which no rule entry reads. A sheet's rule entries are
    /// kept across entry builds while it holds; shared by every realm like `CSSOM_EPOCH`.
    static CSSOM_STRUCTURE_EPOCH: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

thread_local! {
    /// The live-state epoch getComputedStyle keys a reused computed style on when its cascade
    /// read a selector over live form / popover / dialog state (`:invalid`, `:checked`,
    /// `:placeholder-shown`, `:popover-open`, `:modal`, `:open`, ...): every change of that state
    /// that the tree version does not see bumps it (control values, option selectedness, custom
    /// validity, user validity, the indeterminate flag, ElementInternals validity / disabled /
    /// owner, file selections, the popover stack, modal dialogs, an opened picker). Shared by
    /// every realm on the thread, like `CSSOM_EPOCH`.
    static STYLE_STATE_EPOCH: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// Advance the live-state epoch (see `STYLE_STATE_EPOCH`).
pub(super) fn bump_style_state() {
    STYLE_STATE_EPOCH.with(|epoch| epoch.set(epoch.get() + 1));
}

pub(super) fn host_style_revisions() -> (u64, u64) {
    (
        CSSOM_EPOCH.with(std::cell::Cell::get),
        STYLE_STATE_EPOCH.with(std::cell::Cell::get),
    )
}

/// The current live-state epoch (see `STYLE_STATE_EPOCH`).
fn style_state_epoch(
    scope: &mut v8::PinScope,
    _args: v8::FunctionCallbackArguments,
    mut result: v8::ReturnValue,
) {
    let epoch = STYLE_STATE_EPOCH.with(std::cell::Cell::get);
    result.set(v8::Number::new(scope, epoch as f64).into());
}

/// `__bumpStyleState()`: the JS-side state stores (control values, option selectedness, custom
/// and user validity, ElementInternals, file selections) report a change.
fn bump_style_state_native(
    _scope: &mut v8::PinScope,
    _args: v8::FunctionCallbackArguments,
    _result: v8::ReturnValue,
) {
    bump_style_state();
}

#[cfg(test)]
thread_local! {
    /// Fresh computed-style calculations on this thread, counted by the test-only
    /// `__noteCascadeRun` hook so tests can assert getComputedStyle's reuse (turbo-test#125).
    static CASCADE_RUNS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// The fresh computed-style calculations counted so far (see `CASCADE_RUNS`).
#[cfg(test)]
fn cascade_runs() -> u64 {
    CASCADE_RUNS.with(std::cell::Cell::get)
}

#[cfg(test)]
thread_local! {
    static PRESENTED_MEMBERSHIP: std::cell::Cell<(u64,u64)> = const { std::cell::Cell::new((0,0)) };
}
#[cfg(test)]
fn presented_membership() -> (u64, u64) {
    PRESENTED_MEMBERSHIP.with(std::cell::Cell::get)
}
#[cfg(test)]
fn note_presented_membership(
    _scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    _rv: v8::ReturnValue,
) {
    let count = v8::Local::<v8::Number>::try_from(args.get(0))
        .unwrap()
        .value() as u64;
    let probes = v8::Local::<v8::Number>::try_from(args.get(1))
        .ok()
        .map_or(0, |value| value.value() as u64);
    PRESENTED_MEMBERSHIP.with(|total| {
        let old = total.get();
        total.set((old.0 + count, old.1 + probes));
    });
}

#[cfg(test)]
struct EffectRefreshCounts {
    values: std::cell::Cell<[u64; 19]>,
    action: std::cell::Cell<Option<fn(&mut v8::PinScope)>>,
}

#[cfg(test)]
fn effect_refresh_counts(isolate: &v8::Isolate) -> [u64; 19] {
    isolate
        .get_slot::<EffectRefreshCounts>()
        .map_or([0; 19], |counts| counts.values.get())
}

#[cfg(test)]
fn note_effect_refresh(
    scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    mut rv: v8::ReturnValue,
) {
    #[cfg(feature = "native-entry-profile")]
    crate::native_entry_profile::record(|| "dispatch:note_effect_refresh".to_owned());
    #[cfg(not(feature = "host-internals"))]
    let _ = &mut rv;
    let index = v8::Local::<v8::Number>::try_from(args.get(0))
        .unwrap()
        .value() as usize;
    #[cfg(all(test, feature = "host-internals"))]
    {
        let number = |at| {
            v8::Local::<v8::Number>::try_from(args.get(at))
                .ok()
                .map_or(0, |value| value.value() as u64)
        };
        let value = sampler_diagnostics::note(scope, index, number(1), number(2));
        rv.set(v8::Number::new(scope, value as f64).into());
    }
    // Snapshot callbacks survive in V8 while Rust isolate slots do not.
    if scope.get_slot::<EffectRefreshCounts>().is_none() {
        scope.set_slot(EffectRefreshCounts {
            values: std::cell::Cell::new([0; 19]),
            action: std::cell::Cell::new(None),
        });
    }
    let action = scope.get_slot::<EffectRefreshCounts>().and_then(|counts| {
        let mut values = counts.values.get();
        if let Some(value) = values.get_mut(index) {
            *value += 1;
        }
        counts.values.set(values);
        (index == 18).then(|| counts.action.take()).flatten()
    });
    if let Some(action) = action {
        action(scope);
    }
}

/// Counts one fresh computed-style calculation (the test-only `__noteCascadeRun` hook).
#[cfg(test)]
fn note_cascade_run(
    _scope: &mut v8::PinScope,
    _args: v8::FunctionCallbackArguments,
    _rv: v8::ReturnValue,
) {
    CASCADE_RUNS.with(|runs| runs.set(runs.get() + 1));
}

#[cfg(test)]
thread_local! {
    static EFFECT_VALIDATIONS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

#[cfg(all(test, feature = "host-internals"))]
fn effect_validations() -> u64 {
    EFFECT_VALIDATIONS.with(std::cell::Cell::get)
}

#[cfg(test)]
fn note_effect_validation(
    _scope: &mut v8::PinScope,
    _args: v8::FunctionCallbackArguments,
    _rv: v8::ReturnValue,
) {
    EFFECT_VALIDATIONS.with(|visits| visits.set(visits.get() + 1));
}

#[cfg(test)]
thread_local! {
    /// CSS animation / transition update passes (animations.js `cssUpdate` running its update
    /// steps) on this thread, counted by the test-only `__noteCssUpdatePass` hook.
    static CSS_UPDATE_PASSES: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// The CSS animation / transition update passes counted so far (see `CSS_UPDATE_PASSES`).
#[cfg(test)]
fn css_update_passes() -> u64 {
    CSS_UPDATE_PASSES.with(std::cell::Cell::get)
}

/// Counts one CSS animation / transition update pass (the test-only `__noteCssUpdatePass` hook).
#[cfg(test)]
fn note_css_update_pass(
    _scope: &mut v8::PinScope,
    _args: v8::FunctionCallbackArguments,
    _rv: v8::ReturnValue,
) {
    CSS_UPDATE_PASSES.with(|passes| passes.set(passes.get() + 1));
}

#[cfg(test)]
thread_local! {
    /// Computed-style cache lookups on this thread (a `computeStyleSnapshot` call that missed
    /// its read-local snapshot map), counted by the test-only `__noteStyleLookup` hook so tests
    /// can bound how many element styles one read resolves.
    static STYLE_LOOKUPS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// The computed-style cache lookups counted so far (see `STYLE_LOOKUPS`).
#[cfg(test)]
fn style_lookups() -> u64 {
    STYLE_LOOKUPS.with(std::cell::Cell::get)
}

/// Counts one computed-style cache lookup (the test-only `__noteStyleLookup` hook).
#[cfg(test)]
fn note_style_lookup(
    _scope: &mut v8::PinScope,
    _args: v8::FunctionCallbackArguments,
    _rv: v8::ReturnValue,
) {
    STYLE_LOOKUPS.with(|lookups| lookups.set(lookups.get() + 1));
}

#[cfg(test)]
thread_local! {
    /// Cascade rule-entry list builds on this thread (the test-only `__noteEntryBuild` hook).
    static ENTRY_BUILDS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// The cascade rule-entry list builds counted so far (see `ENTRY_BUILDS`).
#[cfg(test)]
fn entry_builds() -> u64 {
    ENTRY_BUILDS.with(std::cell::Cell::get)
}

#[cfg(test)]
thread_local! {
    /// Owner stylesheet-list rereads on this thread (the test-only `__noteSheetRead` hook).
    static SHEET_READS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// The owner stylesheet-list rereads counted so far (see `SHEET_READS`).
#[cfg(test)]
pub(super) fn sheet_reads() -> u64 {
    SHEET_READS.with(std::cell::Cell::get)
}

/// Counts one owner stylesheet-list reread (the test-only `__noteSheetRead` hook).
#[cfg(test)]
fn note_sheet_read(
    _scope: &mut v8::PinScope,
    _args: v8::FunctionCallbackArguments,
    _rv: v8::ReturnValue,
) {
    SHEET_READS.with(|reads| reads.set(reads.get() + 1));
}

/// Counts one cascade rule-entry list build (the test-only `__noteEntryBuild` hook).
#[cfg(test)]
fn note_entry_build(
    _scope: &mut v8::PinScope,
    _args: v8::FunctionCallbackArguments,
    _rv: v8::ReturnValue,
) {
    ENTRY_BUILDS.with(|builds| builds.set(builds.get() + 1));
}

#[cfg(test)]
thread_local! {
    /// Style rules a cascade tested against an element on this thread (the test-only
    /// `__noteRuleProbe` hook, turbo-dom#307): the rule buckets skip rules whose rightmost
    /// compound names a class or id the element lacks.
    static RULE_PROBES: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// The style rules tested so far (see `RULE_PROBES`).
#[cfg(test)]
fn rule_probes() -> u64 {
    RULE_PROBES.with(std::cell::Cell::get)
}

/// Counts one style rule tested against an element (the test-only `__noteRuleProbe` hook).
#[cfg(test)]
fn note_rule_probe(
    _scope: &mut v8::PinScope,
    _args: v8::FunctionCallbackArguments,
    _rv: v8::ReturnValue,
) {
    RULE_PROBES.with(|probes| probes.set(probes.get() + 1));
}

#[cfg(test)]
thread_local! {
    /// Computed styles a cascade took from a same-signature sibling instead of matching rules
    /// (the test-only `__noteStyleShare` hook, turbo-dom#307), and whether sharing is switched
    /// off (the test-only `__styleShareOff` hook: the differential test's fresh-cascade oracle).
    static STYLE_SHARES: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    static STYLE_SHARE_OFF: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The styles shared so far (see `STYLE_SHARES`).
#[cfg(test)]
fn style_shares() -> u64 {
    STYLE_SHARES.with(std::cell::Cell::get)
}

/// Switches style sharing off (`true`) or on for this thread's cascades.
#[cfg(test)]
fn set_style_share_off(off: bool) {
    STYLE_SHARE_OFF.with(|cell| cell.set(off));
}

/// Counts one shared computed style (the test-only `__noteStyleShare` hook).
#[cfg(test)]
fn note_style_share(
    _scope: &mut v8::PinScope,
    _args: v8::FunctionCallbackArguments,
    _rv: v8::ReturnValue,
) {
    STYLE_SHARES.with(|shares| shares.set(shares.get() + 1));
}

/// Whether sharing is switched off (the test-only `__styleShareOff` hook).
#[cfg(test)]
fn style_share_off(
    scope: &mut v8::PinScope,
    _args: v8::FunctionCallbackArguments,
    mut rv: v8::ReturnValue,
) {
    rv.set(v8::Boolean::new(scope, STYLE_SHARE_OFF.with(std::cell::Cell::get)).into());
}

/// The current CSSOM epoch (see `CSSOM_EPOCH`).
fn cssom_epoch(
    scope: &mut v8::PinScope,
    _args: v8::FunctionCallbackArguments,
    mut result: v8::ReturnValue,
) {
    let epoch = CSSOM_EPOCH.with(std::cell::Cell::get);
    result.set(v8::Number::new(scope, epoch as f64).into());
}

/// Advance the CSSOM epoch: every stylesheet, rule, declaration and adoption change in any realm
/// drops every realm's reused computed styles.
fn bump_cssom_epoch(
    _scope: &mut v8::PinScope,
    _args: v8::FunctionCallbackArguments,
    _result: v8::ReturnValue,
) {
    CSSOM_EPOCH.with(|epoch| epoch.set(epoch.get() + 1));
}

/// The current CSSOM structure epoch (see `CSSOM_STRUCTURE_EPOCH`).
fn cssom_structure_epoch(
    scope: &mut v8::PinScope,
    _args: v8::FunctionCallbackArguments,
    mut result: v8::ReturnValue,
) {
    let epoch = CSSOM_STRUCTURE_EPOCH.with(std::cell::Cell::get);
    result.set(v8::Number::new(scope, epoch as f64).into());
}

/// Advance both the CSSOM epoch and the structure epoch: a stylesheet, rule or adoption change
/// (anything but a rule declaration write).
fn bump_cssom_structure(
    _scope: &mut v8::PinScope,
    _args: v8::FunctionCallbackArguments,
    _result: v8::ReturnValue,
) {
    CSSOM_STRUCTURE_EPOCH.with(|epoch| epoch.set(epoch.get() + 1));
    CSSOM_EPOCH.with(|epoch| epoch.set(epoch.get() + 1));
}

/// The mutation version of the tree that owns `node` (turbo-test#125): getComputedStyle keys a
/// reused computed style on it, so any DOM change (structure, attributes, text, form and custom
/// element state the selector engine reads) drops it. `undefined` for anything but a node.
fn computed_style_version(
    scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    mut result: v8::ReturnValue,
) {
    let Ok(node) = v8::Local::<v8::Object>::try_from(args.get(0)) else {
        return;
    };
    let _owner = DomScope::for_object(scope, node);
    if handle_of(scope, node).is_none() {
        return;
    }
    if let Some(version) = with_tree(|tree| tree.version) {
        result.set(v8::Number::new(scope, version as f64).into());
    }
}

/// The selector version of the tree that owns `node` (`Tree::selector_version`: inline style
/// writes do not move it), or its plain version when the tree has a shadow root (a shadow
/// tree's own sheets can select by `style`, and the computed-style key does not scan them).
/// `undefined` for anything but a node.
fn computed_style_selector_version(
    scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    mut result: v8::ReturnValue,
) {
    let Ok(node) = v8::Local::<v8::Object>::try_from(args.get(0)) else {
        return;
    };
    let _owner = DomScope::for_object(scope, node);
    if handle_of(scope, node).is_none() {
        return;
    }
    if let Some(version) = with_tree(|tree| {
        if tree.has_shadow_roots() {
            tree.version
        } else {
            tree.selector_version
        }
    }) {
        result.set(v8::Number::new(scope, version as f64).into());
    }
}

/// `__computedStyleGeneration(node, scope)`: the style generation of `node`
/// (`Tree::style_generation`, turbo-dom#279) — what moves when a mutation reaches `node` or an
/// ancestor, plus by `scope`'s bits the child lists along that chain (1 forward, 2 both ways)
/// and form validity (4). `undefined` for anything but a node, and when the tree has a shadow
/// root (its scoped sheets are not analysed: the caller keys on the tree-wide version).
#[cfg(test)]
thread_local! {
    /// `__computedStyleGeneration` calls on this thread: one per full computed-style cache key
    /// (the perf gate in `perf_gates_tests`).
    static STYLE_GENERATION_READS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}
/// The `__computedStyleGeneration` calls counted so far (see `STYLE_GENERATION_READS`).
#[cfg(test)]
pub(super) fn style_generation_reads() -> usize {
    STYLE_GENERATION_READS.with(std::cell::Cell::get)
}
fn computed_style_generation(
    scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    mut result: v8::ReturnValue,
) {
    #[cfg(test)]
    STYLE_GENERATION_READS.with(|reads| reads.set(reads.get() + 1));
    let Ok(node) = v8::Local::<v8::Object>::try_from(args.get(0)) else {
        return;
    };
    let bits = args.get(1).uint32_value(scope).unwrap_or(0);
    let style_scope = turbo_dom_parser::rtdom::StyleScope {
        siblings: if bits & 2 != 0 {
            turbo_dom_parser::rtdom::Siblings::Both
        } else if bits & 1 != 0 {
            turbo_dom_parser::rtdom::Siblings::Forward
        } else {
            turbo_dom_parser::rtdom::Siblings::None
        },
        forms: bits & 4 != 0,
    };
    let _owner = DomScope::for_object(scope, node);
    let Some(handle) = handle_of(scope, node) else {
        return;
    };
    let generation = with_tree(|tree| {
        (!tree.has_shadow_roots()).then(|| tree.style_generation(handle, style_scope))
    });
    if let Some(Some(generation)) = generation {
        result.set(v8::Number::new(scope, generation as f64).into());
    }
}

/// `__computedStyleFilter(owner, features)`: report the class names, ids and attribute names
/// (`{classes, ids, attributes}` arrays of strings) the owner's selectors name to its tree
/// (`Tree::set_style_filter`, turbo-dom#279), or `null` to follow every attribute write.
fn computed_style_filter(
    scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    _result: v8::ReturnValue,
) {
    let Ok(node) = v8::Local::<v8::Object>::try_from(args.get(0)) else {
        return;
    };
    let filter = v8::Local::<v8::Object>::try_from(args.get(1))
        .ok()
        .map(|features| {
            let mut read = |name: &str| {
                let mut set = Vec::<Box<str>>::new();
                let key = v8::String::new(scope, name).unwrap();
                if let Some(list) = features
                    .get(scope, key.into())
                    .and_then(|list| v8::Local::<v8::Array>::try_from(list).ok())
                {
                    for index in 0..list.length() {
                        if let Some(value) = list.get_index(scope, index) {
                            set.push(value.to_rust_string_lossy(scope).into_boxed_str());
                        }
                    }
                }
                set
            };
            turbo_dom_parser::rtdom::StyleFilter {
                classes: read("classes").into_iter().collect(),
                ids: read("ids").into_iter().collect(),
                attributes: read("attributes").into_iter().collect(),
            }
        });
    let _owner = DomScope::for_object(scope, node);
    if handle_of(scope, node).is_some() {
        with_tree_mut(|tree| tree.set_style_filter(filter));
    }
}

/// `__computedStyleTouch(elements, quiet)`: move the style generation of each node of the
/// array (`Tree::invalidate_style`): the elements a sheet added to the document can select,
/// or (`quiet`: the tree version stays) the targets an animation joined or left.
fn computed_style_touch(
    scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    _result: v8::ReturnValue,
) {
    let Ok(list) = v8::Local::<v8::Array>::try_from(args.get(0)) else {
        return;
    };
    let quiet = args.get(1).is_true();
    for index in 0..list.length() {
        let Some(node) = list
            .get_index(scope, index)
            .and_then(|node| v8::Local::<v8::Object>::try_from(node).ok())
        else {
            continue;
        };
        let _owner = DomScope::for_object(scope, node);
        if let Some(handle) = handle_of(scope, node) {
            with_tree_mut(|tree| tree.invalidate_style(handle, quiet));
        }
    }
}

/// Policy for documented DOM/Chrome divergences, shared with the native Tree.
pub use turbo_dom_parser::rtdom::{
    ChromeProfile, ChromeProfileError, DomConformance, DomDecision,
    LATEST_SUPPORTED_CHROME_VERSION, SUPPORTED_CHROME_VERSIONS,
};

/// Set this context's policy before guest code runs. It survives document resets.
/// Works with prebootstrapped snapshot contexts. Other contexts keep their own policy.
/// This is a trusted host setting; changing it also affects this context's existing DOM.
pub fn set_dom_conformance(scope: &mut v8::PinScope, mode: DomConformance) {
    let mode = mode.canonical();
    dom_isolation::install(scope);
    let context = scope.get_current_context();
    context.set_slot(std::rc::Rc::new(mode));
    let ids = DOM_CONTEXTS.with(|contexts| {
        contexts
            .borrow()
            .iter()
            .filter_map(|(id, owner)| (owner.to_local(scope) == Some(context)).then_some(*id))
            .collect::<Vec<_>>()
    });
    for id in ids {
        let _dom = DomScope::enter(id);
        with_tree_mut(|tree| tree.set_dom_conformance(mode));
    }
    sync_dom_conformance_globals(scope);
}

/// The resolved policy of this context, including its recorded Chrome version.
pub fn dom_conformance(scope: &mut v8::PinScope) -> DomConformance {
    scope
        .get_current_context()
        .get_slot::<DomConformance>()
        .map_or(DomConformance::default(), |mode| *mode)
}

/// Copy a creator policy only when the host has not configured the target.
/// New contexts consume it during bootstrap; staged admission applies it to its Tree.
pub(super) fn inherit_dom_conformance(
    source: v8::Local<v8::Context>,
    target: v8::Local<v8::Context>,
) {
    if target.get_slot::<DomConformance>().is_none() {
        let mode = source
            .get_slot::<DomConformance>()
            .map_or(DomConformance::default(), |mode| *mode);
        target.set_slot(std::rc::Rc::new(mode));
    }
}

fn dom_error_constructor_key<'s>(scope: &mut v8::PinScope<'s, '_>) -> v8::Local<'s, v8::Private> {
    let name = v8::String::new(scope, "turbo-dom.conformance.DOMError").unwrap();
    v8::Private::for_api(scope, Some(name))
}
fn capture_dom_error_constructor(scope: &mut v8::PinScope) {
    if setup_result(scope).is_err() {
        return;
    }
    let global = scope.get_current_context().global(scope);
    let name = v8::String::new(scope, "DOMError").unwrap();
    if let Some(constructor) = global.get(scope, name.into()) {
        let key = dom_error_constructor_key(scope);
        global.set_private(scope, key, constructor);
    }
}
fn sync_dom_conformance_globals(scope: &mut v8::PinScope) {
    if setup_result(scope).is_err() {
        return;
    }
    let context = scope.get_current_context();
    let global = context.global(scope);
    if let Some(namespace) = crate_surface::engine_namespace_of(scope, global) {
        let key = v8::String::new(scope, "syncLegacyDocumentXmlProperties").unwrap();
        if let Some(descriptor) = namespace.get_own_property_descriptor(scope, key.into()) {
            if let Ok(descriptor) = v8::Local::<v8::Object>::try_from(descriptor) {
                let value = v8::String::new(scope, "value").unwrap();
                if let Some(callback) = descriptor.get(scope, value.into()) {
                    if let Ok(callback) = v8::Local::<v8::Function>::try_from(callback) {
                        let selected = dom_conformance(scope)
                            .uses_standard(DomDecision::LegacyDocumentXmlProperties);
                        let selected = v8::Boolean::new(scope, selected);
                        let undefined = v8::undefined(scope);
                        let _ = callback.call(scope, undefined.into(), &[selected.into()]);
                    }
                }
            }
        }
    }
    let key = dom_error_constructor_key(scope);
    let Some(constructor) = global
        .get_private(scope, key)
        .filter(|value| value.is_function())
    else {
        return;
    };
    let name = v8::String::new(scope, "DOMError").unwrap();
    if context
        .get_slot::<DomConformance>()
        .map_or(DomConformance::default(), |mode| *mode)
        .uses_standard(DomDecision::LegacyDomError)
    {
        global.delete(scope, name.into());
    } else {
        global.define_own_property(
            scope,
            name.into(),
            constructor,
            v8::PropertyAttribute::DONT_ENUM,
        );
    }
}

fn dom_spec_mode(
    scope: &mut v8::PinScope,
    args: v8::FunctionCallbackArguments,
    mut rv: v8::ReturnValue,
) {
    dom_isolation::install(scope);
    let decision = if args.get(1).is_undefined() {
        None
    } else {
        let key = args.get(1);
        let decision = key
            .is_string()
            .then(|| key.to_rust_string_lossy(scope))
            .and_then(|key| DomDecision::from_key(&key));
        let Some(decision) = decision else {
            let message = v8::String::new(scope, "Unknown DOM profile decision").unwrap();
            let error = v8::Exception::type_error(scope, message);
            scope.throw_exception(error);
            return;
        };
        Some(decision)
    };
    let result = |mode: DomConformance| {
        decision.map_or(mode == DomConformance::Spec, |decision| {
            mode.uses_standard(decision)
        })
    };
    let object = v8::Local::<v8::Object>::try_from(args.get(0)).ok();
    if let Some(object) = object {
        let _owner = DomScope::for_object(scope, object);
        if handle_of(scope, object).is_some() {
            rv.set_bool(result(with_tree(Tree::dom_conformance).unwrap_or_default()));
            return;
        }
    }
    let context = object
        .and_then(|object| object.get_creation_context(scope))
        .unwrap_or_else(|| scope.get_current_context());
    rv.set_bool(result(
        context
            .get_slot::<DomConformance>()
            .map_or(DomConformance::default(), |mode| *mode),
    ));
}

/// Install `window`/`document` + the DOM onto `globalThis` for the current context.
pub fn install(scope: &mut v8::PinScope) {
    install_with_html(
        scope,
        "<!DOCTYPE html><html><head></head><body></body></html>",
    );
}

/// Marker set by [`mark_worker_context`]: install* calls into this context skip installing
/// the DOM template (`window`, `document`, `Element`, …) onto `globalThis` and return early.
struct WorkerContextMarker;

/// Mark `context` as a worker context so later install* calls into it skip installing the
/// window/document DOM template onto its `globalThis`. For embedders (turbo-surf #203) that
/// run the binding in a Worker-shaped global scope that owns its own globals.
///
/// Mark the context before anything installs into it. A context that already holds a
/// window is refused with [`WindowAlreadyInstalled`] and left unmarked: one an install
/// already ran in, and every context `v8::Context::new` makes on a [`snapshot_blob`]
/// isolate (the blob's default context IS the bootstrapped window). Make worker contexts on
/// a non-snapshot isolate, or on a [`snapshot_blob_with`] isolate, whose default context ran
/// only the embedder's prelude (the window is [`SNAPSHOT_WINDOW_CONTEXT`]).
///
/// Minimum opt-out hook for miaskiewicz/turbo-dom#385 landed in 0.8.0; the full
/// [`install_worker_global_scope`] (DedicatedWorkerGlobalScope `self`, `importScripts`,
/// structured-clone helpers) lands in 0.8.1.
pub fn mark_worker_context(
    scope: &mut v8::PinScope<'_, '_, ()>,
    context: v8::Local<v8::Context>,
) -> Result<(), WindowAlreadyInstalled> {
    let scope = &mut v8::ContextScope::new(scope, context);
    // invariant: a short string always allocates
    let name = v8::String::new(scope, "turbo-dom.ownership.window-document").unwrap();
    let key = v8::Private::for_api(scope, Some(name));
    let window = context.global(scope).get_private(scope, key);
    if window.is_some_and(|document| document.is_object()) {
        return Err(WindowAlreadyInstalled);
    }
    context.set_slot(std::rc::Rc::new(WorkerContextMarker));
    Ok(())
}

/// [`mark_worker_context`] refused a context that already holds a window (an installed
/// document, or a [`snapshot_blob`] context's bootstrapped one).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowAlreadyInstalled;

impl std::fmt::Display for WindowAlreadyInstalled {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(
            "the context already holds a window: mark a worker context before any install, on a \
             non-snapshot isolate or a snapshot_blob_with isolate's default context",
        )
    }
}

impl std::error::Error for WindowAlreadyInstalled {}

/// True if `context` was tagged with [`mark_worker_context`].
fn is_worker_context(context: v8::Local<v8::Context>) -> bool {
    context.get_slot::<WorkerContextMarker>().is_some()
}

/// Install the DedicatedWorkerGlobalScope surface onto `context`'s `globalThis`:
/// `self` as an accessor to `globalThis`, `importScripts(...urls)` (invokes the
/// embedder's hook, or throws a `TypeError` by default), `structuredClone(value)`
/// (V8 round-trip), `postMessage(message, transfer?)` / `close()` (invoke
/// embedder hooks), the `EventTarget` triplet (`addEventListener` /
/// `removeEventListener` / `dispatchEvent`), the `onmessage` / `onmessageerror`
/// / `onerror` event-handler slots, and the DedicatedWorkerGlobalScope ->
/// WorkerGlobalScope -> EventTarget interface brands with their member names,
/// plus canonical URL/query and text encoding globals from [`install_platform_globals`].
///
/// The context is marked as a worker via [`mark_worker_context`] on the way in,
/// so a later `install*` into the same context will not stamp the DOM template
/// over this scope. A context that already holds a window is refused with
/// [`WorkerGlobalScopeInstallError::WindowAlreadyInstalled`] (see [`mark_worker_context`]'s gate).
/// Platform conflicts and bootstrap failures are returned as
/// [`WorkerGlobalScopeInstallError::PlatformGlobals`] before the worker bootstrap runs.
///
/// For embedders (turbo-surf #203) that run the binding in a Worker-shaped
/// global scope. The hook *surface* installed here is wired by the embedder
/// via [`set_worker_post_message_hook`], [`set_worker_close_hook`] and
/// [`set_worker_import_scripts_hook`]; this crate owns the ECMAScript surface,
/// never the fetch/scheduler side.
///
/// turbo-dom#385.
pub fn install_worker_global_scope(
    scope: &mut v8::PinScope<'_, '_, ()>,
    context: v8::Local<v8::Context>,
) -> Result<(), WorkerGlobalScopeInstallError> {
    let already_worker = is_worker_context(context);
    mark_worker_context(scope, context)?;
    let scope = &mut v8::ContextScope::new(scope, context);
    if let Err(error) = install_platform_globals(scope) {
        if !already_worker {
            context.remove_slot::<WorkerContextMarker>();
        }
        return Err(WorkerGlobalScopeInstallError::PlatformGlobals(error));
    }
    if let Err(error) = worker_scope::install(scope) {
        if !already_worker {
            context.remove_slot::<WorkerContextMarker>();
        }
        return Err(error);
    }
    Ok(())
}

/// Worker installation failed or its context was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkerGlobalScopeInstallError {
    WindowAlreadyInstalled,
    PlatformGlobals(PlatformGlobalsInstallError),
    BootstrapFailed,
    ExecutionTerminated,
}
impl From<WindowAlreadyInstalled> for WorkerGlobalScopeInstallError {
    fn from(_: WindowAlreadyInstalled) -> Self {
        Self::WindowAlreadyInstalled
    }
}
impl std::fmt::Display for WorkerGlobalScopeInstallError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::WindowAlreadyInstalled => WindowAlreadyInstalled.fmt(f),
            Self::PlatformGlobals(error) => error.fmt(f),
            Self::BootstrapFailed => f.write_str("dedicated worker bootstrap failed"),
            Self::ExecutionTerminated => f.write_str("dedicated worker bootstrap was terminated"),
        }
    }
}
impl std::error::Error for WorkerGlobalScopeInstallError {}

/// Failure to install the bare realm's canonical platform globals.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlatformGlobalsInstallError {
    ConflictingGlobal(&'static str),
    BootstrapFailed,
    ExecutionTerminated,
}
impl std::fmt::Display for PlatformGlobalsInstallError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ConflictingGlobal(name) => write!(
                f,
                "non-configurable host global {name} prevents canonical platform installation"
            ),
            Self::BootstrapFailed => f.write_str(
                "canonical platform global installation failed; no success marker was set",
            ),
            Self::ExecutionTerminated => {
                f.write_str("canonical platform global installation was terminated")
            }
        }
    }
}
impl std::error::Error for PlatformGlobalsInstallError {}

/// Install canonical `URL`, `URLSearchParams`, `TextEncoder` and `TextDecoder`
/// in the current realm without installing Window, Document or other DOM interfaces.
///
/// Call before guest code, on a bare context. Configurable URL/query/encoder globals
/// are replaced; non-configurable host globals are refused without changing them.
/// Existing host TextDecoder providers are preserved without invoking their accessors.
/// Installation stages new constructors before committing the public globals, and a
/// caught JavaScript failure remains retryable. Discard a realm terminated during setup;
/// V8 termination cannot guarantee JavaScript rollback. Successful repeats keep identities.
/// [`install_worker_global_scope`] calls this automatically for dedicated workers.
pub fn install_platform_globals(
    scope: &mut v8::PinScope,
) -> Result<(), PlatformGlobalsInstallError> {
    use PlatformGlobalsInstallError::{BootstrapFailed, ConflictingGlobal, ExecutionTerminated};
    if scope.is_execution_terminating() {
        return Err(ExecutionTerminated);
    }
    let namespace = crate_surface::engine_namespace(scope).ok_or(BootstrapFailed)?;
    let installed = v8::String::new(scope, "standalonePlatformGlobalsInstalled").unwrap();
    if namespace
        .get(scope, installed.into())
        .is_some_and(|value| value.is_true())
    {
        return Ok(());
    }
    let global = scope.get_current_context().global(scope);
    for name in ["URL", "URLSearchParams", "TextEncoder"] {
        let key = v8::String::new(scope, name).unwrap();
        if let Some(descriptor) = global
            .get_own_property_descriptor(scope, key.into())
            .and_then(|value| v8::Local::<v8::Object>::try_from(value).ok())
        {
            let configurable = v8::String::new(scope, "configurable").unwrap();
            if !descriptor
                .get(scope, configurable.into())
                .is_some_and(|value| value.is_true())
            {
                return Err(ConflictingGlobal(name));
            }
        }
    }
    let factory = native_function_factory(scope);
    let name = v8::String::new(scope, "makeNativeFunction").unwrap();
    namespace.set(scope, name.into(), factory.into());
    collection_records::register_platform(scope, namespace);
    bind_method(scope, namespace, "urlNative", native_url_dispatch);
    bind_method(scope, namespace, "textCodecNative", text_codecs::native);
    let mode = v8::String::new(scope, "platformGlobalsWindow").unwrap();
    let no = v8::Boolean::new(scope, false);
    namespace.set(scope, mode.into(), no.into());
    let outcome = {
        v8::tc_scope!(let scope, scope);
        let result =
            crate_surface::run_engine_script_cached(scope, include_str!("platform_globals.js"));
        if scope.has_terminated() {
            Err(ExecutionTerminated)
        } else if result.is_none() || scope.has_caught() {
            Err(BootstrapFailed)
        } else {
            Ok(())
        }
    };
    namespace.delete(scope, mode.into());
    outcome?;
    if namespace
        .get(scope, installed.into())
        .is_some_and(|value| value.is_true())
    {
        Ok(())
    } else {
        Err(BootstrapFailed)
    }
}

/// Embedder hook invoked when worker-side JS calls `postMessage(message, transfer?)`.
/// turbo-surf replaces it with the real message-port plumbing; the default is a no-op.
///
/// Set per context. Multiple hook registrations overwrite; `None` clears.
pub fn set_worker_post_message_hook(
    scope: &mut v8::PinScope,
    context: v8::Local<v8::Context>,
    hook: Option<v8::Local<v8::Function>>,
) {
    worker_scope::set_post_message_hook(scope, context, hook);
}

/// Embedder hook invoked when worker-side JS calls `close()`. turbo-surf uses it
/// to terminate the worker's event loop. The default is a no-op.
pub fn set_worker_close_hook(
    scope: &mut v8::PinScope,
    context: v8::Local<v8::Context>,
    hook: Option<v8::Local<v8::Function>>,
) {
    worker_scope::set_close_hook(scope, context, hook);
}

/// Embedder hook invoked when worker-side JS calls `importScripts(...urls)`.
/// turbo-surf wires in the real sync script loader (spec: fetch, parse, execute
/// in globalThis). The default throws a `TypeError`, matching the behaviour of
/// an uninitialised Worker Fetch realm.
pub fn set_worker_import_scripts_hook(
    scope: &mut v8::PinScope,
    context: v8::Local<v8::Context>,
    hook: Option<v8::Local<v8::Function>>,
) {
    worker_scope::set_import_scripts_hook(scope, context, hook);
}

/// Dispatch `message` to this worker-scope context as a `MessageEvent`: the
/// embedder (turbo-surf) calls this when the outside world posts a message to
/// the worker. Delivers to `self.onmessage` and `self.addEventListener('message', ...)`
/// listeners in the registration order. Returns `true` if any listener was
/// attached (not whether they threw).
pub fn dispatch_worker_message<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    data: v8::Local<'s, v8::Value>,
) -> bool {
    worker_scope::dispatch_message(scope, data)
}

#[path = "worker_scope.rs"]
mod worker_scope;

pub fn install_with_html(scope: &mut v8::PinScope, html: &str) {
    // A loaded page parses `<?target data?>` like Chrome (turbo-dom#135).
    install_with_tree(scope, live_html_tree(html));
}

thread_local! {
    /// turbo-dom#394: embedder-supplied init scripts (CDP's
    /// `Page.addScriptToEvaluateOnNewDocument` / Playwright `addInitScript`).
    /// Each [`install_with_html`] runs them, in registration order, AFTER the
    /// engine bootstrap but BEFORE the embedder executes the parser's inline
    /// `<script>` elements.
    static INIT_SCRIPTS: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Register an embedder init script: the next (and every later) install into a
/// freshly-opened document runs it before the parser's inline `<script>`
/// elements. Equivalent to CDP's `Page.addScriptToEvaluateOnNewDocument`.
/// Surfaced by turbo-surf#240 (page.route fetch-monkey-patch missing
/// parse-time inline-script fetches).
pub fn add_init_script(source: impl Into<String>) {
    INIT_SCRIPTS.with(|s| s.borrow_mut().push(source.into()));
}

/// Drop every registered init script. Call between isolated test setups or when
/// the embedder tears down a routing policy.
pub fn clear_init_scripts() {
    let _ = INIT_SCRIPTS.try_with(|s| s.borrow_mut().clear());
}

/// Compile and run each registered init script in the current context. Called
/// at the end of [`install_with_tree`] so the next parser-driven inline script
/// already sees the patched globals (turbo-dom#394).
///
/// Each script is isolated in its own [`v8::TryCatch`] so a throwing init script
/// does not leave a pending V8 exception that would leak into the next init
/// script or into the embedder's inline parser scripts (R1 expert H4). A caught
/// exception is reported through the window's error channel, matching the way a
/// compile error in an `on*` handler is surfaced.
fn run_init_scripts(scope: &mut v8::PinScope) {
    // Skip a worker context: it has no window, and the embedder's page-oriented
    // init script would be meaningless there.
    if is_worker_context(scope.get_current_context()) {
        return;
    }
    let sources = INIT_SCRIPTS.with(|s| s.borrow().clone());
    for source in sources {
        // Review R2 V8 M2: once the isolate is terminating, every v8::String /
        // Script::compile below returns None and the loop would churn the
        // remaining scripts to no effect (and potentially hand a terminating
        // scope to a future hook). Break out at the top so setup reports the
        // termination through SETUP_TERMINATED without iterating further.
        // An install script's inner TryCatch may already have cleared V8's
        // flag; that recorded interruption still forbids guest initialization.
        if SETUP_TERMINATED.with(std::cell::Cell::get) || scope.is_execution_terminating() {
            break;
        }
        let Some(code) = v8::String::new(scope, &source) else {
            continue;
        };
        let catch = std::pin::pin!(v8::TryCatch::new(scope));
        let scope = &mut catch.init();
        let ran = v8::Script::compile(scope, code, None).and_then(|script| script.run(scope));
        if ran.is_none() && !scope.has_terminated() {
            if let Some(error) = scope.exception() {
                custom_elements::report_value(scope, error);
            }
            scope.reset();
        }
    }
}

/// Setup was cut short because V8 execution was terminated while the document was being
/// installed (e.g. an embedder's watchdog `TerminateExecution` landed during setup). The
/// document is incomplete; the embedder should discard the context (turbo-dom#184).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SetupTerminated;

impl std::fmt::Display for SetupTerminated {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("V8 execution was terminated while installing the document")
    }
}

impl std::error::Error for SetupTerminated {}

/// [`install_with_html`] that reports a termination during setup instead of leaving a
/// half-installed document unnoticed.
pub fn try_install_with_html(scope: &mut v8::PinScope, html: &str) -> Result<(), SetupTerminated> {
    install_with_html(scope, html);
    setup_result(scope)
}

fn setup_result(scope: &mut v8::PinScope) -> Result<(), SetupTerminated> {
    match SETUP_TERMINATED.with(|t| t.get()) || scope.is_execution_terminating() {
        true => Err(SetupTerminated),
        false => Ok(()),
    }
}
/// Opt-in parser positions for embedders that report authentic source locations.
pub fn install_with_html_source_positions(scope: &mut v8::PinScope, html: &str) {
    let units = html.encode_utf16().collect::<Vec<_>>();
    install_with_utf16_source_positions(scope, &units);
}
pub fn install_with_utf16_source_positions(scope: &mut v8::PinScope, units: &[u16]) {
    install_with_tree(scope, live_positioned_html_tree(units));
}
fn install_with_tree(scope: &mut v8::PinScope, tree: Tree) {
    // turbo-dom#385: a context the embedder tagged with `mark_worker_context` skips the
    // DOM install — no window/document template is written onto its globalThis.
    if is_worker_context(scope.get_current_context()) {
        return;
    }
    // turbo-dom#436: one dispatcher at the tail — every install path (snapshot
    // fast path, snapshot miss -> split/full, non-snapshot -> split/full) ends
    // by running the registered init scripts. Previously each path reached for
    // `run_init_scripts` on its own, which made it easy to forget on a new
    // path.
    install_document_body(scope, tree);
    sync_dom_conformance_globals(scope);
    // turbo-dom#394: embedder init scripts run after the engine is in place
    // but before the embedder executes the parser's inline `<script>`s.
    run_init_scripts(scope);
}

/// The install work proper: snapshot fast path when enabled, otherwise the
/// split/full path. Kept separate from [`run_init_scripts`] so every caller
/// of [`install_with_tree`] runs init scripts in exactly one place.
fn install_document_body(scope: &mut v8::PinScope, mut tree: Tree) {
    let mode = scope
        .get_current_context()
        .get_slot::<DomConformance>()
        .map_or(DomConformance::default(), |mode| *mode);
    tree.set_dom_conformance(mode);
    if snapshot_path() {
        #[cfg(test)]
        let before = ENGINE_SCRIPTS_RUN.with(std::cell::Cell::get);
        match install_snapshot_context(scope, tree) {
            Ok(()) => {
                // The gate of the snapshot path (turbo-dom#249): no install runs an engine script.
                #[cfg(test)]
                assert_eq!(
                    ENGINE_SCRIPTS_RUN.with(std::cell::Cell::get),
                    before,
                    "a snapshot install ran an engine script"
                );
            }
            Err(tree) => install_split_or_full(scope, tree),
        }
        return;
    }
    install_split_or_full(scope, tree);
}

fn install_split_or_full(scope: &mut v8::PinScope, tree: Tree) {
    if attach_path() {
        bootstrap_engine(scope);
        // A caught bootstrap termination may already have cleared V8's flag.
        // Never attach a caller's document to that partial shell.
        if setup_result(scope).is_err() {
            return;
        }
        attach_document(scope, tree);
        return;
    }
    install_engine_with_tree(scope, tree);
}

/// Whether installs take the split path (turbo-dom#249): [`bootstrap_engine`] over the
/// empty shell, then [`attach_document`]. Off by default; `TURBO_DOM_ATTACH_PATH` turns it
/// on so CI runs the whole suite on this path too. [`snapshot_path`] goes one step further:
/// a startup snapshot of the bootstrapped shell leaves the attach as the only per-install work.
fn attach_path() -> bool {
    #[cfg(test)]
    if ATTACH_PATH_FOR_TEST.with(std::cell::Cell::get) {
        return true;
    }
    std::env::var_os("TURBO_DOM_ATTACH_PATH").is_some()
}

/// Whether installs into a context made from the startup snapshot take the snapshot path
/// (turbo-dom#249): rehydrate the snapshotted window, then [`attach_document`]. Off by
/// default; `TURBO_DOM_SNAPSHOT_PATH` turns it on, and the test isolates then come from
/// [`snapshot_blob`], so CI runs the whole suite on this path too. An install into any
/// other context takes the usual path.
fn snapshot_path() -> bool {
    SNAPSHOT_INSTALL.load(std::sync::atomic::Ordering::Relaxed) || snapshot_path_configured()
}

/// [`snapshot_path`] without the process-wide [`set_snapshot_install`] switch: the
/// environment variable (and the test hook). The test isolates follow this one, so a test
/// that switches snapshot installs on does not move the tests running beside it onto blob
/// isolates.
fn snapshot_path_configured() -> bool {
    #[cfg(test)]
    if SNAPSHOT_PATH_FOR_TEST.with(std::cell::Cell::get) {
        return true;
    }
    std::env::var_os("TURBO_DOM_SNAPSHOT_PATH").is_some()
}

/// Set by [`set_snapshot_install`].
static SNAPSHOT_INSTALL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Turn snapshot installs on or off for the process (what `TURBO_DOM_SNAPSHOT_PATH` turns on):
/// an install into a context made from a startup blob ([`snapshot_blob`],
/// [`snapshot_blob_with`]) rehydrates the snapshotted window instead of running the engine
/// scripts. Installs into any other context are unaffected.
pub fn set_snapshot_install(on: bool) {
    SNAPSHOT_INSTALL.store(on, std::sync::atomic::Ordering::Relaxed);
}

#[cfg(test)]
thread_local! {
    /// Test hook: take the snapshot install path on this thread.
    pub(crate) static SNAPSHOT_PATH_FOR_TEST: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Rehydrate the current context, made from the startup snapshot, and attach `tree` as its
/// document. Runs no engine script. `Err(tree)` when the context was not made from the
/// snapshot (or already holds a document).
fn install_snapshot_context(scope: &mut v8::PinScope, tree: Tree) -> Result<(), Tree> {
    let context = scope.get_current_context();
    if context.get_slot::<NativeWindowInstallation>().is_some() {
        return Err(tree);
    }
    SETUP_TERMINATED.with(|t| t.set(false));
    if !crate_surface::startup_snapshot::rehydrate(scope) {
        return Err(tree);
    }
    context.set_slot(std::rc::Rc::new(NativeWindowInstallation));
    attach_document(scope, tree);
    Ok(())
}

/// The process's V8 startup snapshot of a bootstrapped window (turbo-dom#249): the blob
/// and the external reference table every isolate made from it must be given. Built once
/// per process on first use, from this process's own V8 (a blob is tied to the V8 build
/// and flags), on a thread of its own so no caller's DOM is touched. `None` when V8 could
/// not snapshot the bootstrap (never expected; installs then keep the usual path).
/// Initialize V8 before the first call.
pub fn snapshot_blob() -> Option<&'static SnapshotBlob> {
    static BLOB: std::sync::OnceLock<Option<SnapshotBlob>> = std::sync::OnceLock::new();
    BLOB.get_or_init(|| {
        std::thread::spawn(|| {
            let blob = crate_surface::startup_snapshot::build()?;
            let data: &'static [u8] = Box::leak(blob.data.to_vec().into_boxed_slice());
            Some(SnapshotBlob {
                data,
                references: blob.references,
            })
        })
        .join()
        .ok()
        .flatten()
    })
    .as_ref()
}

/// The index of the window context in a [`snapshot_blob_with`] blob
/// (`v8::Context::from_snapshot`).
pub const SNAPSHOT_WINDOW_CONTEXT: usize = 0;

/// [`snapshot_blob`] for an embedder that bakes its own startup context (turbo-test's
/// framework layer): a new blob whose default context ran `prelude` alone (the embedder's
/// non-DOM contexts), and whose context [`SNAPSHOT_WINDOW_CONTEXT`] ran `prelude`, then the
/// engine bootstrap (`v8::Context::from_snapshot`): the embedder's context with the window
/// installed. With [`set_snapshot_install`] on, installing into one runs no engine script. Built on a thread
/// of its own (no caller's DOM is touched) every call: the embedder keeps the blob. `prelude`
/// must hand V8 no native callback. `None` when the build failed (installs then keep the
/// usual path).
pub fn snapshot_blob_with(prelude: fn(&mut v8::PinScope)) -> Option<SnapshotBlob> {
    std::thread::spawn(move || {
        let blob = crate_surface::startup_snapshot::build_with(prelude)?;
        let data: &'static [u8] = Box::leak(blob.data.to_vec().into_boxed_slice());
        Some(SnapshotBlob {
            data,
            references: blob.references,
        })
    })
    .join()
    .ok()
    .flatten()
}

/// The external reference table a [`snapshot_blob_with`] blob is built with, and its
/// fingerprint: a hash of each callback's offset from this crate's code, the same in every
/// process of one binary (whatever its load address) as long as the table is. An embedder that
/// keeps a blob across processes keys it on the fingerprint and deserializes it with this table
/// (a rebuilt blob is not byte-identical, and V8 rejects bytecode caches made against another
/// blob). Recorded on a thread of its own (one throwaway bootstrap; no caller's DOM is touched).
/// Call it before any install in the process, as a build would be: installs record callbacks
/// too, which would change the table.
pub fn snapshot_references() -> (&'static [v8::ExternalReference], u64) {
    let (start, len) = std::thread::spawn(|| {
        let references = crate_surface::startup_snapshot::references();
        (references.as_ptr() as usize, references.len())
    })
    .join()
    .expect("the reference recording does not panic");
    // SAFETY: a leaked, never-mutated slice (`startup_snapshot::references`).
    let references: &'static [v8::ExternalReference] =
        unsafe { std::slice::from_raw_parts(start as *const v8::ExternalReference, len) };
    let anchor = snapshot_references as *const () as usize;
    let offsets = references.iter().map(|reference| {
        // SAFETY: every table entry is a function pointer (`external_refs::table`).
        (unsafe { reference.pointer } as usize).wrapping_sub(anchor) as u64
    });
    let hash = fingerprint_of(
        offsets,
        crate_surface::startup_snapshot::engine_sources_hash(),
    );
    (references, hash)
}

/// The blob fingerprint: an FNV-1a hash of the callbacks' offsets, then of the engine scripts'
/// hash (the blob holds both).
pub(crate) fn fingerprint_of(offsets: impl Iterator<Item = u64>, sources: u64) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for offset in offsets {
        for byte in offset.to_le_bytes() {
            hash = (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
        }
    }
    for byte in sources.to_le_bytes() {
        hash = (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

/// A startup blob and its external reference table ([`snapshot_blob`]).
pub struct SnapshotBlob {
    /// The serialized heap.
    pub data: &'static [u8],
    /// The external references the blob was made with, in table order.
    pub references: &'static [v8::ExternalReference],
}

// SAFETY: the references are addresses of `extern "C"` functions, immutable and valid
// process-wide; the data is an immutable leaked byte slice.
unsafe impl Send for SnapshotBlob {}
unsafe impl Sync for SnapshotBlob {}

impl SnapshotBlob {
    /// Isolate parameters that deserialize this blob. A context the isolate makes with
    /// `v8::Context::new` is the snapshotted window; installing into it (any `install*`
    /// with `TURBO_DOM_SNAPSHOT_PATH` set, or [`install_from_snapshot`]) runs no engine
    /// script.
    pub fn create_params(&self) -> v8::CreateParams {
        v8::CreateParams::default()
            .snapshot_blob(v8::StartupData::from(self.data))
            .external_references(std::borrow::Cow::Borrowed(self.references))
    }
}

/// A window installed from the startup snapshot: the isolate [`install_from_snapshot`]
/// created and owns, and the window's context in it. Drops the context before the isolate.
pub struct SnapshotWindow {
    context: v8::Global<v8::Context>,
    isolate: v8::OwnedIsolate,
}

impl SnapshotWindow {
    /// The isolate (enter a `HandleScope` on it to use the context).
    pub fn isolate(&mut self) -> &mut v8::OwnedIsolate {
        &mut self.isolate
    }
    /// The window's context.
    pub fn context(&self) -> &v8::Global<v8::Context> {
        &self.context
    }
    /// Both at once, for `v8::scope!` + `v8::Local::new(scope, context)`.
    pub fn parts(&mut self) -> (&mut v8::OwnedIsolate, &v8::Global<v8::Context>) {
        (&mut self.isolate, &self.context)
    }
}

/// Opt-in fast install (turbo-dom#249): create an isolate from [`snapshot_blob`], take its
/// snapshotted window context, rehydrate the native state the snapshot could not carry and
/// attach `html` as the document. Runs no engine script, so it costs a deserialization and
/// a parse instead of a bootstrap. The window behaves like one [`install_with_html`]
/// installs; embedder capabilities (activation host, timers, fonts, …) are registered on it
/// as after any install. The thread's current DOM becomes this window's, as with any
/// install. `None` when no blob could be built.
pub fn install_from_snapshot(html: &str) -> Option<SnapshotWindow> {
    install_tree_from_snapshot(live_html_tree(html))
}

fn install_tree_from_snapshot(tree: Tree) -> Option<SnapshotWindow> {
    let blob = snapshot_blob()?;
    let mut isolate = v8::Isolate::new(blob.create_params());
    let context = {
        v8::scope!(let scope, &mut isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        // invariant: a context made from the blob holds the snapshotted window
        install_snapshot_context(scope, tree)
            .ok()
            .expect("a blob context rehydrates");
        v8::Global::new(scope, context)
    };
    Some(SnapshotWindow { context, isolate })
}

#[cfg(test)]
thread_local! {
    /// Test hook: take the split install path on this thread.
    pub(crate) static ATTACH_PATH_FOR_TEST: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The canonical empty shell [`bootstrap_engine`] installs over.
const SHELL_HTML: &str = "<!DOCTYPE html><html><head></head><body></body></html>";

/// The tree-independent engine bootstrap: the whole install over the canonical empty shell.
fn bootstrap_engine(scope: &mut v8::PinScope) {
    install_engine_with_tree(scope, Tree::parse_with_processing_instructions(SHELL_HTML));
}

/// Replace the bootstrapped shell's tree with `tree`, redoing only the per-document steps
/// [`install_engine_with_tree`] interleaves with the engine scripts: parser scripts,
/// declarative shadow roots, nonces, checkedness, template contents and inline event
/// handlers. Runs no engine script. The document wrapper is kept (retagged to the new tree
/// generation); every other shell node leaves the identity cache and the ownership graph,
/// so a wrapper the bootstrap made never aliases a node of the attached tree.
fn attach_document(scope: &mut v8::PinScope, mut tree: Tree) {
    tree.set_processing_instructions(true);
    let root = tree.root();
    let parser_scripts = script_state::parse_order(&tree);
    let declared = if XML_WINDOW_INSTALL.with(std::cell::Cell::get) {
        Vec::new()
    } else {
        shadow_html::declarative(&mut tree, root, None)
    };
    STYLE.with(|s| s.borrow_mut().retain(|handle, _| *handle == root));
    LISTENERS.with(|s| s.borrow_mut().retain(|(handle, _), _| *handle == root));
    ACTIVE.with(|s| *s.borrow_mut() = None);
    clear_selector_memo();
    let graph = DOM.with(|d| {
        let mut d = d.borrow_mut();
        // invariant: bootstrap_engine installed a DOM
        let state = d.as_mut().unwrap();
        assert_eq!(
            state.tree.root(),
            root,
            "shell and document share the root handle"
        );
        // invariant: bind_document cached the document wrapper, which the global holds
        let document = state.cache.remove(&root).unwrap();
        state.cache.clear();
        state.cache.insert(root, document);
        state.scripts = script_state::initial(&tree);
        state.parser_scripts = parser_scripts;
        state.nonces = initial_nonces(&tree);
        state.document_base = document_base::State::initial(&tree);
        state.tree = tree;
        mutation_observers::may_queue_events();
        state.frame_identity = Default::default();
        state.window_names = Default::default();
        // A new generation: wrappers the bootstrap made for shell nodes never resolve
        // against this tree's nodes under a reused id.
        state.serial = next_tree_serial();
        state.checked_radios = Default::default();
        state.shadow_modes = HashMap::new();
        state.ownership_dirty = true;
        state.ownership.clone()
    });
    // The shell's node wrappers leave the document's ownership graph with their tree.
    if let Some(graph) = graph {
        graph.borrow_mut().retire_nodes(scope, root.raw());
    }
    form_checked_state::parsed(root);
    let document = wrap(scope, root);
    let owner = owner_tag(scope, DOM_ID.with(std::cell::Cell::get));
    document.set_internal_field(1, owner.into());
    let declared = shadow_html::register(scope, declared);
    template_contents::realize(scope, document);
    for root in declared.iter().rev() {
        template_contents::realize(scope, *root);
    }
    event_handlers::install(scope, None, "about:blank");
    mutation_observers::restore_after_tree_attach(scope, document);
}

/// A window document's fresh native state over `tree`.
fn window_dom_state(
    tree: Tree,
    parser_scripts: Vec<Handle>,
    el_template: v8::Global<v8::ObjectTemplate>,
) -> DomState {
    let document_base = document_base::State::initial(&tree);
    DomState {
        serial: next_tree_serial(),
        window_names: Default::default(),
        scripts: script_state::initial(&tree),
        parser_scripts,
        resource_active: true,
        nonces: initial_nonces(&tree),
        tree,
        cache: rustc_hash::FxHashMap::default(),
        checked_radios: Default::default(),
        dialog: Default::default(),
        top_layer_order: Vec::new(),
        top_layer_order_reliable: true,
        top_layer_work_remaining: 65_536,
        el_template,
        // Declarative roots get their modes once the binding can wrap them.
        shadow_modes: HashMap::new(),
        basics_state: None,
        frame_identity: Default::default(),
        frame_parent: None,
        control_clone: None,
        css_policy: Default::default(),
        event_handlers: Default::default(),
        document_base,
        popover: Default::default(),
        focus_modality: Default::default(),
        pointer: Default::default(),
        activation: Default::default(),
        view_transitions: Default::default(),
        input_members: Default::default(),
        document_stream: Default::default(),
        browsing_context: true,
        ownership: None,
        ownership_dirty: true,
        template_contents: Default::default(),
        custom_elements_active: false,
        form_submission_blocked: false,
        form_submission_handler: None,
    }
}

/// Retain the engine's `cloneControlState` as the document's control-state cloner:
/// `Some(false)` when the engine has none, `None` when it could not be retained.
fn capture_control_clone(scope: &mut v8::PinScope) -> Option<bool> {
    let Some(namespace) = engine_namespace(scope) else {
        return Some(false);
    };
    let key = v8::String::new(scope, "cloneControlState").unwrap();
    let Some(function) = namespace
        .get(scope, key.into())
        .and_then(|value| v8::Local::<v8::Function>::try_from(value).ok())
    else {
        return Some(false);
    };
    let function = dom_ownership::helper_function(scope, function)?;
    // invariant: natives run under the DomScope of an installed DOM
    DOM.with(|dom| dom.borrow_mut().as_mut().unwrap().control_clone = Some(function));
    Some(true)
}

/// Pop `name` off `global`, capture it as slot `S`, delete the property. Silent when the
/// bootstrap did not install it.
fn capture_bootstrap_callback<S: context_rehydrate::FnSlot>(
    scope: &mut v8::PinScope,
    global: v8::Local<v8::Object>,
    name: &str,
) {
    let key = v8::String::new(scope, name).unwrap();
    if let Some(callback) = global
        .get(scope, key.into())
        .and_then(|value| v8::Local::<v8::Function>::try_from(value).ok())
    {
        context_rehydrate::capture::<S>(scope, callback);
    }
    global.delete(scope, key.into());
}

/// Same as `capture_bootstrap_callback`, but reports back whether capture succeeded so the
/// caller can short-circuit on failure.
fn try_capture_bootstrap_callback<S: context_rehydrate::FnSlot>(
    scope: &mut v8::PinScope,
    global: v8::Local<v8::Object>,
    name: &str,
) -> bool {
    let key = v8::String::new(scope, name).unwrap();
    let Some(callback) = global
        .get(scope, key.into())
        .and_then(|value| v8::Local::<v8::Function>::try_from(value).ok())
    else {
        return true;
    };
    if context_rehydrate::capture::<S>(scope, callback).is_none() {
        return false;
    }
    global.delete(scope, key.into());
    true
}

fn recovery_capture_checkpoint(scope: &mut v8::PinScope, name: &'static str) {
    termination_checkpoint(scope, name);
    // The deterministic watchdog can fire between scripts, before run_js has
    // its own TryCatch. Record that real native interrupt before later setup
    // catches consume V8's termination state.
    #[cfg(test)]
    if scope.is_execution_terminating() {
        SETUP_TERMINATED.with(|terminated| terminated.set(true));
    }
}

fn install_engine_with_tree(scope: &mut v8::PinScope, tree: Tree) {
    let context = scope.get_current_context();
    context.set_slot(std::rc::Rc::new(NativeWindowInstallation));
    #[cfg(feature = "host-internals")]
    begin_recovery_install(context);
    install_engine_body(scope, tree);
    #[cfg(feature = "host-internals")]
    finish_recovery_install(scope, context);
}

fn install_engine_body(scope: &mut v8::PinScope, mut tree: Tree) {
    SETUP_TERMINATED.with(|t| t.set(false));
    // Fragment parsing tokenizes `<?target data?>` like Chrome (turbo-dom#135).
    tree.set_processing_instructions(true);
    dom_isolation::install(scope);
    dom_ownership::track_gc(scope);
    // The document parser attaches declarative shadow roots (fragment parsing
    // for innerHTML never does); their scripts are ordinary parser scripts.
    let root = tree.root();
    let parser_scripts = script_state::parse_order(&tree);
    let declared = if XML_WINDOW_INSTALL.with(std::cell::Cell::get) {
        Vec::new()
    } else {
        shadow_html::declarative(&mut tree, root, None)
    };
    // A replacement document is seeded before its new bootstrap probes native
    // methods. Projecting with the previous bootstrap here would delete those
    // raw own methods before their replacement prototypes have been constructed.
    if let Some(namespace) = engine_namespace(scope) {
        let key = v8::String::new(scope, "projectNativeNode").unwrap();
        namespace.delete(scope, key.into());
    }
    STYLE.with(|s| s.borrow_mut().clear());
    LISTENERS.with(|s| s.borrow_mut().clear());
    replace_active(None);
    clear_selector_memo();
    let el_template = {
        let t = build_el_template(scope);
        v8::Global::new(scope, t)
    };
    let state = window_dom_state(tree, parser_scripts, el_template);
    DOM.with(|d| *d.borrow_mut() = Some(Box::new(state)));
    mutation_observers::may_queue_events();

    let context = scope.get_current_context();
    let global = v8::Weak::new(scope, context);
    DOM_CONTEXTS.with(|d| {
        d.borrow_mut().insert(DOM_ID.with(|id| id.get()), global);
    });
    // Parsed declarative roots exist before any binding JS mutates the tree.
    shadow_html::ensure_keys(scope);
    shadow_slots::ensure_keys(scope);
    if let Some(root) = with_tree(|tree| tree.root()) {
        form_checked_state::parsed(root);
    }
    bind_document(scope);

    // Window-level globals that libs read as BARE identifiers (`navigator`, `HTMLElement`, …) — a
    // missing bare global is a ReferenceError the element interceptor can't catch, so they must
    // exist on globalThis. Plain-data / stub surface (refined natively as the logger surfaces hot
    // members); document extras that are pure JS go here too.
    register_css_parser(scope);
    let global = scope.get_current_context().global(scope);
    let microtask = v8::FunctionTemplate::builder(ext!(FunctionCallback, queue_microtask))
        .constructor_behavior(v8::ConstructorBehavior::Throw)
        .length(1)
        .build(scope);
    microtask.remove_prototype();
    if let Some(function) = microtask.get_function(scope) {
        let name = v8::String::new(scope, "queueMicrotask").unwrap();
        function.set_name(name);
        global.set(scope, name.into(), function.into());
    }
    bind_method(scope, global, "__domAccessor", make_dom_accessor);
    bind_method(
        scope,
        global,
        "__nativeNamedObject",
        make_native_named_object,
    );
    let factory = native_function_factory(scope);
    let factory_key = v8::String::new(scope, "__nativeDOMFunction").unwrap();
    global.set(scope, factory_key.into(), factory.into());
    bind_method(scope, global, "__nativeEventRecord", lookup_event_record);
    bind_method(scope, global, "__isWindowNative", is_window_native);
    bind_method(
        scope,
        global,
        "__nativeInputCapabilityBrand",
        native_input_capability_brand,
    );
    bind_method(scope, global, "__nativeRangeRecord", native_range_record);
    bind_method(scope, global, "__nativePathRecord", native_path_record);
    bind_method(
        scope,
        global,
        "__nativeCanvasPatternRecord",
        native_canvas_pattern_record,
    );
    bind_method(
        scope,
        global,
        "__nativeCanvasContextOwner",
        native_canvas_context_owner,
    );
    bind_method(
        scope,
        global,
        "__nativeCanvasImageSourceBrand",
        native_canvas_image_source_brand,
    );
    bind_method(
        scope,
        global,
        "__nativeCanvasImageReadiness",
        native_canvas_image_readiness,
    );
    bind_method(
        scope,
        global,
        "__nativeCanvasHostSetSourceState",
        native_canvas_host_set_source_state,
    );
    bind_method(
        scope,
        global,
        "__nativeCanvasHostPixelRecord",
        native_canvas_host_pixel_record,
    );
    bind_method(
        scope,
        global,
        "__nativeCanvasFrameRecord",
        native_canvas_frame_record,
    );
    bind_method(
        scope,
        global,
        "__nativeCanvasColorRecord",
        native_canvas_color_record,
    );
    bind_method(
        scope,
        global,
        "__nativeCanvasCaptureOrigin",
        native_canvas_capture_document_origin,
    );
    bind_method(
        scope,
        global,
        "__nativeCanvasSameOrigin",
        native_canvas_same_document_origin,
    );
    range_contents::capture(scope);
    collection_records::register(scope);
    css_policy::register(scope);
    event_handlers::register(scope);
    bind_method(scope, global, "__checkedNative", form_checked_native);
    bind_method(
        scope,
        global,
        "__nativeRealmDOMException",
        native_realm_dom_exception,
    );
    bind_method(
        scope,
        global,
        "__nativeResolveDocumentURL",
        native_resolve_document_url,
    );
    // The URL / URLSearchParams WHATWG backend (rust-url) for platform_globals.js. The module
    // captures it off the global and deletes it, so page script never sees `__urlNative`.
    bind_method(scope, global, "__urlNative", native_url_dispatch);
    bind_method(scope, global, "__textCodecNative", text_codecs::native);
    run_js(scope, include_str!("text_decoder_host_capture.js"));
    // run_js records a termination even if its inner TryCatch consumed V8's
    // flag. Do not start bootstrap or capture a recovery callback afterward.
    if setup_result(scope).is_err() {
        return;
    }
    bind_method(
        scope,
        global,
        "__frameGenerationNative",
        frame_identity::generation,
    );
    bind_method(scope, global, "__frameRecordNative", frame_identity::record);
    bind_method(scope, global, "__frameNameNative", frame_identity::set_name);
    bind_method(
        scope,
        global,
        "__frameElementNative",
        frame_identity::frame_element,
    );
    bind_method(
        scope,
        global,
        "__frameExistingNative",
        frame_identity::existing,
    );
    run_js(scope, BOOTSTRAP);
    // Pure policy reads must not flush observers or custom-element reactions.
    let mode_reader = v8::FunctionTemplate::builder(ext!(FunctionCallback, dom_spec_mode))
        .constructor_behavior(v8::ConstructorBehavior::Throw)
        .length(1)
        .build(scope)
        .get_function(scope)
        .unwrap();
    let mode_key = v8::String::new(scope, "__domSpecMode").unwrap();
    global.set(scope, mode_key.into(), mode_reader.into());
    run_js(
        scope,
        "__tsNs.domSpecMode = globalThis.__domSpecMode; delete globalThis.__domSpecMode;",
    );
    trusted_types::install(scope);
    script_state::install_text(scope);
    capture_node_projector(scope);
    let exception_name = v8::String::new(scope, "DOMException").unwrap();
    if let Some(constructor) = global.get(scope, exception_name.into()) {
        let key = dom_exception_key(scope);
        global.set_private(scope, key, constructor);
    }
    if capture_control_clone(scope).is_none() {
        return;
    }
    bind_method(
        scope,
        global,
        "__documentBasicsNative",
        document_basics::dispatch,
    );
    bind_method(scope, global, "__selectorDiagnostic", selector_diagnostic);
    bind_method(
        scope,
        global,
        "__piAttributesNative",
        pi_attributes::dispatch,
    );
    run_js(scope, include_str!("pi_attributes.js"));
    run_js(scope, include_str!("element_tokens.js"));
    run_js(scope, include_str!("element_relations.js"));
    // Capture isolate-shared private records before document_basics retires them.
    run_js(scope, include_str!("svg_lengths.js"));
    run_js(scope, include_str!("svg_smil.js"));
    run_js(scope, include_str!("svg_matrix.js"));
    // HTMLImageElement image-state accessors + the document record's `imageHost` (needs the
    // collection-record helpers, which document_basics.js retires).
    run_js(scope, include_str!("html_image.js"));
    run_js(scope, include_str!("image_bitmap.js"));
    // HTMLTrackElement members and its TextTrack (turbo-dom#74).
    run_js(scope, include_str!("html_track.js"));
    run_js(scope, include_str!("document_basics.js"));
    document_legacy::install(scope);
    capture_node_projector(scope);
    dom_implementation::install(scope);
    dom_traversal::install(scope);
    xml_documents::install(scope);
    // Root flags must exist before template realization adopts nested contents.
    let declared = shadow_html::register(scope, declared);
    template_contents::install(scope);
    for root in declared.iter().rev() {
        template_contents::realize(scope, *root);
    }
    mutation_observers::install(scope);
    shadow_slots::install(scope);
    shadow_html::install(scope);
    run_js(
        scope,
        "__tsNs.initSmilObserver(); delete __tsNs.initSmilObserver;",
    );
    sanitizer::install(scope);
    dom_parser::install(scope);
    script_state::install(scope);
    range_contents::install(scope);
    bind_method(scope, global, "__htmlTextNative", html_text::dispatch);
    run_js(scope, include_str!("html_text.js"));
    html_popover::install(scope);
    document_xpath::install(scope);
    event_listeners::install(scope);
    bind_method(scope, global, "__observableCall", observable_calls::call);
    bind_method(
        scope,
        global,
        "__observableReport",
        observable_calls::report_incumbent,
    );
    bind_method(
        scope,
        global,
        "__observableErrorFactory",
        observable_calls::error_factory,
    );
    bind_method(
        scope,
        global,
        "__observableIsPromise",
        observable_calls::is_promise,
    );
    bind_method(
        scope,
        global,
        "__observablePromiseThen",
        observable_calls::promise_then,
    );
    run_js(scope, include_str!("observable.js"));
    element_members::install(scope);
    html_dialog::install(scope);
    pointer_events::install(scope);
    bind_method(scope, global, "__formNative", form_controls_native);
    run_js(scope, include_str!("form_outputs.js"));
    run_js(scope, include_str!("form_controls.js"));
    run_js(scope, include_str!("form_collections.js"));
    reference_target::install(scope);
    interest_invokers::install(scope);
    html_invokers::install(scope);
    focus_group::install(scope);
    input_members::install(scope);
    file_inputs::install(scope);
    select_element::install(scope);
    animations::install(scope);
    recovery_capture_checkpoint(scope, "install:before-recovery-capture");
    capture_bootstrap_callback::<TerminationRecovery>(
        scope,
        global,
        "__captureTerminationRecovery",
    );
    recovery_capture_checkpoint(scope, "install:after-recovery-capture");
    typed_om::install(scope);
    hyperlink_utils::install(scope);
    form_pseudo::install(scope);
    // Fullscreen options capture the canonical Screen brand at install time.
    bind_method(
        scope,
        global,
        "__screenOrientationActive",
        screen_orientation_active,
    );
    run_js(scope, include_str!("screen.js"));
    user_activation_gates::install(scope);
    view_transitions::install(scope);
    selection::install(scope);
    editing::install(scope);
    capture_bootstrap_callback::<InputCapabilityBrand>(
        scope,
        global,
        "__captureInputCapabilityBrand",
    );
    capture_bootstrap_callback::<FormDataEventDispatcher>(scope, global, "__captureFormDataEvent");
    capture_bootstrap_callback::<FocusEventFactory>(scope, global, "__captureFocusEvent");
    capture_bootstrap_callback::<FormEntryListReader>(scope, global, "__captureFormEntries");
    capture_bootstrap_callback::<FormSubmissionDispatcher>(
        scope,
        global,
        "__captureFormSubmission",
    );
    if !try_capture_bootstrap_callback::<EventRecordAccessor>(scope, global, "__captureEventRecord")
    {
        return;
    }
    if !try_capture_bootstrap_callback::<HostEventDispatcher>(
        scope,
        global,
        "__captureHostEventDispatch",
    ) {
        return;
    }
    // turbo-dom#484 timer regression: engine-task bracket hook (invoked from
    // Rust via `engine_task_scope`; see that fn's doc). Captured and deleted
    // like every other `__capture*` bootstrap callback so page script never
    // sees the dunder (`key_order_tests::page_reaches_no_engine_shims_chrome_lacks`).
    capture_bootstrap_callback::<EngineTaskScope>(scope, global, "__engineTaskScope");
    event_handlers::install(scope, None, "about:blank");
    window_history::install(scope);
    message_channel::install(scope);
    custom_elements::install(scope);
    element_internals::install(scope);
    // After custom_elements re-creates the HTML constructors, so static members stay on them.
    run_js(scope, include_str!("interface_members.js"));
    run_js(scope, include_str!("html_reflections.js"));
    run_js(scope, include_str!("html_tables.js"));
    // HTMLInstallElement members (the <install> element; turbo-dom#600). After html_reflections.js
    // so the member order (manifestId, manifest, isValid, invalidReason, onvalidationstatuschange,
    // constructor) matches Chrome 158.
    run_js(scope, include_str!("html_install.js"));
    // ResizeObserver / IntersectionObserver (+ their entry / size interfaces; the observers gap).
    // A self-contained honest fire-once stub — no layout engine, so geometry is zero and the
    // embedder (turbo-surf) supplies real rects. Interface shape matches Chrome 158 exactly.
    run_js(scope, include_str!("observers.js"));
    // window.visualViewport + the VisualViewport interface (honest stub; no layout engine).
    // After the EventTarget subclass constructor is captured (eventTargetConstructor).
    run_js(scope, include_str!("visual_viewport.js"));
    // Numeric CSSOM-View fallbacks until the host supplies layout-backed accessors.
    run_js(scope, include_str!("cssom_view_fallback.js"));
    // Platform globals: URL, URLSearchParams, TextEncoder, TextDecoder (present in Chrome 156+).
    // Self-contained module; URL/URLSearchParams marshal to the rust-url backend bound above.
    run_js(scope, include_str!("platform_globals.js"));
    capture_dom_error_constructor(scope);
    html_media::install(scope);
    run_js(scope, include_str!("offscreen_canvas.js"));
    run_js(scope, include_str!("video_frame.js"));
    // The event handler IDL attributes register through the final EventTarget methods,
    // captured before any page script runs (turbo-dom#172).
    run_js(scope, include_str!("window_interface.js"));
    image_png::install(scope);
    run_js(scope, include_str!("captured_intrinsics.js"));
    let key = v8::String::new(scope, "__setInlineHandler").unwrap();
    if let Some(setter) = global
        .get(scope, key.into())
        .and_then(|value| v8::Local::<v8::Function>::try_from(value).ok())
    {
        context_rehydrate::capture::<InlineHandlerSetter>(scope, setter);
        global.delete(scope, key.into());
    }
    // Chrome's document owns only `location`: bootstrap shims set on the instance move to
    // Document.prototype, or yield to the member already there (turbo-dom#221).
    run_js(scope, "(function(){'use strict';const d=document,proto=Document.prototype,keys=Reflect.ownKeys(d);for(const key of keys){if(key==='location')continue;const descriptor=Reflect.getOwnPropertyDescriptor(d,key);if(!(key in proto))Reflect.defineProperty(proto,key,descriptor);Reflect.deleteProperty(d,key);}})();");
    document_stream::install(scope);
    run_js(scope, include_str!("check_visibility.js"));
    svg_geometry::install(scope);
    // Last: reorder every interface's own keys to Chrome's order.
    key_order::installed(scope);
    #[cfg(test)]
    expose_test_namespace(scope);
}

fn bind_document(scope: &mut v8::PinScope) {
    // invariant: an installed DOM tree is in scope
    let root = with_tree(|t| t.root()).unwrap();
    let body_h = with_tree(|t| t.query_selector("body")).flatten();
    let head_h = with_tree(|t| t.query_selector("head")).flatten();
    let html_h = with_tree(|t| t.query_selector("html")).flatten();

    // document = the root node object + document methods.
    let document = wrap(scope, root);
    bind_method(scope, document, "createElement", doc_create_element);
    bind_method(scope, document, "createTextNode", doc_create_text_node);
    bind_method(scope, document, "getElementById", doc_get_element_by_id);
    bind_method(scope, document, "querySelector", doc_query_selector);
    bind_method(scope, document, "querySelectorAll", doc_query_selector_all);
    bind_method(scope, document, "createElementNS", doc_create_element_ns);
    bind_method(scope, document, "createAttribute", doc_create_attribute);
    bind_method(
        scope,
        document,
        "createAttributeNS",
        doc_create_attribute_ns,
    );
    bind_method(
        scope,
        document,
        "createDocumentFragment",
        doc_create_fragment,
    );
    bind_method(scope, document, "createComment", doc_create_comment);
    if let Some(b) = body_h {
        let body = wrap(scope, b);
        let key = v8::String::new(scope, "body").unwrap();
        document.set(scope, key.into(), body.into());
    }
    if let Some(head) = head_h {
        let head = wrap(scope, head);
        let key = v8::String::new(scope, "head").unwrap();
        document.set(scope, key.into(), head.into());
    }
    if let Some(html) = html_h {
        let de = wrap(scope, html);
        let key = v8::String::new(scope, "documentElement").unwrap();
        document.set(scope, key.into(), de.into());
    }

    let global = scope.get_current_context().global(scope);
    let name = v8::String::new(scope, "turbo-dom.ownership.window-document").unwrap();
    let owner = v8::Private::for_api(scope, Some(name));
    global.set_private(scope, owner, document.into());
    let key = v8::String::new(scope, "document").unwrap();
    global.set(scope, key.into(), document.into());
    // window = globalThis
    let key = v8::String::new(scope, "window").unwrap();
    global.set(scope, key.into(), global.into());
}

/// Compile + run a JS snippet in the current context (best-effort).
thread_local! {
    /// Whether a termination cut an install script short since the last install began.
    static SETUP_TERMINATED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
thread_local! {
    /// Test hook (turbo-dom#184): terminate execution as the N-th install script starts, the
    /// way an embedder's watchdog can land in the middle of setup.
    pub(crate) static TERMINATE_AT_RUN_JS: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
}

#[cfg(test)]
thread_local! {
    /// Test gate (turbo-dom#249): install scripts run on this thread.
    pub(crate) static ENGINE_SCRIPTS_RUN: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
thread_local! {
    static CHECKED_BOOTSTRAP_ERRORS: std::cell::RefCell<Option<usize>> = const { std::cell::RefCell::new(None) };
    static INJECT_BOOTSTRAP_ERROR: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
#[path = "branch_coverage.rs"]
mod branch_coverage;

fn run_js(scope: &mut v8::PinScope, src: &str) {
    #[cfg(test)]
    let instrumented = branch_coverage::instrumented(src);
    #[cfg(test)]
    let src = instrumented.as_deref().unwrap_or(src);
    #[cfg(test)]
    let src = if INJECT_BOOTSTRAP_ERROR.with(|flag| flag.replace(false)) {
        "throw new Error('injected bootstrap error')"
    } else {
        src
    };
    #[cfg(test)]
    TERMINATE_AT_RUN_JS.with(|at| match at.get() {
        Some(0) => {
            at.set(None);
            scope.terminate_execution();
        }
        Some(n) => at.set(Some(n - 1)),
        None => {}
    });
    let tc = std::pin::pin!(v8::TryCatch::new(scope));
    let tc = &mut tc.init();
    let result = crate_surface::run_engine_script_cached(tc, src);
    if tc.has_terminated() {
        SETUP_TERMINATED.with(|t| t.set(true));
    }
    #[cfg(test)]
    if result.is_none() || tc.has_caught() || tc.has_terminated() {
        CHECKED_BOOTSTRAP_ERRORS.with(|errors| {
            if let Some(count) = errors.borrow_mut().as_mut() {
                *count += 1;
            }
        });
    }
    #[cfg(test)]
    {
        let exception = tc.exception();
        branch_coverage::check_private_install(tc, exception);
    }
    #[cfg(not(test))]
    let _ = result;
    if tc.has_caught() && log_enabled() {
        let msg = tc
            .exception()
            .map(|e| e.to_rust_string_lossy(tc))
            .unwrap_or_default();
        eprintln!("[rust-dom] bootstrap threw: {msg}");
    }
}

// Only opted-in tests change behavior; production setup stays best-effort.
#[cfg(test)]
fn with_checked_bootstrap<T>(f: impl FnOnce() -> T) -> T {
    struct Restore(Option<usize>);
    impl Drop for Restore {
        fn drop(&mut self) {
            CHECKED_BOOTSTRAP_ERRORS.with(|v| *v.borrow_mut() = self.0);
        }
    }
    let previous = CHECKED_BOOTSTRAP_ERRORS.with(|v| v.borrow_mut().replace(0));
    let _restore = Restore(previous);
    let result = f();
    let count = CHECKED_BOOTSTRAP_ERRORS.with(|v| v.borrow().unwrap_or(0));
    assert_eq!(count, 0, "bootstrap scripts threw {count} exception(s)");
    result
}

#[cfg(test)]
fn install_independent_xml_checked(
    scope: &mut v8::PinScope,
    source: &str,
    content_type: &str,
    encoding: &str,
) -> Result<bool, XmlWindowError> {
    with_checked_bootstrap(|| install_independent_xml(scope, source, content_type, encoding))
}

#[cfg(test)]
fn install_checked(scope: &mut v8::PinScope) {
    with_checked_bootstrap(|| install(scope));
}

#[cfg(test)]
fn install_with_html_checked(scope: &mut v8::PinScope, html: &str) {
    with_checked_bootstrap(|| install_with_html(scope, html));
}

#[cfg(test)]
fn install_independent_html_checked(scope: &mut v8::PinScope, html: &str) {
    with_checked_bootstrap(|| install_independent_html(scope, html));
}

#[cfg(test)]
#[test]
fn checked_bootstrap_rejects_an_injected_install_error() {
    tests::init_v8();
    let isolate = &mut tests::plain_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    INJECT_BOOTSTRAP_ERROR.with(|flag| flag.set(true));
    let failed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        install_with_html_checked(scope, "<!doctype html><body></body>");
    }));
    assert!(failed.is_err(), "injected bootstrap error was not detected");
    assert!(CHECKED_BOOTSTRAP_ERRORS.with(|errors| errors.borrow().is_none()));
    reset();
}

#[cfg(test)]
#[test]
fn checked_bootstrap_rejects_unexpected_termination() {
    tests::init_v8();
    let isolate = &mut tests::plain_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    TERMINATE_AT_RUN_JS.with(|at| at.set(Some(0)));
    let failed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        install_with_html_checked(scope, "<!doctype html><body></body>");
    }));
    scope.cancel_terminate_execution();
    assert!(
        failed.is_err(),
        "unexpected bootstrap termination was not detected"
    );
    assert!(CHECKED_BOOTSTRAP_ERRORS.with(|errors| errors.borrow().is_none()));
    reset();
}

// Test scripts must not turn a JavaScript exception into a passing Rust test.
// Async callers must separately check completion and rejection.
#[cfg(test)]
fn run_js_checked(scope: &mut v8::PinScope, src: &str) {
    let instrumented = branch_coverage::instrumented(src);
    let src = instrumented.as_deref().unwrap_or(src);
    let tc = std::pin::pin!(v8::TryCatch::new(scope));
    let tc = &mut tc.init();
    let result = crate_surface::run_engine_script_cached(tc, src);
    let exception = tc.exception();
    branch_coverage::check_private_install(tc, exception);
    if result.is_none() || tc.has_caught() || tc.has_terminated() {
        let msg = tc
            .exception()
            .map(|e| e.to_rust_string_lossy(tc))
            .unwrap_or_else(|| "script failed without an exception".to_string());
        panic!("test JavaScript failed: {msg}");
    }
}

#[cfg(test)]
#[test]
fn checked_test_script_rejects_javascript_errors() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_with_html(scope, "<!doctype html><body></body>");
    for source in ["throw new Error('test sentinel')", "let = ;"] {
        let failed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            run_js_checked(scope, source);
        }));
        assert!(failed.is_err(), "script unexpectedly passed: {source}");
    }
    run_js_checked(scope, "globalThis.checkedHelperRecovered = true");
    reset();
}

/// JS enrichment shims layered over the native rtdom binding — browser globals/constructors
/// (navigator, Event subclasses, DOM-interface ctors with Symbol.hasInstance), CSSOM `.sheet`,
/// and pure-JS document extras. Kept in a sibling .js file (not Rust) so the shims are editable
/// as JS; the Rust side is purely the rtdom↔V8 binding.
const BOOTSTRAP: &str = include_str!("browser_env.js");

#[path = "dom_traversal.rs"]
mod dom_traversal;
#[path = "range_contents.rs"]
mod range_contents;
#[path = "range_live.rs"]
mod range_live;
#[path = "selection.rs"]
mod selection;
pub use focus_group::{sequential_focus_navigation, SequentialFocusOrigin, SequentialFocusStep};
pub use selection::{keyboard_control_selection, CaretKey, KeyboardSelectionOutcome};

/// Reclaim native tree records only after their actual owner Document is collected.
/// Call at a host execution/GC boundary; this never clears a retained document.
pub fn sweep_collected_documents() -> usize {
    dom_ownership::sweep_collected()
}
#[cfg(test)]
pub fn native_listener_subscription_count_for_testing() -> usize {
    event_listeners::subscription_count()
}
#[cfg(test)]
pub fn native_document_count_for_testing() -> usize {
    OTHER_DOMS.with(|states| {
        states
            .borrow()
            .values()
            .filter(|state| state.dom.is_some())
            .count()
    }) + DOM.with(|state| usize::from(state.borrow().is_some()))
}

/// Settle DOM ownership work that mutating calls on a large tree deferred (turbo-dom#112).
/// Hosts call this whenever control returns to their event loop (between tasks), so a detached
/// subtree becomes collectable before the next task; until then the deferral only retains more.
pub fn flush_ownership(scope: &mut v8::PinScope) {
    dom_ownership::reconcile_all(scope);
}

/// Reset the per-thread DOM (call between test files when reusing an isolate).
pub fn reset() {
    mutation_observers::may_queue_events();
    // An embedding's cached runtime may be destroyed after a binding TLS cell.
    // That cell has already released its handles; clear every cell still alive.
    dom_ownership::forget_deferred();
    let _ = OTHER_DOMS.try_with(|d| d.borrow_mut().clear());
    let _ = DOM_CONTEXTS.try_with(|d| d.borrow_mut().clear());
    let _ = DOM_ID.try_with(|d| d.set(0));
    let _ = NEXT_DOM_ID.try_with(|d| d.set(1));
    let _ = STYLE.try_with(|s| s.borrow_mut().clear());
    let _ = LISTENERS.try_with(|s| s.borrow_mut().clear());
    event_listeners::reset_node_subscriptions();
    let _ = ACTIVE.try_with(|a| *a.borrow_mut() = None);
    let _ = STYLE_STATE_EPOCH.try_with(|epoch| epoch.set(epoch.get() + 1));
    clear_selector_memo();
    if log_enabled() {
        dump_missing();
    }
    let _ = DOM.try_with(|d| *d.borrow_mut() = None);
    // Release every host drag operation and its retained Files/wrappers (#597 A). Done while
    // the isolate is still alive at reset time, so dropping the File globals is safe.
    drag_operation::reset();
    // Review R1 M6: the init-script registry is per-thread state too. An
    // embedder that teardown-resets without also calling
    // `clear_init_scripts()` would otherwise leak scripts into the next
    // isolate's installs.
    let _ = INIT_SCRIPTS.try_with(|s| s.borrow_mut().clear());
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Once;

    static INIT: Once = Once::new();
    pub(super) fn init_v8() {
        INIT.call_once(|| {
            // Memory-pressure GC cancels optimizing jobs without waiting for their
            // context handles. Keep compilation synchronous in ownership tests.
            v8::V8::set_flags_from_string("--no-concurrent-recompilation --allow-natives-syntax");
            let platform = v8::new_default_platform(0, false).make_shared();
            v8::V8::initialize_platform(platform);
            v8::V8::initialize();
        });
    }

    /// The isolate a test installs into: from the startup snapshot when
    /// `TURBO_DOM_SNAPSHOT_PATH` is set (its installs then take the snapshot path,
    /// turbo-dom#249), else a plain one.
    pub(crate) fn new_isolate() -> v8::OwnedIsolate {
        init_v8();
        if snapshot_path_configured() {
            if let Some(blob) = snapshot_blob() {
                return v8::Isolate::new(blob.create_params());
            }
        }
        v8::Isolate::new(Default::default())
    }

    /// A plain isolate on every path, for a test that configures the engine bootstrap
    /// itself (test namespaces, deferred key order, embedder global templates, termination
    /// inside install scripts): a snapshot carries one fixed bootstrap.
    pub(crate) fn plain_isolate() -> v8::OwnedIsolate {
        init_v8();
        v8::Isolate::new(Default::default())
    }

    /// turbo-dom#183 without the allocation: a refused string (None) throws V8's own
    /// `RangeError: Invalid string length` and yields the empty string; a made one passes through.
    #[test]
    fn string_or_range_error_throws() {
        init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        v8::tc_scope!(let scope, scope);
        let made = v8::String::new(scope, "ab");
        let kept = string_or_range_error(scope, made);
        assert_eq!(kept.to_rust_string_lossy(scope), "ab");
        assert!(!scope.has_caught());
        let refused = string_or_range_error(scope, None);
        assert_eq!(refused.length(), 0);
        let exception = scope.exception().unwrap();
        assert!(exception.is_native_error());
        assert_eq!(
            exception.to_rust_string_lossy(scope),
            "RangeError: Invalid string length"
        );
        let utf8 = utf8_string(scope, "é");
        assert_eq!(utf8.to_rust_string_lossy(scope), "é");
        let units = unit_string(scope, &[0xe9, 0x62]);
        assert_eq!(units.to_rust_string_lossy(scope), "éb");
    }

    /// turbo-dom#183: a DOM string past V8's length limit throws `RangeError: Invalid string
    /// length` (V8's own message) instead of aborting the process.
    #[test]
    #[ignore = "turbo-dom#183: allocates about 1 GiB; string_or_range_error_throws covers it"]
    fn unit_string_past_the_limit_throws_range_error() {
        init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        v8::tc_scope!(let scope, scope);
        let units = vec![u16::from(b'a'); v8::String::MAX_LENGTH + 1];
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            unit_string(scope, &units).length()
        }));
        drop(units);
        assert_eq!(result.ok(), Some(0));
        let exception = scope.exception().unwrap();
        assert_eq!(
            exception.to_rust_string_lossy(scope),
            "RangeError: Invalid string length"
        );
    }

    #[test]
    fn native_parser_positions_use_actual_units_and_private_window_ownership() {
        init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        install_with_html_source_positions(scope, "😀\r\n<style id=active>x{color:red}</style><template><style id=inert>x{color:blue}</style><b style=color:red></b></template>");
        let code = v8::String::new(scope, "document.getElementById('active')").unwrap();
        let script = v8::Script::compile(scope, code, None).unwrap();
        let value = script.run(scope).unwrap();
        let active = v8::Local::<v8::Object>::try_from(value).unwrap();
        let position = node_parser_position(scope, active, None).unwrap();
        assert_eq!(
            (position.utf16_offset, position.line, position.column),
            (21, 2, 18)
        );
        assert!(node_has_window_owner(scope, active));
        let code = v8::String::new(
            scope,
            "document.querySelector('template').content.querySelector('#inert')",
        )
        .unwrap();
        let script = v8::Script::compile(scope, code, None).unwrap();
        let inert = v8::Local::<v8::Object>::try_from(script.run(scope).unwrap()).unwrap();
        // The inert association imports storage, so it does not claim a new input token.
        assert!(node_parser_position(scope, inert, None).is_none());
        assert!(!node_has_window_owner(scope, inert));
        let code = v8::String::new(
            scope,
            "document.implementation.createHTMLDocument().createElement('b')",
        )
        .unwrap();
        let script = v8::Script::compile(scope, code, None).unwrap();
        let value = script.run(scope).unwrap();
        let factory = v8::Local::<v8::Object>::try_from(value).unwrap();
        assert!(node_parser_position(scope, factory, None).is_none());
        assert!(!node_has_window_owner(scope, factory));
        let fake = v8::Object::new(scope);
        assert!(node_parser_position(scope, fake, None).is_none());
        assert!(!node_has_window_owner(scope, fake));
        let code = v8::String::new(scope, "Object.defineProperty(document.getElementById('active'),'ownerDocument',{get(){throw Error('guest getter')}});Object.defineProperty(globalThis,'document',{get(){throw Error('guest document')}})").unwrap();
        let script = v8::Script::compile(scope, code, None).unwrap();
        assert!(script.run(scope).is_some());
        assert_eq!(node_parser_position(scope, active, None), Some(position));
        assert!(node_has_window_owner(scope, active));
        reset();
    }

    #[test]
    fn parser_positions_follow_actual_adoption_owner_across_creation_realms() {
        init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let parent = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, parent);
        install_with_html_source_positions(scope, "<style id=foreign>x{}</style>");
        let node = with_tree(|tree| tree.query_selector("#foreign"))
            .flatten()
            .unwrap();
        let node = wrap(scope, node);
        let original = node_parser_position(scope, node, None).unwrap();
        let child = v8::Context::new(scope, Default::default());
        {
            let scope = &mut v8::ContextScope::new(scope, child);
            let mut units = vec![0xd800, 13, 10];
            units.extend("<style id=child>x{}</style>".encode_utf16());
            install_independent_utf16_source_positions(scope, &units);
            let code = v8::String::new(scope, "document.getElementById('child')").unwrap();
            let script = v8::Script::compile(scope, code, None).unwrap();
            let actual = script.run(scope).unwrap();
            let actual = v8::Local::<v8::Object>::try_from(actual).unwrap();
            let position = node_parser_position(scope, actual, None).unwrap();
            assert_eq!(
                (position.utf16_offset, position.line, position.column),
                (19, 2, 17)
            );
            let key = v8::String::new(scope, "foreignNode").unwrap();
            child.global(scope).set(scope, key.into(), node.into());
            let code = v8::String::new(
                scope,
                "document.body.appendChild(document.adoptNode(foreignNode))",
            )
            .unwrap();
            let script = v8::Script::compile(scope, code, None).unwrap();
            assert!(script.run(scope).is_some());
            assert!(node_has_window_owner(scope, node));
            // Adoption currently imports native storage, so lexical provenance
            // is deliberately absent instead of claiming a new input token.
            assert!(node_parser_position(scope, node, None).is_none());
        }
        assert_eq!(original.line, 1);
        reset();
    }

    #[test]
    fn css_authorization_preserves_original_source_code_units() {
        init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope,isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        let mut units = "<style>/*".encode_utf16().collect::<Vec<_>>();
        units.extend([0xd800, 120, 0xdc00]);
        units.extend("*/</style><b style='".encode_utf16());
        units.extend([0xdc01, 121, 0xd802]);
        units.extend("'></b>".encode_utf16());
        install_with_utf16_source_positions(scope, &units);
        let code=v8::String::new(scope,"globalThis.rows=[];(doc,node,kind,text)=>{rows.push([kind,Array.from({length:text.length},(_,i)=>text.charCodeAt(i))]);return false}").unwrap();
        let script = v8::Script::compile(scope, code, None).unwrap();
        let callback = script.run(scope).unwrap();
        install_css_policy(
            scope,
            v8::Local::<v8::Function>::try_from(callback).unwrap(),
        );
        let code = v8::String::new(scope, "JSON.stringify(rows)").unwrap();
        let script = v8::Script::compile(scope, code, None).unwrap();
        let value = script.run(scope).unwrap();
        let rows: serde_json::Value =
            serde_json::from_str(&value.to_rust_string_lossy(scope)).unwrap();
        assert_eq!(
            rows,
            serde_json::json!([
                ["style-src-elem", [47, 42, 55296, 120, 56320, 42, 47]],
                ["style-src-attr", [56321, 121, 55298]]
            ])
        );
        reset();
    }

    #[test]
    fn css_parser_metadata_keeps_template_sheets_inert_and_reauthorizes_adoption() {
        init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        install_with_html_source_positions(scope, "<style id=active>x{color:red}</style><template><style id=inert>x{color:blue}</style><b style=color:red></b></template>");
        let code = v8::String::new(scope, "globalThis.rows=[];(document,node,kind,text,metas,source)=>{rows.push({tag:node.localName,kind,initial:Array.isArray(metas),...source});return false}").unwrap();
        let script = v8::Script::compile(scope, code, None).unwrap();
        let value = script.run(scope).unwrap();
        let callback = v8::Local::<v8::Function>::try_from(value).unwrap();
        install_css_policy(scope, callback);
        let code = v8::String::new(
            scope,
            "document.querySelector('template').content.querySelector('#inert')",
        )
        .unwrap();
        let script = v8::Script::compile(scope, code, None).unwrap();
        let inert = v8::Local::<v8::Object>::try_from(script.run(scope).unwrap()).unwrap();
        let key = v8::String::new(scope, "inertStyle").unwrap();
        scope
            .get_current_context()
            .global(scope)
            .set(scope, key.into(), inert.into());
        let code = v8::String::new(scope, r#"(()=>{
          if(rows.length!==2||rows[0].tag!=='style'||rows[0].kind!=='style-src-elem'||rows[0].line!==1||rows[0].column!==18||rows[0].offset!==17||!rows[0].ownerWindow||!rows[0].initial)throw Error('active lexical metadata '+JSON.stringify(rows));
          if(rows[1].tag!=='b'||rows[1].kind!=='style-src-attr'||rows[1].ownerWindow||!rows[1].initial||'line'in rows[1])throw Error('template attribute parser authorization '+JSON.stringify(rows));
          Object.defineProperty(Object.prototype,'ownerWindow',{set(){throw Error('guest metadata setter')},configurable:true});
          const style=inertStyle;if(style.ownerDocument===document||style.ownerDocument.defaultView!==null)throw Error('associated inert ownership');
          void style.sheet;if(rows.length!==2)throw Error('inert sheet authorization');
          document.body.appendChild(style);void style.sheet;
          if(rows.length!==3||rows[2].tag!=='style'||rows[2].kind!=='style-src-elem'||!rows[2].ownerWindow||rows[2].initial||'column'in rows[2])throw Error('activation authorization '+JSON.stringify(rows));
          return 'ok';
        })()"#).unwrap();
        let catch = std::pin::pin!(v8::TryCatch::new(scope));
        let catch = &mut catch.init();
        let script = v8::Script::compile(catch, code, None).unwrap();
        let value = script.run(catch).unwrap_or_else(|| {
            panic!("{}", catch.exception().unwrap().to_rust_string_lossy(catch))
        });
        assert_eq!(value.to_rust_string_lossy(catch), "ok");
        reset();
    }

    #[test]
    fn native_range_clones_preserve_boundaries_without_exposing_or_forging_records() {
        init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        install_with_html(scope, "<body><p id=target>abcdef</p></body>");
        let code = v8::String::new(scope, r#"(()=>{
          const range=document.createRange(),text=document.getElementById('target').firstChild;
          if(range.startContainer!==document||range.endContainer!==document||range.startOffset!==0||Object.keys(range).length)throw Error('initial range');
          range.setStart(text,1);range.setEnd(text,4);
          const clone=range.cloneRange();
          if(clone===range||Object.getPrototypeOf(clone)!==Range.prototype||clone.startContainer!==text||clone.endContainer!==text||clone.startOffset!==1||clone.endOffset!==4||String(clone)!=='bcd')throw Error('cloned range');
          clone.collapse(true);if(!clone.collapsed||range.collapsed||range.endOffset!==4)throw Error('independent boundaries');
          clone.startOffset=5;if(clone.startOffset!==1)throw Error('readonly boundary');
          if(Object.prototype.toString.call(clone)!=='[object Range]'||!Function.prototype.toString.call(Range.prototype.cloneRange).includes('[native code]'))throw Error('native shape');
          let errors=0;for(const value of [{},Object.create(Range.prototype)])try{Range.prototype.cloneRange.call(value);}catch(e){if(e.name==='TypeError')errors++;}
          if(errors!==2||'__nativeRangeRecord'in globalThis)throw Error('private range brand');
          return 'ok';
        })()"#).unwrap();
        let catch = std::pin::pin!(v8::TryCatch::new(scope));
        let catch = &mut catch.init();
        let script = v8::Script::compile(catch, code, None).unwrap();
        let value = script.run(catch).unwrap_or_else(|| {
            panic!("{}", catch.exception().unwrap().to_rust_string_lossy(catch))
        });
        assert_eq!(value.to_rust_string_lossy(catch), "ok");
        reset();
    }

    #[test]
    fn borrowed_range_clone_uses_method_realm_and_preserves_foreign_document_boundaries() {
        init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let parent = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, parent);
        install_with_html(scope, "<body><p>parent</p></body>");
        let child = v8::Context::new(scope, Default::default());
        let foreign = {
            let child_scope = &mut v8::ContextScope::new(scope, child);
            install_with_html(child_scope, "<body><p>foreign</p></body>");
            let code=v8::String::new(child_scope,"(()=>{const range=document.createRange();range.selectNodeContents(document.querySelector('p').firstChild);return range;})()").unwrap();
            let script = v8::Script::compile(child_scope, code, None).unwrap();
            v8::Global::new(child_scope, script.run(child_scope).unwrap())
        };
        let foreign = dom_ownership::local(scope, foreign);
        let key = v8::String::new(scope, "foreignRange").unwrap();
        scope
            .get_current_context()
            .global(scope)
            .set(scope, key.into(), foreign);
        let code=v8::String::new(scope,r#"(()=>{
          const clone=Range.prototype.cloneRange.call(foreignRange);
          if(Object.getPrototypeOf(clone)!==Range.prototype||Object.getPrototypeOf(foreignRange)===Range.prototype||clone.startContainer!==foreignRange.startContainer||String(clone)!=='foreign')throw Error('borrowed range ownership');
          const fragment=clone.createContextualFragment('<b>child</b>');
          if(fragment.ownerDocument!==foreignRange.startContainer.ownerDocument||fragment.firstChild.ownerDocument!==fragment.ownerDocument)throw Error('associated document');
          clone.collapse(true);if(foreignRange.collapsed||!clone.collapsed)throw Error('foreign independent boundaries');
          return 'ok';
        })()"#).unwrap();
        let catch = std::pin::pin!(v8::TryCatch::new(scope));
        let catch = &mut catch.init();
        let script = v8::Script::compile(catch, code, None).unwrap();
        let value = script.run(catch).unwrap_or_else(|| {
            panic!("{}", catch.exception().unwrap().to_rust_string_lossy(catch))
        });
        assert_eq!(value.to_rust_string_lossy(catch), "ok");
        reset();
    }

    #[test]
    fn native_media_queries_validate_receivers_without_advertising_unavailable_decoders() {
        init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        install(scope);
        let code=v8::String::new(scope,r#"(()=>{
          const video=document.createElement('video'),audio=new Audio();
          if(Object.getPrototypeOf(audio)!==HTMLAudioElement.prototype||Audio.prototype!==HTMLAudioElement.prototype||Object.prototype.toString.call(audio)!=='[object HTMLAudioElement]')throw Error('Audio ownership');
          if(typeof video.canPlayType!=='function'||video.canPlayType.length!==1||!Function.prototype.toString.call(video.canPlayType).includes('[native code]'))throw Error('media native function');
          let conversions=0;const type={toString(){conversions++;return 'audio/wav';}};
          if(audio.canPlayType(type)!==''||conversions!==1||video.canPlayType('video/mp4; codecs="avc1.42E01E"')!==''||video.canPlayType('unsupported/type')!=='')throw Error('unsupported codec query');
          let errors=0;for(const fn of [()=>video.canPlayType(),()=>video.canPlayType(Symbol()),()=>HTMLMediaElement.prototype.canPlayType.call({},'audio/wav'),()=>HTMLMediaElement.prototype.canPlayType.call(document.createElement('div'),'audio/wav')])try{fn();}catch(e){if(e.name==='TypeError')errors++;}
          if(errors!==4)throw Error('media receiver/conversion');
          return 'ok';
        })()"#).unwrap();
        let catch = std::pin::pin!(v8::TryCatch::new(scope));
        let catch = &mut catch.init();
        let script = v8::Script::compile(catch, code, None).unwrap();
        let value = script.run(catch).unwrap_or_else(|| {
            panic!("{}", catch.exception().unwrap().to_rust_string_lossy(catch))
        });
        assert_eq!(value.to_rust_string_lossy(catch), "ok");
        reset();
    }

    #[test]
    fn native_click_prevents_recursive_activation_and_preserves_cancelable_untrusted_dispatch() {
        init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        install_with_html(scope, "<body><a id=link href='#target'>link</a></body>");
        let code=v8::String::new(scope,r#"(()=>{
          const element=document.getElementById('link');let calls=0,trusted;
          element.addEventListener('click',event=>{calls++;trusted=event.isTrusted;event.preventDefault();if(!event.bubbles||!event.cancelable)throw Error('click flags');element.click();});
          const result=HTMLElement.prototype.click.call(element);
          if(result!==undefined||calls!==1||trusted!==false)throw Error('recursive click activation');
          let failed=false;try{HTMLElement.prototype.click.call({});}catch(e){failed=e.name==='TypeError';}
          if(!failed)throw Error('click receiver brand');
          return 'ok';
        })()"#).unwrap();
        let catch = std::pin::pin!(v8::TryCatch::new(scope));
        let catch = &mut catch.init();
        let script = v8::Script::compile(catch, code, None).unwrap();
        let value = script.run(catch).unwrap_or_else(|| {
            panic!("{}", catch.exception().unwrap().to_rust_string_lossy(catch))
        });
        assert_eq!(value.to_rust_string_lossy(catch), "ok");
        reset();
    }

    #[test]
    fn namespace_lookup_on_non_element_nodes_matches_chrome156() {
        // Oracle: Chrome 156.0.8078.47 headless; Document's lookup start is its
        // documentElement, which bootstrap captured before document_basics.js defined it.
        init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        install_with_html(scope, r#"<!doctype html><html xmlns:q="urn:q"><body>"#);
        let code = v8::String::new(scope, r#"(()=>{
          const out=[];const N=[document,document.doctype,document.createDocumentFragment(),document.documentElement.getAttributeNode('xmlns:q'),document.createAttribute('lone')];
          for(const n of N){out.push([n.isDefaultNamespace(null),n.isDefaultNamespace('http://www.w3.org/1999/xhtml'),n.lookupNamespaceURI(null),n.lookupNamespaceURI('q'),n.lookupNamespaceURI('xml'),n.lookupPrefix('urn:q'),n.lookupPrefix('http://www.w3.org/1999/xhtml')]);}
          const x=document.implementation.createDocument(null,null);out.push([x.isDefaultNamespace(null),x.lookupNamespaceURI(null),x.lookupPrefix('urn:q')]);
          return JSON.stringify(out);
        })()"#).unwrap();
        let catch = std::pin::pin!(v8::TryCatch::new(scope));
        let catch = &mut catch.init();
        let script = v8::Script::compile(catch, code, None).unwrap();
        let value = script.run(catch).unwrap_or_else(|| {
            panic!("{}", catch.exception().unwrap().to_rust_string_lossy(catch))
        });
        assert_eq!(
            value.to_rust_string_lossy(catch),
            r#"[[false,true,"http://www.w3.org/1999/xhtml",null,"http://www.w3.org/XML/1998/namespace",null,null],[true,false,null,null,null,null,null],[true,false,null,null,null,null,null],[false,true,"http://www.w3.org/1999/xhtml",null,"http://www.w3.org/XML/1998/namespace",null,null],[true,false,null,null,null,null,null],[true,null,null]]"#
        );
        reset();
    }

    #[test]
    fn native_namespace_attributes_preserve_uri_identity_ownership_and_scope() {
        init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope,isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        install(scope);
        let source=v8::String::new(scope,r#"(()=>{
          const element=document.createElementNS('urn:element','p:Mixed');
          const other=document.createElement('div');
          element.setAttributeNS('urn:first','one:value','first');
          element.setAttributeNS('urn:second','two:value','second');
          element.setAttribute('value','plain');
          const attribute=element.getAttributeNodeNS('urn:first','value');
          const errors=[];for(const action of [()=>element.setAttributeNS(null,'p:value','x'),()=>element.setAttributeNS('urn:wrong','xml:lang','x'),()=>other.setAttributeNode(attribute),()=>other.setAttributeNode({name:'fake',value:'x'}),()=>element.appendChild(attribute)])try{action();errors.push('missing')}catch(error){errors.push(error.name)}
          attribute.value='live';const clone=attribute.cloneNode();
          const before=[element instanceof Element,!(element instanceof HTMLElement),element.namespaceURI,element.prefix,element.localName,element.tagName,attribute instanceof Attr,attribute instanceof Node,attribute.nodeType,attribute.ownerElement===element,attribute.ownerDocument===document,attribute===element.getAttributeNode('one:value'),attribute===element.attributes[0],element.getAttributeNS('urn:first','value'),element.getAttributeNS('urn:second','value'),element.getAttributeNS(null,'value'),element.getAttributeNS('urn:absent','value'),clone.value,clone.ownerElement];
          const replacement=document.createAttributeNS('urn:first','new:value');replacement.value='replaced';
          const removed=element.setAttributeNodeNS(replacement);before.push(removed===attribute,attribute.ownerElement===null,replacement.ownerElement===element,element.getAttributeNodeNS('urn:first','value')===replacement);
          element.removeAttributeNS('urn:first','value');before.push(replacement.ownerElement===null,replacement.value,!element.hasAttributeNS('urn:first','value'));
          const xmlns='http://www.w3.org/2000/xmlns/';element.setAttributeNS(xmlns,'xmlns:q','urn:lookup');
          const child=document.createElementNS(null,'child');element.appendChild(child);
          before.push(child.lookupNamespaceURI('q'),child.lookupPrefix('urn:lookup'),child.lookupNamespaceURI('xml'),element.lookupNamespaceURI('p'),element.getAttributeNodeNS(xmlns,'q').lookupNamespaceURI('q'));
          const copy=element.cloneNode(true);before.push(copy.namespaceURI,copy.prefix,copy.localName,copy.getAttributeNS('urn:second','value'));
          return JSON.stringify([before,errors]);
        })()"#).unwrap();
        let script = v8::Script::compile(scope, source, None).unwrap();
        let result = script.run(scope).unwrap().to_rust_string_lossy(scope);
        assert_eq!(
            result,
            r#"[[true,true,"urn:element","p","Mixed","p:Mixed",true,true,2,true,true,true,true,"live","second","plain",null,"live",null,true,true,true,true,true,"replaced",true,"urn:lookup","q","http://www.w3.org/XML/1998/namespace","urn:element","urn:lookup","urn:element","p","Mixed","second"],["NamespaceError","NamespaceError","InUseAttributeError","TypeError","HierarchyRequestError"]]"#
        );
        reset();
    }

    #[test]
    fn processing_instruction_pseudoattributes_cache_and_mutation() {
        init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        install_with_html_checked(scope, "<!doctype html><body>");
        run_js_checked(
            scope,
            r#"(() => {
          const check = (v,m) => { if (!v) throw Error(m); };
          const pi = document.createProcessingInstruction('x', `one="1" two='2'`);
          check(pi.hasAttributes() && pi.getAttribute('one') === '1', 'parse');
          check(pi.getAttributeNames().join(',') === 'one,two', 'names');
          const records = new MutationObserver(() => {}); records.observe(pi, {characterData:true, characterDataOldValue:true});
          const range = document.createRange(); range.setStart(pi, 2); range.setEnd(pi, 3);
          pi.setAttribute('one', 'A&B');
          check(pi.getAttribute('one') === 'A&B' && pi.data.includes('&amp;'), 'set');
          check(records.takeRecords().length === 1 && range.startOffset === 2, 'mutation and range');
          pi.removeAttribute('two'); check(!pi.hasAttribute('two'), 'remove');
          check(pi.toggleAttribute('three') === undefined && pi.hasAttribute('three'), 'toggle');
          check(pi.toggleAttribute('three', false) === undefined && !pi.hasAttribute('three'), 'forced toggle');
          pi.setAttribute('bad', '\0'); check(pi.getAttribute('bad') === '\0', 'invalid cached');
          const clone = pi.cloneNode(); check(!clone.hasAttributes(), 'clone reparses');
          document.implementation.createHTMLDocument('').adoptNode(pi); check(pi.getAttribute('bad') === '\0', 'adoption preserves cache');
          pi.data = pi.data; check(!pi.hasAttributes(), 'data invalidates');
          const ordered = []; try { pi.setAttribute({toString(){ordered.push('name');return 'bad name'}}, {toString(){ordered.push('value');return 'v'}}); throw Error('missing error'); } catch(e) { check(e.name === 'InvalidCharacterError', 'invalid name'); }
          check(ordered.join(',') === 'name,value', 'conversion order');
          const nonXml = document.createProcessingInstruction('x', '');
          nonXml.setAttribute('$foo', 'v'); check(nonXml.getAttribute('$foo') === 'v', 'local name accepted');
          nonXml.data = nonXml.data; check(!nonXml.hasAttributes(), 'non XML name reparsed');
          const foreign = document.implementation.createHTMLDocument('');
          const moved = document.createProcessingInstruction('x', '');
          moved.setAttribute({toString(){foreign.adoptNode(moved);return 'a'}}, {toString(){document.adoptNode(moved);return 'v'}});
          check(moved.ownerDocument === document && moved.getAttribute('a') === 'v', 'coercion adoption');
          moved.setAttribute('bad', '\0'); moved.replaceData(0, 0, '');
          check(!moved.hasAttributes(), 'replaceData invalidates cache');
          const apply = Reflect.apply, string = globalThis.String;
          try { Reflect.apply = () => { throw Error('poisoned apply'); }; globalThis.String = () => { throw Error('poisoned String'); };
            moved.data = ''; moved.setAttribute('safe', 'yes'); check(moved.getAttribute('safe') === 'yes', 'intrinsics');
          } finally { Reflect.apply = apply; globalThis.String = string; }
          const saved = Object.getOwnPropertyDescriptor(Array.prototype, '0'); let names;
          try { Object.defineProperty(Array.prototype, '0', {get(){throw Error('poisoned getter')},set(){throw Error('poisoned setter')},configurable:true}); names = moved.getAttributeNames(); }
          finally { if (saved) Object.defineProperty(Array.prototype, '0', saved); else delete Array.prototype[0]; }
          check(names.length === 1 && names[0] === 'safe', 'array prototype');
          const htmlValue = document.createProcessingInstruction('x', ''); htmlValue.setAttribute('a', '\u00a0');
          check(htmlValue.data === 'a="&nbsp;"' && !htmlValue.cloneNode().hasAttributes(), 'HTML whitespace');
          const xml = new DOMParser().parseFromString('<root/>', 'application/xml');
          const xmlValue = xml.createProcessingInstruction('x', ''); xmlValue.setAttribute('a', '\t\n\r');
          check(xmlValue.data === 'a="&#9;&#10;&#13;"' && xmlValue.cloneNode().getAttribute('a') === '\t\n\r', 'XML whitespace');
          check(document.createProcessingInstruction('x', 'a="a\tb\nc"').getAttribute('a') === 'a b c', 'parsed whitespace');
          const short = document.createProcessingInstruction('x', 'a="123456" b="789"');
          const live = document.createRange(); live.setStart(short, 12); live.setEnd(short, 17);
          const watch = new MutationObserver(() => {}); watch.observe(short, {characterData:true, characterDataOldValue:true});
          short.setAttribute('a', ''); const changes = watch.takeRecords();
          check(short.data.length === 12 && live.startOffset === 12 && live.endOffset === 17, 'range past data');
          check(changes.length === 1 && changes[0].oldValue === 'a="123456" b="789"', 'old mutation data');
          let illegal = false; try { ProcessingInstruction.prototype.getAttribute.call({}, 'a'); } catch (e) { illegal = e instanceof TypeError; } check(illegal, 'brand');
        })()"#,
        );
        reset();
    }

    #[test]
    fn processing_instruction_uses_real_tree_and_utf16_character_data() {
        init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        install_independent_html(scope, "<!doctype html><body>");
        let parsed = parse_html_document(scope, "<body>", false);
        let key = v8::String::new(scope, "targetDocument").unwrap();
        scope
            .get_current_context()
            .global(scope)
            .set(scope, key.into(), parsed.into());
        let source=v8::String::new(scope,r#"(()=>{
          const fail=message=>{throw Error(message)};
          const pi=document.createProcessingInstruction('test','a😀b');
          if(!(pi instanceof ProcessingInstruction)||!(pi instanceof CharacterData)||pi.nodeType!==7||pi.nodeName!=='test'||pi.target!=='test'||pi.length!==4)fail('identity');
          pi.insertData(3,'!');if(pi.data!=='a😀!b'||pi.substringData(1,2)!=='😀')fail('UTF16');
          document.body.appendChild(pi);if(document.body.textContent!==''||document.body.innerHTML!=='<?test a😀!b?>')fail('serialize');
          const clone=pi.cloneNode();if(clone===pi||clone.target!==pi.target||clone.data!==pi.data)fail('clone');
          if(targetDocument.adoptNode(pi)!==pi||pi.ownerDocument!==targetDocument||pi.parentNode!==null||pi.target!=='test')fail('adopt');
          const cases=[()=>document.createCDATASection('x'),()=>document.createProcessingInstruction('bad name','x'),()=>document.createProcessingInstruction('x','?>'),()=>pi.deleteData(99,1)];
          const errors=cases.map(action=>{try{action();return null}catch(e){return [e.name,e.code,e instanceof DOMException]}});
          const conversion=document.createProcessingInstruction('convert','data');conversion.nodeValue=null;if(conversion.data!=='')fail('nullable nodeValue');
          try{conversion.data=Symbol();fail('Symbol conversion')}catch(e){if(!(e instanceof TypeError))throw e}
          document.body.nodeValue='ignored';if(document.body.nodeValue!==null||document.body.childNodes.length!==0)fail('element nodeValue');
          const child=document.createProcessingInstruction('child','data');document.body.appendChild(child);child.before('before');child.after('after');child.remove();if(child.parentNode!==null||document.body.textContent!=='beforeafter')fail('child methods');
          document.xmlStandalone=true;document.xmlVersion='1.0';
          return JSON.stringify([errors,document.xmlEncoding,document.xmlStandalone,document.xmlVersion,document.rootElement]);
        })()"#).unwrap();
        let script = v8::Script::compile(scope, source, None).unwrap();
        let result = script.run(scope).unwrap().to_rust_string_lossy(scope);
        assert_eq!(
            result,
            r#"[[["NotSupportedError",9,true],["InvalidCharacterError",5,true],["InvalidCharacterError",5,true],["IndexSizeError",1,true]],null,true,"1.0",null]"#
        );
        reset();
    }

    #[test]
    fn native_control_prototypes_match_independent_chrome() {
        init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope,isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        install_independent_html(scope, "<!doctype html><body>");
        v8::tc_scope!(let scope,scope);
        let source = v8::String::new(scope, include_str!("control_prototypes_probe.js")).unwrap();
        let script = v8::Script::compile(scope, source, None).unwrap();
        let result = script.run(scope);
        assert!(
            result.is_some(),
            "{}",
            scope
                .exception()
                .map(|value| value.to_rust_string_lossy(scope))
                .unwrap_or_default()
        );
        let actual = v8::json::stringify(scope, result.unwrap())
            .unwrap()
            .to_rust_string_lossy(scope);
        let control: serde_json::Value =
            serde_json::from_str(include_str!("control_prototypes_chrome155.json")).unwrap();
        use sha2::{Digest, Sha256};
        assert_eq!(
            control["probeSha256"],
            format!(
                "{:x}",
                Sha256::digest(include_bytes!("control_prototypes_probe.js"))
            )
        );
        assert_eq!(control["errors"], serde_json::json!([]));
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&actual).unwrap(),
            control["result"]
        );
        reset();
    }

    #[test]
    fn native_checkedness_matches_independent_chrome() {
        init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope,isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        install_independent_html(scope, "<!doctype html><body>");
        let source = v8::String::new(scope, include_str!("checkedness_probe.js")).unwrap();
        let actual = v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap();
        let actual = v8::json::stringify(scope, actual)
            .unwrap()
            .to_rust_string_lossy(scope);
        let control: serde_json::Value =
            serde_json::from_str(include_str!("checkedness_chrome155.json")).unwrap();
        use sha2::{Digest, Sha256};
        assert_eq!(
            control["probeSha256"],
            format!(
                "{:x}",
                Sha256::digest(include_bytes!("checkedness_probe.js"))
            )
        );
        assert_eq!(control["errors"], serde_json::json!([]));
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&actual).unwrap(),
            control["result"]
        );
        reset();
    }

    #[test]
    fn native_control_labels_borrow_uses_receiver_realm() {
        init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope,isolate);
        let parent = v8::Context::new(scope, Default::default());
        let child = v8::Context::new(scope, Default::default());
        child.set_security_token(parent.get_security_token(scope));
        let child_input = {
            let scope = &mut v8::ContextScope::new(scope, child);
            install_independent_html(scope, "<!doctype html><label for=i></label><input id=i>");
            let source = v8::String::new(scope, "document.getElementById('i')").unwrap();
            v8::Script::compile(scope, source, None)
                .unwrap()
                .run(scope)
                .unwrap()
        };
        {
            let scope = &mut v8::ContextScope::new(scope, parent);
            install_independent_html(scope, "<!doctype html><body>");
            let global = parent.global(scope);
            let key = v8::String::new(scope, "childInput").unwrap();
            global.set(scope, key.into(), child_input);
            let key = v8::String::new(scope, "childGlobal").unwrap();
            global.set(scope, key.into(), child.global(scope).into());
            let source=v8::String::new(scope,"(()=>{const list=Object.getOwnPropertyDescriptor(HTMLInputElement.prototype,'labels').get.call(childInput);return JSON.stringify([list instanceof NodeList,list instanceof childGlobal.NodeList,childInput.labels===list,list.length,NodeList.prototype.item.call(list,0).htmlFor]);})()").unwrap();
            let result = v8::Script::compile(scope, source, None)
                .unwrap()
                .run(scope)
                .unwrap()
                .to_rust_string_lossy(scope);
            assert_eq!(result, r#"[false,true,true,1,"i"]"#);
        }
        reset();
    }

    #[test]
    fn native_control_labels_match_chrome() {
        init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope,isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        install_independent_html(scope, "<!doctype html><body>");
        let source = v8::String::new(scope, include_str!("control_labels_probe.js")).unwrap();
        let value = v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap();
        let actual = v8::json::stringify(scope, value)
            .unwrap()
            .to_rust_string_lossy(scope);
        let control: serde_json::Value =
            serde_json::from_str(include_str!("control_labels_chrome155.json")).unwrap();
        use sha2::{Digest, Sha256};
        assert_eq!(control["browser"], "Chrome/155.0.8059.80");
        assert_eq!(control["v8"], "15.5.35.23");
        assert_eq!(
            control["casesSha256"],
            format!(
                "{:x}",
                Sha256::digest(include_bytes!("radio_dirty_cases.json"))
            )
        );
        assert_eq!(control["errors"], serde_json::json!([]));
        assert_eq!(
            control["probeSha256"],
            format!(
                "{:x}",
                Sha256::digest(include_bytes!("control_labels_probe.js"))
            )
        );
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&actual).unwrap(),
            control["result"][0]["result"]
        );
        reset();
    }

    #[test]
    fn native_form_data_constructor_entry_arguments_match_chrome() {
        init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope,isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        install_independent_html(scope, "<!doctype html><body>");
        let global = scope.get_current_context().global(scope);
        bind_method(
            scope,
            global,
            "__entryConstructor",
            |scope, args, mut rv| {
                if let Some(entries) =
                    form_data_constructor_entries(scope, args.get(0), args.get(1))
                {
                    rv.set(entries.into());
                }
            },
        );
        let source=v8::String::new(scope,"globalThis.FormData=class {constructor(form,submitter){return __entryConstructor(form,submitter);}}").unwrap();
        v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap();
        let source = v8::String::new(scope, include_str!("formdata_constructor_probe.js")).unwrap();
        let actual = v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap();
        let actual = v8::json::stringify(scope, actual)
            .unwrap()
            .to_rust_string_lossy(scope);
        let control: serde_json::Value =
            serde_json::from_str(include_str!("formdata_constructor_chrome155.json")).unwrap();
        use sha2::{Digest, Sha256};
        assert_eq!(control["browser"], "Chrome/155.0.8059.80");
        assert_eq!(control["v8"], "15.5.35.23");
        assert_eq!(control["errors"], serde_json::json!([]));
        for (key, source) in [
            (
                "casesSha256",
                include_bytes!("formdata_constructor_cases.json").as_slice(),
            ),
            (
                "probeSha256",
                include_bytes!("formdata_constructor_probe.js").as_slice(),
            ),
        ] {
            assert_eq!(control[key], format!("{:x}", Sha256::digest(source)));
        }
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&actual).unwrap(),
            control["result"][0]["result"]
        );
        reset();
    }

    #[test]
    fn native_form_value_reader_uses_only_registered_private_authority() {
        init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope,isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        install_independent_html(scope, "<!doctype html><form id=f>");
        let global = scope.get_current_context().global(scope);
        bind_method(scope, global, "__readerTest", form_controls_native);
        let source=v8::String::new(scope,"(()=>{const token={};globalThis.readerToken=token;const brands=new WeakSet([token]);return value=>brands.has(value)?Object.freeze({kind:'private-test'}):null;})()").unwrap();
        let reader = v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap();
        assert!(install_form_value_reader(
            scope,
            v8::Local::<v8::Function>::try_from(reader).unwrap()
        ));
        let source=v8::String::new(scope,"JSON.stringify([__readerTest('value-snapshot',document.getElementById('f'),readerToken).kind,__readerTest('value-snapshot',document.getElementById('f'),{kind:'private-test'})])").unwrap();
        let actual = v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap()
            .to_rust_string_lossy(scope);
        assert_eq!(actual, r#"["private-test",null]"#);
        reset();
    }

    #[test]
    fn native_form_submission_snapshots_are_ordered_and_host_admitted() {
        init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        use sha2::{Digest, Sha256};
        let cases: serde_json::Value =
            serde_json::from_str(include_str!("form_entrylist_cases.json")).unwrap();
        let expected: serde_json::Value =
            serde_json::from_str(include_str!("form_entrylist_chrome155.json")).unwrap();
        assert_eq!(expected["browser"], "Chrome/155.0.8059.80");
        assert_eq!(expected["v8"], "15.5.35.23");
        assert_eq!(expected["errors"], serde_json::json!([]));
        for (key, source) in [
            (
                "casesSha256",
                include_bytes!("form_entrylist_cases.json").as_slice(),
            ),
            (
                "probeSha256",
                include_bytes!("form_entrylist_probe.js").as_slice(),
            ),
        ] {
            assert_eq!(expected[key], format!("{:x}", Sha256::digest(source)));
        }
        install_independent_html(scope, cases[0]["html"].as_str().unwrap());
        let callback=v8::String::new(scope,r#"(function(op,form,submitter,payload){if(op==='active')return true;if(!Object.isFrozen(payload)||!Object.isFrozen(payload.entries)||!Object.isFrozen(payload.entries[0])||Object.getPrototypeOf(payload)!==null)throw Error('snapshot');globalThis.saved=payload;return true;})"#).unwrap();
        let callback = v8::Script::compile(scope, callback, None)
            .unwrap()
            .run(scope)
            .unwrap();
        assert!(install_form_submission_handler(
            scope,
            v8::Local::<v8::Function>::try_from(callback).unwrap()
        ));
        let source=v8::String::new(scope,r#"(()=>{const form=document.getElementById('f');form.requestSubmit(document.getElementById('b'));const entries=saved.entries.map(x=>[x[0],x[1]]);for(const i of saved.charsetEntries)entries[i][1]='UTF-8';form.firstChild.value='changed';return JSON.stringify(entries);})()"#).unwrap();
        let actual = v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap()
            .to_rust_string_lossy(scope);
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&actual).unwrap(),
            expected["result"][0]["result"]
        );
        let source = v8::String::new(scope, "document.getElementById('f')").unwrap();
        let form = v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap();
        let source = v8::String::new(scope, "document.getElementById('b')").unwrap();
        let submitter = v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap();
        let entries = form_submission_entries(
            scope,
            v8::Local::<v8::Object>::try_from(form).unwrap(),
            submitter,
        )
        .unwrap();
        let entries = v8::json::stringify(scope, entries.into())
            .unwrap()
            .to_rust_string_lossy(scope);
        let mut expected = expected["result"][0]["result"].clone();
        expected[0][1] = serde_json::json!("changed");
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&entries).unwrap(),
            expected
        );
        let key = v8::String::new(scope, "document").unwrap();
        let document = scope
            .get_current_context()
            .global(scope)
            .get(scope, key.into())
            .unwrap();
        assert_eq!(
            form_submission_base_href(scope, v8::Local::<v8::Object>::try_from(document).unwrap())
                .as_deref(),
            None
        );
        reset();
    }

    #[test]
    fn native_form_validation_and_request_submit_match_independent_chrome() {
        init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        install_independent_html(scope, "<!doctype html><body></body>");
        v8::tc_scope!(let scope, scope);
        let source = v8::String::new(scope, include_str!("form_methods_probe.js")).unwrap();
        let result = v8::Script::compile(scope, source, None).unwrap().run(scope);
        if result.is_none() {
            let exception = scope.exception().unwrap();
            let text = exception.to_rust_string_lossy(scope);
            let stack = scope
                .stack_trace()
                .map(|stack| stack.to_rust_string_lossy(scope));
            panic!("{text}: {stack:?}");
        }
        let result = result.unwrap();
        let json = v8::json::stringify(scope, result)
            .unwrap()
            .to_rust_string_lossy(scope);
        let actual: serde_json::Value = serde_json::from_str(&json).unwrap();
        let control: serde_json::Value =
            serde_json::from_str(include_str!("form_methods_chrome155.json")).unwrap();
        assert_eq!(control["browser"], "Chrome/155.0.8059.80");
        assert_eq!(control["v8"], "15.5.35.23");
        assert_eq!(control["errors"], serde_json::json!([]));
        use sha2::{Digest, Sha256};
        for (name, source) in [
            (
                "casesSha256",
                include_bytes!("form_methods_cases.json").as_slice(),
            ),
            (
                "probeSha256",
                include_bytes!("form_methods_probe.js").as_slice(),
            ),
        ] {
            assert_eq!(control[name], format!("{:x}", Sha256::digest(source)));
        }
        for (key, expected) in control["result"][0]["result"].as_object().unwrap() {
            assert_eq!(&actual[key], expected, "{key}");
        }
        assert_eq!(actual, control["result"][0]["result"]);
        reset();
    }

    #[test]
    fn native_form_sandbox_admission_preserves_clicks_and_document_ownership() {
        init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        install_independent_html(scope, "<form><button>submit</button></form>");
        let source = v8::String::new(scope, r#"globalThis.events=[];document.querySelector('button').addEventListener('click',()=>events.push('click'));document.querySelector('form').addEventListener('submit',event=>{events.push(event.isTrusted?'submit-trusted':'submit');event.preventDefault()});"#).unwrap();
        v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap();
        for blocked in [true, false, true] {
            set_form_submission_blocked(scope, blocked);
            let source =
                v8::String::new(scope, "document.querySelector('button').click()").unwrap();
            v8::Script::compile(scope, source, None)
                .unwrap()
                .run(scope)
                .unwrap();
        }
        let child = v8::Context::new(scope, Default::default());
        {
            let child_scope = &mut v8::ContextScope::new(scope, child);
            install_independent_html(child_scope, "<form><button>child</button></form>");
            set_form_submission_blocked(child_scope, false);
        }
        let source = v8::String::new(
            scope,
            "document.querySelector('button').click();JSON.stringify(events)",
        )
        .unwrap();
        let result = v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap()
            .to_rust_string_lossy(scope);
        assert_eq!(
            result,
            r#"["click","click","submit-trusted","click","click"]"#
        );
        reset();
    }

    #[test]
    fn authored_handlers_compile_real_functions_and_preserve_property_override_and_scope() {
        init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope,isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        install_independent_html(
            scope,
            r#"<body><form id='scopeForm'><button id='btn' value='native' onclick="seen.push([this===btn,event.type,value,scopeForm.id]);return false"></button></form></body>"#,
        );
        let source=v8::String::new(scope,r#"(()=>{globalThis.seen=[];const button=document.getElementById('btn');globalThis.btn=button;globalThis.scopeForm=document.getElementById('scopeForm');const handler=button.onclick;const first=button.dispatchEvent(new Event('click',{cancelable:true}));button.onclick=()=>seen.push('manual');button.dispatchEvent(new Event('click'));button.setAttribute('onclick','seen.push("changed")');button.dispatchEvent(new Event('click'));button.removeAttribute('onclick');button.dispatchEvent(new Event('click'));return JSON.stringify([handler.name,handler.length,Function.prototype.toString.call(handler).includes('seen.push'),first,seen,button.onclick]);})()"#).unwrap();
        let script = v8::Script::compile(scope, source, None).unwrap();
        let result = script.run(scope).unwrap().to_rust_string_lossy(scope);
        assert_eq!(
            result,
            r#"["onclick",1,true,false,[[true,"click","native","scopeForm"],"manual","changed"],null]"#
        );
        reset();
    }

    #[test]
    fn document_collections_and_adoption_preserve_live_native_nodes() {
        init_v8();
        EXPOSE_TEST_NAMESPACE.with(|expose| expose.set(true));
        let isolate = &mut crate::browser_env::tests::plain_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        install_independent_html(scope,"<!doctype html><body><form id='first' name='named'></form><img><a href='/'></a><a name='anchor'></a><embed></body>");
        let parsed = parse_html_document(scope, "<!doctype html><body></body>", false);
        let key = v8::String::new(scope, "targetDocument").unwrap();
        scope
            .get_current_context()
            .global(scope)
            .set(scope, key.into(), parsed.into());
        let child = v8::Context::new(scope, Default::default());
        let child_collection = {
            let child_scope = &mut v8::ContextScope::new(scope, child);
            install_independent_html(
                child_scope,
                "<!doctype html><body><span id='child'></span><span></span></body>",
            );
            let code = v8::String::new(child_scope, "document.body.children").unwrap();
            let script = v8::Script::compile(child_scope, code, None).unwrap();
            let value = script.run(child_scope).unwrap();
            v8::Global::new(child_scope, value)
        };
        let value = dom_ownership::local(scope, child_collection);
        let key = v8::String::new(scope, "childCollection").unwrap();
        scope
            .get_current_context()
            .global(scope)
            .set(scope, key.into(), value);
        let code = v8::String::new(scope,r#"(()=>{
          const fail=message=>{throw new Error(message)};
          const forms=document.forms, children=document.body.children, nodes=document.body.childNodes;
          if(Object.getOwnPropertyDescriptor(HTMLCollection.prototype,'length').get.call(childCollection)!==2||HTMLCollection.prototype.namedItem.call(childCollection,'child')!==childCollection[0])fail('cross-realm collection brand');
          const forged=globalThis.__testNs.makeNamedObject(HTMLCollection.prototype,()=>({kind:'HTMLCollection',read:()=>[]}),true);let rejected=false;try{Object.getOwnPropertyDescriptor(HTMLCollection.prototype,'length').get.call(forged)}catch(e){rejected=e instanceof TypeError;}if(!rejected)fail('forged collection');

          if(Array.isArray(forms)||!(forms instanceof HTMLCollection)||forms!==document.forms||forms.first!==forms[0]||forms.namedItem('named')!==forms[0])fail('collection brand/identity/names');
          const descriptor=Object.getOwnPropertyDescriptor(forms,'0');
          if(descriptor.writable||!descriptor.enumerable||!descriptor.configurable||Object.getOwnPropertyDescriptor(forms,'first').enumerable)fail('collection descriptors');
          const first=forms[0];Reflect.set(forms,'0',null);Reflect.defineProperty(forms,'0',{value:null});if(forms[0]!==first||Reflect.deleteProperty(forms,'0'))fail('collection mutation');
          forms.expando=7;if(forms.expando!==7)fail('collection expando');
          const extra=document.createElement('form');document.body.append(extra);
          if(forms.length!==2||children.length!==6||nodes.length!==6||!(nodes instanceof NodeList)||Array.from(forms)[1]!==extra)fail('live children');
          const staticList=document.querySelectorAll('form');document.body.append(document.createElement('form'));
          if(staticList.length!==2||forms.length!==3||!(staticList instanceof NodeList)||staticList.namedItem!==undefined)fail('static NodeList');
          if(document.images.length!==1||document.links.length!==1||document.anchors.length!==1||document.embeds!==document.plugins||document.applets.length)fail('document collections');
          const byName=document.getElementsByName('named');first.setAttribute('name','changed');if(byName.length||!(byName instanceof NodeList))fail('live name query');
          if(document.compatMode!=='CSS1Compat'||!(document.doctype instanceof DocumentType)||document.doctype.name!=='html'||document.doctype.nodeName!=='html'||document.doctype.ownerDocument!==document)fail('doctype');
          const doctype=document.doctype;doctype.remove();if(document.doctype!==null||document.compatMode!=='CSS1Compat')fail('doctype mode persistence');
          targetDocument.doctype.remove();if(targetDocument.adoptNode(doctype)!==doctype||doctype.ownerDocument!==targetDocument)fail('doctype adoption');targetDocument.insertBefore(doctype,targetDocument.documentElement);if(targetDocument.doctype!==doctype||doctype.name!=='html')fail('adopted doctype tree');
          document.designMode='ON';document.designMode='invalid';if(document.designMode!=='on')fail('designMode');
          document.dir='RTL';document.bgColor='red';if(document.dir!=='rtl'||document.documentElement.getAttribute('dir')!=='RTL'||document.body.getAttribute('bgcolor')!=='red')fail('document reflected state');
          const div=document.createElement('div'),input=document.createElement('input');div.append(input);document.body.append(div);input.value='dirty';div.nonce='private';div.setAttribute('nonce','updated');
          div.nonce='private';if(div.cloneNode(true).nonce!=='private')fail('private nonce clone');div.setAttribute('nonce','updated');
          let events=0;input.addEventListener('change',()=>events++);
          const attr=div.getAttributeNode('nonce');const shadow=div.attachShadow({mode:'closed'});const shadowText=document.createTextNode('shadow');shadow.append(shadowText);
          const moved=targetDocument.adoptNode(div);
          if(attr.ownerElement!==div||attr.ownerDocument!==targetDocument||div.getAttributeNode('nonce')!==attr||shadow.host!==div||shadow.ownerDocument!==targetDocument||shadowText.ownerDocument!==targetDocument||shadow.firstChild!==shadowText)fail('adoption attr/shadow ownership');
          if(moved!==div||div.parentNode||input.ownerDocument!==targetDocument||div.ownerDocument!==targetDocument||input.value!=='dirty'||div.nonce!=='updated')fail('adoption identity/state');
          targetDocument.querySelector('body').append(div);input.dispatchEvent(new Event('change'));
          if(events!==1||targetDocument.querySelector('input')!==input||document.querySelector('input'))fail('adoption listeners/tree');
          document.adoptNode(div);document.body.append(div);if(input.ownerDocument!==document)fail('adoption roundtrip');
          let order=[];document.onabort=()=>order.push('first');document.addEventListener('abort',()=>order.push('listener'));document.onabort=()=>order.push('replacement');document.dispatchEvent(new Event('abort'));if(order.join()!=='replacement,listener')fail('document handler ordering');
          return 'ok';
        })()"#).unwrap();
        let script = v8::Script::compile(scope, code, None).unwrap();
        let catch = std::pin::pin!(v8::TryCatch::new(scope));
        let catch = &mut catch.init();
        let value = script.run(catch).unwrap_or_else(|| {
            panic!("{}", catch.exception().unwrap().to_rust_string_lossy(catch))
        });
        assert_eq!(value.to_rust_string_lossy(catch), "ok");
        let code = v8::String::new(
            catch,
            "document.querySelector('div').nonce='unreflected';document.querySelector('div')",
        )
        .unwrap();
        let script = v8::Script::compile(catch, code, None).unwrap();
        let source = v8::Local::<v8::Object>::try_from(script.run(catch).unwrap()).unwrap();
        let copied = import_document_node(catch, parsed, source, true).unwrap();
        let key = v8::String::new(catch, "importedNode").unwrap();
        catch
            .get_current_context()
            .global(catch)
            .set(catch, key.into(), copied.into());
        let code=v8::String::new(catch,"importedNode.nonce==='unreflected'&&importedNode.firstChild.value==='dirty'&&importedNode.ownerDocument===targetDocument&&importedNode!==document.querySelector('div')").unwrap();
        let script = v8::Script::compile(catch, code, None).unwrap();
        assert!(script.run(catch).unwrap().is_true());
        reset();
    }

    #[test]
    fn host_frame_membership_uses_native_light_document_connections() {
        init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        install_with_html(
            scope,
            "<body><iframe id=light sandbox='allow-scripts'></iframe><div id=host></div></body>",
        );
        let code = v8::String::new(scope,"const detached=document.createElement('iframe');const shadow=document.getElementById('host').attachShadow({mode:'closed'});const inner=document.createElement('iframe');shadow.append(inner);[document.getElementById('light'),detached,inner]").unwrap();
        let value = v8::Script::compile(scope, code, None)
            .unwrap()
            .run(scope)
            .unwrap();
        let nodes = v8::Local::<v8::Array>::try_from(value).unwrap();
        for (index, expected) in [(0, true), (1, false), (2, false)] {
            let node = nodes
                .get_index(scope, index)
                .unwrap()
                .to_object(scope)
                .unwrap();
            assert_eq!(is_light_document_node(scope, node), expected);
            assert_eq!(
                node_attribute(scope, node, "sandbox").as_deref(),
                (index == 0).then_some("allow-scripts")
            );
            let key = v8::String::new(scope, "isConnected").unwrap();
            node.set(scope, key.into(), v8::Boolean::new(scope, !expected).into());
            assert_eq!(is_light_document_node(scope, node), expected);
            let document = with_tree(|tree| tree.root())
                .map(|handle| wrap(scope, handle))
                .unwrap();
            assert_eq!(composed_contains_node(scope, document, node), index != 1);
        }
        reset();
    }

    #[test]
    fn event_records_preserve_readonly_descriptors_and_dispatch_phases() {
        init_v8();
        EXPOSE_TEST_NAMESPACE.with(|expose| expose.set(true));
        let isolate = &mut crate::browser_env::tests::plain_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        install_with_html(scope, "<body><main><button>press</button></main></body>");
        let source = v8::String::new(scope, r#"(() => {
          const before=new Event('clock-before').timeStamp;
          const event=new Event('test',{bubbles:true,cancelable:true,composed:true});
          const after=new Event('clock-after').timeStamp;
          const descriptor=Object.getOwnPropertyDescriptor(event,'isTrusted');
          let invalid=false;try{descriptor.get.call({})}catch(e){invalid=e instanceof TypeError}
          event.type='changed';event.bubbles=false;event.__trusted=true;
          delete event.__trusted;
          const descriptors=['type','target','currentTarget','eventPhase','bubbles','cancelable','defaultPrevented','composed','timeStamp'].every(name=>{
            const d=Object.getOwnPropertyDescriptor(Event.prototype,name);return d.enumerable&&d.configurable&&typeof d.get==='function'&&!d.set&&!Object.hasOwn(event,name);
          });
          const phases=[],button=document.querySelector('button'),main=document.querySelector('main');
          main.addEventListener('test',e=>phases.push([e.eventPhase,e.currentTarget===main,e.composedPath()[0]===button]),true);
          button.addEventListener('test',e=>{phases.push([e.eventPhase,e.currentTarget===button,e.target===button]);e.preventDefault();});
          main.addEventListener('test',e=>phases.push([e.eventPhase,e.currentTarget===main,e.defaultPrevented]));
          const result=button.dispatchEvent(event);
          return JSON.stringify({keys:Object.keys(event),descriptor:[descriptor.enumerable,descriptor.configurable,!descriptor.set,descriptor.get.name,descriptor.get.length,!Object.hasOwn(descriptor.get,'prototype')],invalid,descriptors,
            readonly:event.type==='test'&&event.bubbles&&event.isTrusted===false,
            stamp:Number.isFinite(event.timeStamp)&&event.timeStamp>=0&&event.timeStamp>=before&&event.timeStamp<=after,tag:Object.prototype.toString.call(event),phases,
            after:[result,event.defaultPrevented,event.currentTarget,event.eventPhase,event.composedPath().length,event.target===button],
            private:!('__nativeEventRecord'in globalThis)&&!('__captureEventRecord'in globalThis)&&!('ttEventRecords'in globalThis.__testNs)});
        })()"#).unwrap();
        let value = v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap();
        let value: serde_json::Value =
            serde_json::from_str(&value.to_rust_string_lossy(scope)).unwrap();
        assert_eq!(value["keys"], serde_json::json!(["isTrusted"]));
        assert_eq!(
            value["descriptor"],
            serde_json::json!([true, false, true, "get isTrusted", 0, true])
        );
        for name in ["invalid", "descriptors", "readonly", "stamp", "private"] {
            assert_eq!(value[name], true, "{value}");
        }
        assert_eq!(value["tag"], "[object Event]");
        assert_eq!(
            value["phases"],
            serde_json::json!([[1, true, true], [2, true, true], [3, true, true]])
        );
        assert_eq!(
            value["after"],
            serde_json::json!([false, true, null, 0, 0, true])
        );
    }

    #[test]
    fn host_event_trust_is_private_and_script_redispatch_clears_it() {
        init_v8();
        let isolate = &mut crate::browser_env::tests::plain_isolate();
        v8::scope!(let scope, isolate);
        let global_template = v8::ObjectTemplate::new(scope);
        global_template.set_internal_field_count(2);
        let context = v8::Context::new(
            scope,
            v8::ContextOptions {
                global_template: Some(global_template),
                ..Default::default()
            },
        );
        let scope = &mut v8::ContextScope::new(scope, context);
        install(scope);
        let source = v8::String::new(scope, "globalThis.event=new Event('test');event").unwrap();
        let event = v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap();
        let event = v8::Local::<v8::Object>::try_from(event).unwrap();
        let source=v8::String::new(scope,"globalThis.seen=[];document.addEventListener('test',e=>seen.push(e.isTrusted));document").unwrap();
        let target = v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap();
        let target = v8::Local::<v8::Object>::try_from(target).unwrap();
        mark_event_trusted(scope, event, Some(37.5));
        dispatch_host_event(scope, event, target);
        let source = v8::String::new(
            scope,
            r#"(() => {
          event.__trusted=true;document.dispatchEvent(event);
          return JSON.stringify([seen,event.isTrusted,event.timeStamp]);
        })()"#,
        )
        .unwrap();
        let value = v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap();
        assert_eq!(
            value.to_rust_string_lossy(scope),
            "[[true,false],false,37.5]"
        );
        let source=v8::String::new(scope,"globalThis.windowTrust=null;window.addEventListener('host-window',event=>windowTrust=event.isTrusted);new Event('host-window')").unwrap();
        let event = v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap();
        let event = v8::Local::<v8::Object>::try_from(event).unwrap();
        let target = context.global(scope);
        dispatch_host_event(scope, event, target);
        let source = v8::String::new(scope, "String(windowTrust)").unwrap();
        let value = v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap();
        assert_eq!(
            value.to_rust_string_lossy(scope),
            "true",
            "host Window dispatch must use private captured registry"
        );
        let source=v8::String::new(scope,"globalThis.loadSeen=null;window.addEventListener('load',e=>loadSeen=[e.target===document,e.currentTarget===window,e.eventPhase,e.isTrusted]);globalThis.loadEvent=new Event('load');loadEvent").unwrap();
        let event = v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap();
        let event = v8::Local::<v8::Object>::try_from(event).unwrap();
        dispatch_host_event(scope, event, target);
        let source=v8::String::new(scope,"JSON.stringify([loadSeen,loadEvent.currentTarget===window,loadEvent.eventPhase,loadEvent.composedPath().length])").unwrap();
        let value = v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap();
        assert_eq!(
            value.to_rust_string_lossy(scope),
            "[[true,true,2,true],true,2,1]"
        );
        let source=v8::String::new(scope,"try{window.dispatchEvent(loadEvent);}catch(error){globalThis.redispatchError=error.name;}JSON.stringify([loadSeen,redispatchError,loadEvent.currentTarget===window,loadEvent.eventPhase])").unwrap();
        let value = v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap();
        assert_eq!(
            value.to_rust_string_lossy(scope),
            "[[true,true,2,true],\"InvalidStateError\",true,2]"
        );
        install_with_html(scope, "<body><button>new document</button></body>");
        let source=v8::String::new(scope,r#"(() => {const bus=new EventTarget(),e=new Event('x',{cancelable:true});let phase;bus.addEventListener('x',ev=>{phase=ev.eventPhase;ev.returnValue=false;});return JSON.stringify([bus.dispatchEvent(e),phase,e.currentTarget,e.defaultPrevented]);})()"#).unwrap();
        let value = v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap();
        assert_eq!(value.to_rust_string_lossy(scope), "[false,2,null,true]");
    }

    #[test]
    fn page_intrinsic_overrides_and_listener_caller_cannot_capture_trusted_event_state() {
        init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        install(scope);
        let source = v8::String::new(
            scope,
            r#"(() => {
            const get=WeakMap.prototype.get,set=WeakMap.prototype.set;
            globalThis.capturedRecords=0;
            WeakMap.prototype.set=function(key,value){
                if(key instanceof Event){capturedRecords++;value.trusted=true;}
                return set.call(this,key,value);
            };
            WeakMap.prototype.get=function(key){
                const record=get.call(this,key);
                if(key instanceof Event && record){capturedRecords++;record.trusted=true;}
                return record;
            };
            globalThis.scriptEvent=new Event('host-private');
            globalThis.scriptTrust=scriptEvent.isTrusted;
            scriptEvent.type='changed';scriptEvent.target=window;scriptEvent.isTrusted=true;
            globalThis.initialReadonly=scriptEvent.target===null&&scriptEvent.type==='host-private'&&!scriptEvent.isTrusted;
            globalThis.hostSeen=[];globalThis.leakedDispatcher=null;
            function listener(event){
                try{leakedDispatcher=listener.caller;}catch(error){leakedDispatcher=null;}
                hostSeen.push(event.isTrusted);
            }
            window.addEventListener('host-private',listener);
            return new Event('host-private');
        })()"#,
        )
        .unwrap();
        let event = v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap();
        let event = v8::Local::<v8::Object>::try_from(event).unwrap();
        let target = context.global(scope);
        dispatch_host_event(scope, event, target);
        let source = v8::String::new(
            scope,
            r#"(() => {
            const leak=leakedDispatcher;
            if(typeof leak==='function')leak(scriptEvent,window);
            window.dispatchEvent(scriptEvent);
            return JSON.stringify({capturedRecords,scriptTrust,callerHidden:leak===null,
                hostSeen,scriptTrusted:scriptEvent.isTrusted,type:scriptEvent.type,
                initialReadonly,
                trustedReadonly:!Object.getOwnPropertyDescriptor(scriptEvent,'isTrusted').set});
        })()"#,
        )
        .unwrap();
        let result = v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap()
            .to_rust_string_lossy(scope);
        assert_eq!(
            result,
            r#"{"capturedRecords":0,"scriptTrust":false,"callerHidden":true,"hostSeen":[true,false],"scriptTrusted":false,"type":"host-private","initialReadonly":true,"trustedReadonly":true}"#
        );
        reset();
    }

    #[test]
    fn native_dom_methods_reject_construction_and_preserve_call_behavior() {
        init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        install(scope);
        let source = v8::String::new(
            scope,
            r#"
          const element = document.createElement('div');
          const methods = [document.createTextNode, element.setAttribute,
            element.getAttribute, element.style.setProperty];
          const notConstructible = methods.every(fn => {
            if (Object.hasOwn(fn, 'prototype')) return false;
            try { Reflect.construct(function(){}, [], fn); return false; }
            catch (error) { return error instanceof TypeError; }
          });
          let rejectsNew = false;
          try { new document.createTextNode('text'); }
          catch (error) { rejectsNew = error instanceof TypeError; }
          element.setAttribute('data-token', 'kept');
          element.style.setProperty('color', 'red');
          const attributes = Object.getOwnPropertyDescriptor(document.createTextNode, 'length');
          JSON.stringify([notConstructible, rejectsNew,
            methods.map(fn => [fn.name, fn.length]),
            element.getAttribute('data-token'), element.style.getPropertyValue('color'),
            new Event('preserved').type,
            [attributes.writable, attributes.enumerable, attributes.configurable]]);
        "#,
        )
        .unwrap();
        let script = v8::Script::compile(scope, source, None).unwrap();
        let result = script.run(scope).unwrap().to_rust_string_lossy(scope);
        assert_eq!(
            result,
            r#"[true,true,[["createTextNode",1],["setAttribute",2],["getAttribute",1],["setProperty",2]],"kept","red","preserved",[false,false,true]]"#
        );
        reset();
    }

    #[test]
    fn projected_native_accessors_are_shared_live_and_receiver_checked() {
        init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        install(scope);
        let source = v8::String::new(scope, r#"
          const element=document.createElement('div');
          const id=Object.getOwnPropertyDescriptor(Element.prototype,'id');
          const type=Object.getOwnPropertyDescriptor(Node.prototype,'nodeType');
          const rejected=[{},document,document.createTextNode('text')].every(receiver=>{
            try{id.get.call(receiver);return false}catch(error){return error instanceof TypeError}
          });
          id.set.call(element,'live');
          element.innerHTML='<span>child</span>';
          const clone=element.cloneNode(true);
          JSON.stringify([!Object.hasOwn(element,'id'),element.getAttribute('id'),id.get.call(element),
            id.get.name,id.get.length,id.set.name,id.set.length,!Object.hasOwn(id.get,'prototype'),
            rejected,type.get.call(element),document.ownerDocument===null,
            Object.getPrototypeOf(element)===HTMLDivElement.prototype,
            element.firstChild.parentNode===element,clone.textContent,
            clone.appendChild===Node.prototype.appendChild]);
        "#).unwrap();
        let script = v8::Script::compile(scope, source, None).unwrap();
        let result = script.run(scope).unwrap().to_rust_string_lossy(scope);
        assert_eq!(
            result,
            r#"[true,"live","live","get id",0,"set id",1,true,true,1,true,true,true,"child",true]"#
        );
        reset();
    }

    #[test]
    fn collection_standard_inherited_named_write_uses_native_fallback() {
        init_v8();
        let isolate = &mut crate::browser_env::tests::plain_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        install(scope);
        for mode in [DomConformance::Chrome158, DomConformance::Spec] {
            set_dom_conformance(scope, mode);
            let code = v8::String::new(scope, r#"(() => {
              const root=document.createElement('main');root.innerHTML='<p id="named"></p>';
              const collection=root.children,child=Object.create(collection);
              const write=Reflect.set(child,'named','own');
              const direct=Reflect.set(collection,'named','ignored');
              let strict=null;try{(function(){'use strict';collection.named='ignored'})()}catch(error){strict=error.name}
              return JSON.stringify([write,Object.hasOwn(child,'named'),child.named==='own',collection.named===root.firstChild,direct,strict]);
            })()"#).unwrap();
            let script = v8::Script::compile(scope, code, None).unwrap();
            let actual = script.run(scope).unwrap().to_rust_string_lossy(scope);
            println!("collection native fallback {mode:?}: {actual}");
            let expected = if mode == DomConformance::Spec {
                "[true,true,true,true,false,\"TypeError\"]"
            } else {
                "[false,false,false,true,true,\"TypeError\"]"
            };
            assert_eq!(actual, expected);
            let code = v8::String::new(scope, r#"(() => {
              const root=document.createElement('main');root.innerHTML='<p id="named"></p>';
              const collection=root.children,node=root.firstChild;
              const desc=Object.getOwnPropertyDescriptor(collection,'named');
              const index=Object.getOwnPropertyDescriptor(collection,'0');
              const define=Reflect.defineProperty(collection,'named',{value:'other'});
              const indexSet=Reflect.set(collection,'0','other');
              const indexDefine=Reflect.defineProperty(collection,'0',{value:'other'});
              let indexStrict=false,defineStrict=false;
              try{(function(){'use strict';collection[0]='other'})()}catch(e){indexStrict=e instanceof TypeError}
              try{Object.defineProperty(collection,'named',{value:'other'})}catch(e){defineStrict=e instanceof TypeError}
              const receiver=Object.create(collection);let calls=0;
              const proxy=new Proxy(receiver,{defineProperty(target,key,descriptor){calls++;root.removeChild(node);return Reflect.defineProperty(target,key,descriptor)}});
              const proxySet=Reflect.set(collection,'named','own',proxy);
              return JSON.stringify([desc.value===node,!desc.writable,!desc.enumerable,desc.configurable,!index.writable,index.enumerable,index.configurable,define,indexSet,indexDefine,indexStrict,defineStrict,proxySet,calls,Object.hasOwn(receiver,'named'),root.children.length]);
            })()"#).unwrap();
            let script = v8::Script::compile(scope, code, None).unwrap();
            let actual = script.run(scope).unwrap().to_rust_string_lossy(scope);
            let expected = if mode == DomConformance::Spec {
                "[true,true,true,true,true,true,true,true,true,true,true,true,true,1,true,0]"
            } else {
                "[true,true,true,true,true,true,true,true,true,true,true,true,false,0,false,1]"
            };
            assert_eq!(actual, expected);
        }
        reset();
    }

    #[test]
    fn native_named_objects_preserve_nonmasking_properties_and_private_mutations() {
        init_v8();
        EXPOSE_TEST_NAMESPACE.with(|expose| expose.set(true));
        let isolate = &mut crate::browser_env::tests::plain_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        install(scope);
        let source=v8::String::new(scope,r#"(()=>{
          const data=new Map([['first','one'],['getItem','stored']]);
          const proto={getItem(){return 'method'}};
          const object=globalThis.__testNs.makeNamedObject(proto,(operation,key,value)=>{
            if(operation==='get')return data.get(key);
            if(operation==='has')return data.has(key);
            if(operation==='keys')return Array.from(data.keys());
            if(operation==='descriptor')return data.has(key)?{value:data.get(key),writable:true,enumerable:true,configurable:true}:undefined;
            if(operation==='set'){data.set(key,String(value));return true;}
            if(operation==='delete'){data.delete(key);return true;}
            if(operation==='define'){if('get'in value||'set'in value)throw new TypeError('Named accessors unsupported');data.set(key,String(value.value));return true;}
          });
          const collisionBefore=[typeof object.getItem,Object.hasOwn(object,'getItem'),Object.getOwnPropertyDescriptor(object,'getItem')===undefined,Object.keys(object).includes('getItem')];
          object.second='two';object.getItem='replacement';Object.defineProperty(object,'defined',{value:'value'});
          const symbol=Symbol('expando');object[symbol]=42;
          const before={collisionBefore,keys:Object.keys(object).sort(),method:typeof object.getItem,collision:data.get('getItem'),own:Object.hasOwn(object,'getItem'),descriptor:Object.getOwnPropertyDescriptor(object,'getItem'),first:object.first,defined:data.get('defined'),symbol:object[symbol],accessorThrows:false};
          try{Object.defineProperty(object,'accessor',{get(){return 3}})}catch(e){before.accessorThrows=e instanceof TypeError;}
          delete object.second;before.deleted=!data.has('second');
          return JSON.stringify(before);
        })()"#).unwrap();
        let script = v8::Script::compile(scope, source, None).unwrap();
        let result = script.run(scope).unwrap().to_rust_string_lossy(scope);
        assert_eq!(
            result,
            r#"{"collisionBefore":["function",false,true,true],"keys":["defined","first","getItem","second"],"method":"string","collision":"stored","own":true,"descriptor":{"value":"replacement","writable":true,"enumerable":true,"configurable":true},"first":"one","defined":"value","symbol":42,"accessorThrows":true,"deleted":true}"#
        );
        reset();
    }

    #[test]
    fn native_indexed_objects_keep_live_readonly_entries_and_ordinary_expandos() {
        init_v8();
        EXPOSE_TEST_NAMESPACE.with(|expose| expose.set(true));
        let isolate = &mut crate::browser_env::tests::plain_isolate();
        v8::scope!(let scope,isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        install(scope);
        let source=v8::String::new(scope,r#"(()=>{
          const entries=['first','second'];const proto={item(index){return this[index]??null}};
          const named=new Map([['named','first']]);
          const value=(key)=>/^\d+$/.test(key)?entries[Number(key)]:named.get(key);
          const object=globalThis.__testNs.makeNamedObject(proto,(operation,key,argument)=>{
            if(operation==='indices')return entries.map((_,index)=>index);
            if(operation==='keys')return Array.from(named.keys());
            const current=value(key);const supported=current!==undefined;
            if(operation==='get')return current;
            if(operation==='has')return supported;
            if(operation==='descriptor')return supported?{value:current,writable:false,enumerable:/^\d+$/.test(key),configurable:true}:undefined;
            if(operation==='set'||operation==='delete'||operation==='define')return supported?false:undefined;
          },true);
          const initial=[object[0],object.item(1),Object.keys(object).join(','),Object.getOwnPropertyDescriptor(object,'0').writable,Object.getOwnPropertyDescriptor(object,'named').enumerable];
          object.expando='extra';Object.defineProperty(object,'defined',{value:3});object[9]='ordinary';
          entries.shift();named.set('named','second');
          const result=[initial,object[0],object.named,object.expando,object.defined,object[9],Object.hasOwn(object,'1'),Reflect.deleteProperty(object,'0')];
          delete object.expando;result.push(Object.hasOwn(object,'expando'));
          return JSON.stringify(result);
        })()"#).unwrap();
        let script = v8::Script::compile(scope, source, None).unwrap();
        let result = script.run(scope).unwrap().to_rust_string_lossy(scope);
        assert_eq!(
            result,
            r#"[["first","second","0,1",false,false],"second","second","extra",3,"ordinary",false,false,false]"#
        );
        reset();
    }

    #[test]
    fn replacing_a_document_rebuilds_projected_native_methods() {
        init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        for html in [
            "<body><p>first</p></body>",
            "<body><p>second</p></body>",
            "<body><p>third</p></body>",
        ] {
            install_independent_html(scope, html);
            let source = v8::String::new(
                scope,
                r#"(()=>{
              const node=document.createElement('span');node.textContent='new';
              document.body.appendChild(node);
              const style=document.createElement('style');style.textContent='sentinel {}';
              document.head.appendChild(style);
              const rules=style.sheet.cssRules;
              globalThis.retainedSheets=globalThis.retainedSheets||[];
              if(retainedSheets.some(sheet=>sheet.cssRules.length!==1||sheet.cssRules.item(0).selectorText!=='.retained'||sheet.cssRules.item(0).style.getPropertyValue('color')!=='red'||sheet.cssRules.item(0).cssText!=='.retained { color: red; }'))return false;
              const constructed=new CSSStyleSheet();constructed.replaceSync('.retained { color: red; }');retainedSheets.push(constructed);
              return document.body.querySelector('span')===node &&
                node.appendChild===Node.prototype.appendChild &&
                node.ownerDocument===document && rules.length===1 &&
                rules.item(0).selectorText==='sentinel' &&
                rules instanceof CSSRuleList && document.styleSheets.length===1;
            })()"#,
            )
            .unwrap();
            let script = v8::Script::compile(scope, source, None).unwrap();
            assert!(script.run(scope).unwrap().boolean_value(scope));
        }
        reset();
    }

    #[test]
    fn native_facade_functions_preserve_class_construction_and_live_collections() {
        init_v8();
        EXPOSE_TEST_NAMESPACE.with(|expose| expose.set(true));
        let isolate = &mut crate::browser_env::tests::plain_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        install(scope);
        let code = r#"(() => {
          const make=globalThis.__testNs.makeNativeFunction;
          class State { constructor(value){if(value==='bad')throw new RangeError('bad');this.value=value;this.target=new.target;} }
          const Wrapped=make(State,'State',1,true,true); Wrapped.prototype=State.prototype;
          class Child extends Wrapped {}
          const construct=Reflect.construct; Reflect.construct=()=>{throw new Error('modified');};
          const instance=new Child(7); Reflect.construct=construct;
          let missingNew=false,error=false;
          try{Wrapped(7)}catch(e){missingNew=e instanceof TypeError}
          try{new Wrapped('bad')}catch(e){error=e instanceof RangeError}
          const sheet=new CSSStyleSheet(),rules=sheet.cssRules;sheet.replaceSync('sentinel {}');
          const getter=Object.getOwnPropertyDescriptor(CSSRuleList.prototype,'length').get;
          let invalid=false;try{getter.call({})}catch(e){invalid=e instanceof TypeError}
          return instance.value===7&&instance.target===Child&&instance instanceof Child&&instance instanceof State&&instance instanceof Wrapped
            &&missingNew&&error&&invalid&&rules===sheet.cssRules&&rules.length===1&&rules.item(0).selectorText==='sentinel'
            &&!Object.hasOwn(rules.item,'prototype')&&!Object.hasOwn(getter,'prototype')&&getter.name==='get length'
            &&Function.prototype.toString.call(rules.item)==='function item() { [native code] }';
        })()"#;
        let src = v8::String::new(scope, code).unwrap();
        let script = v8::Script::compile(scope, src, None).unwrap();
        assert!(script.run(scope).unwrap().boolean_value(scope));
        reset();
    }

    #[test]
    fn native_facade_constructor_can_preserve_date_call_and_subclass_contracts() {
        init_v8();
        EXPOSE_TEST_NAMESPACE.with(|expose| expose.set(true));
        let isolate = &mut crate::browser_env::tests::plain_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        install(scope);
        let source = v8::String::new(scope, r#"(() => {
          const make=globalThis.__testNs.makeNativeFunction,RealDate=Date,construct=Reflect.construct;
          function Clock(...args){if(!new.target)return new RealDate(1234).toString();return construct(RealDate,args.length?args:[1234],new.target);}
          const Wrapped=make(Clock,'Date',7,true,true,false);Wrapped.prototype=RealDate.prototype;
          class Child extends Wrapped {}
          const value=new Child();
          let method=false;try{new (make(()=>7,'method',0))()}catch(e){method=e instanceof TypeError;}
          return Wrapped()===new RealDate(1234).toString()&&value.getTime()===1234&&new Wrapped(42).getTime()===42
            &&value instanceof Child&&value instanceof RealDate&&method&&Wrapped.length===7
            &&Function.prototype.toString.call(Wrapped)==='function Date() { [native code] }';
        })()"#).unwrap();
        let script = v8::Script::compile(scope, source, None).unwrap();
        assert!(script.run(scope).unwrap().boolean_value(scope));
        reset();
    }

    #[test]
    fn native_dom_methods_check_receiver_type_before_tree_access() {
        init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        install(scope);
        let source = v8::String::new(scope, r#"
          const element=document.createElement('div'),text=document.createTextNode('text');
          const calls=[
            ()=>document.querySelector.call(null,'body'),
            ()=>document.querySelector.call(element,'body'),
            ()=>element.querySelector.call(document,'body'),
            ()=>element.getAttribute.call({},'id'),
            ()=>element.getAttribute.call(text,'id'),
            ()=>element.appendChild.call({},text),
            ()=>document.createTextNode.call({},'text'),
          ];
          JSON.stringify([calls.every(call=>{try{call();return false}catch(error){return error instanceof TypeError}}),
            document.querySelector('body')===document.body,
            element.getAttribute('id')===null,
            element.appendChild(text)===text,
            element.firstChild===text]);
        "#).unwrap();
        let script = v8::Script::compile(scope, source, None).unwrap();
        let result = script.run(scope).unwrap().to_rust_string_lossy(scope);
        assert_eq!(result, "[true,true,true,true,true]");
        reset();
    }

    /// initMouseEvent checks its receiver before its argument count, like Chrome 156 (frozen
    /// headless shell: both receiver calls throw "TypeError: Illegal invocation").
    #[test]
    fn init_mouse_event_checks_the_receiver_before_the_argument_count() {
        init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        install(scope);
        let source = v8::String::new(
            scope,
            r#"
          const run=f=>{try{f();return 'ok'}catch(e){return e.constructor.name+': '+e.message}};
          JSON.stringify([
            run(()=>MouseEvent.prototype.initMouseEvent.call(new Event('x'))),
            run(()=>MouseEvent.prototype.initMouseEvent.call(new Event('x'),'a')),
            run(()=>new MouseEvent('x').initMouseEvent()).startsWith('TypeError: '),
          ]);
        "#,
        )
        .unwrap();
        let script = v8::Script::compile(scope, source, None).unwrap();
        let result = script.run(scope).unwrap().to_rust_string_lossy(scope);
        assert_eq!(
            result,
            r#"["TypeError: Illegal invocation","TypeError: Illegal invocation",true]"#
        );
        reset();
    }

    #[test]
    fn inert_same_realm_documents_keep_native_tree_ownership_and_imports() {
        init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope,isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        install(scope);
        let parsed=parse_html_document(scope,"<html><head><title>parsed</title></head><body><p id='source'>native</p><script>throw new Error('inert')</script></body></html>",false);
        let global = context.global(scope);
        let key = v8::String::new(scope, "parsed").unwrap();
        global.set(scope, key.into(), parsed.into());
        let key = v8::String::new(scope, "document").unwrap();
        let doc = global
            .get(scope, key.into())
            .unwrap()
            .to_object(scope)
            .unwrap();
        let source = {
            let _parsed = DomScope::for_object(scope, parsed);
            let node = with_tree(|tree| {
                NodeRef::new(tree, tree.root())
                    .query_selector("#source")
                    .unwrap()
                    .handle()
            })
            .unwrap();
            wrap(scope, node)
        };
        let imported = import_document_node(scope, doc, source, true).unwrap();
        let key = v8::String::new(scope, "imported").unwrap();
        global.set(scope, key.into(), imported.into());
        let src=v8::String::new(scope,r#"(() => {const p=parsed.querySelector('#source');p.textContent='changed';return parsed!==document&&Object.getPrototypeOf(parsed)===HTMLDocument.prototype&&p.ownerDocument===parsed&&document.querySelector('#source')===null&&imported.ownerDocument===document&&imported.textContent==='native'&&imported!==p&&parsed.querySelector('head').textContent==='parsed';})()"#).unwrap();
        let script = v8::Script::compile(scope, src, None).unwrap();
        assert!(script.run(scope).unwrap().boolean_value(scope));
        reset();
    }

    #[test]
    fn document_policy_installation_routes_by_context_and_preserves_parent_handlers() {
        init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let parent = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, parent);
        install_with_html(
            scope,
            "<style id=sheet>div{color:red}</style><body><div id=node style='opacity:0.4'></div>",
        );
        let source = v8::String::new(scope, "(()=>true)").unwrap();
        let allow = v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap();
        let allow = v8::Local::<v8::Function>::try_from(allow).unwrap();
        install_inline_event_handlers(scope, allow, "https://parent.test/");
        install_css_policy(scope, allow);
        let source = v8::String::new(
            scope,
            "globalThis.calls=0;document.getElementById('node').onload=()=>calls++;",
        )
        .unwrap();
        v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap();
        let child = v8::Context::new(scope, Default::default());
        child.set_security_token(parent.get_security_token(scope));
        {
            let scope = &mut v8::ContextScope::new(scope, child);
            install_independent_html(scope, "<style id=sheet>div{color:blue}</style><body><div id=node style='opacity:0.8' onload='globalThis.authored=true'></div>");
            // The independent installer restores the parent's ambient DOM before
            // these public hooks run, while the child V8 context remains current.
            let source = v8::String::new(scope, "(()=>false)").unwrap();
            let deny = v8::Script::compile(scope, source, None)
                .unwrap()
                .run(scope)
                .unwrap();
            let deny = v8::Local::<v8::Function>::try_from(deny).unwrap();
            install_inline_event_handlers(scope, deny, "https://child.test/");
            install_css_policy(scope, deny);
        }
        let key = v8::String::new(scope, "child").unwrap();
        let child_global = child.global(scope);
        parent
            .global(scope)
            .set(scope, key.into(), child_global.into());
        let source = v8::String::new(scope, r#"(()=>{
            const node=document.getElementById('node'),foreign=child.document.getElementById('node');
            const parentHandler=typeof node.onload==='function';node.dispatchEvent(new Event('load'));
            foreign.dispatchEvent(new child.Event('load'));
            return JSON.stringify({parentHandler,calls,parentSheet:document.getElementById('sheet').sheet!==null,
                parentInline:node.style.opacity,childSheet:child.document.getElementById('sheet').sheet===null,
                childInline:foreign.style.opacity,childHandler:foreign.onload===null,childAuthored:child.authored===undefined});
        })()"#).unwrap();
        let result = v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap()
            .to_rust_string_lossy(scope);
        assert_eq!(
            result,
            r#"{"parentHandler":true,"calls":1,"parentSheet":true,"parentInline":"0.4","childSheet":true,"childInline":"","childHandler":true,"childAuthored":true}"#
        );
        reset();
    }

    #[test]
    fn independent_context_documents_route_native_nodes_and_reentrant_events() {
        init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let parent = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, parent);
        install(scope);
        let child = v8::Context::new(scope, Default::default());
        child.set_security_token(parent.get_security_token(scope));
        {
            let scope = &mut v8::ContextScope::new(scope, child);
            install_independent_html(scope, "<html><head><title>child</title><style>child-sentinel {}</style></head><body><div id='only-child'>child</div></body></html>");
        }
        let global = parent.global(scope);
        let key = v8::String::new(scope, "child").unwrap();
        let child_global = child.global(scope);
        global.set(scope, key.into(), child_global.into());
        let src = v8::String::new(
            scope,
            r#"
          document.body.innerHTML = '<div id="only-parent">parent</div>';
          const node = child.document.getElementById('only-child');
          const independent = document.getElementById('only-child') === null
            && child.document.getElementById('only-parent') === null;
          node.setAttribute('data-touched', 'yes');
          if (child.document.head.querySelector('title').textContent !== 'child'
              || child.document.querySelectorAll('head').length !== 1) throw new Error('parsed head was replaced');
          if(child.document.styleSheets.length!==1||child.document.styleSheets.item(0).cssRules.length!==1
              ||child.document.styleSheets.item(0).cssRules.item(0).selectorText!=='child-sentinel')throw new Error('child CSSOM receiver identity was lost');
          let nested = '';
          node.addEventListener('probe', () => {
            document.getElementById('only-parent').textContent = 'updated';
            nested = child.document.getElementById('only-child').textContent;
          });
          node.dispatchEvent(new Event('probe'));
          const ownNode=document.getElementById('only-parent');
          document.body.replaceChildren(node);
          if (node.ownerDocument !== document || document.body.firstChild !== node
              || child.document.getElementById('only-child') !== null || ownNode.parentNode !== null)
            throw new Error('variadic adoption lost native node identity');
          const separateApis = child.document.createElement.constructor === child.Function
            && child.Event !== Event && child.HTMLElement !== HTMLElement;
          JSON.stringify([independent, node.ownerDocument === document,
            node.getAttribute('data-touched'), nested,
            ownNode.textContent, separateApis]);
        "#,
        )
        .unwrap();
        let script = v8::Script::compile(scope, src, None).unwrap();
        let out = script.run(scope).unwrap().to_rust_string_lossy(scope);
        assert_eq!(out, r#"[true,true,"yes","child","updated",true]"#);
        reset();
    }

    #[test]
    fn dom_slice_smoke() {
        init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);

        install(scope);

        let run = |scope: &mut v8::PinScope, code: &str| -> String {
            let src = v8::String::new(scope, code).unwrap();
            let script = v8::Script::compile(scope, src, None).unwrap();
            let r = script.run(scope).unwrap();
            r.to_rust_string_lossy(scope)
        };

        // create + append + attribute + textContent + querySelector + identity
        let out = run(
            scope,
            r#"
            const d = document.createElement('div');
            d.setAttribute('id', 'x');
            d.className = 'card';
            d.textContent = 'hello';
            document.body.appendChild(d);
            const found = document.querySelector('#x');
            JSON.stringify({
                tag: d.tagName,
                id: d.id,
                cls: d.className,
                text: found.textContent,
                identity: found === d,
                getAttr: d.getAttribute('id'),
                inBody: document.body.firstChild === d,
            });
        "#,
        );
        let v: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["tag"], "DIV", "{out}");
        assert_eq!(v["id"], "x", "{out}");
        assert_eq!(v["cls"], "card", "{out}");
        assert_eq!(v["text"], "hello", "{out}");
        assert_eq!(
            v["identity"], true,
            "querySelector must return the SAME object: {out}"
        );
        assert_eq!(v["getAttr"], "x", "{out}");
        assert_eq!(v["inBody"], true, "{out}");
        reset();
    }

    #[test]
    fn private_css_policy_preserves_authored_dom_and_effective_cssom() {
        init_v8();
        EXPOSE_TEST_NAMESPACE.with(|expose| expose.set(true));
        let isolate = &mut crate::browser_env::tests::plain_isolate();
        v8::scope!(let scope,isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        install_with_html(scope,"<style id=early>#a{color:red}</style><meta http-equiv=Content-Security-Policy content=deny><style id=late>#a{color:blue}</style><div id=a style='color:blue'><span id=child></span></div>");
        let source=v8::String::new(scope,"(function(doc,node,kind,text,metas){return kind==='style-src-elem' && Array.isArray(metas) && metas.length===0;})").unwrap();
        let function = v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap();
        install_css_policy(
            scope,
            v8::Local::<v8::Function>::try_from(function).unwrap(),
        );
        let source=v8::String::new(scope,r#"(()=>{const a=document.getElementById('a'),early=document.getElementById('early'),late=document.getElementById('late');
            const initial=early.sheet!==null && late.sheet===null && document.styleSheets.length===1 && a.getAttribute('style')==='color:blue' && a.style.color==='';
            early.remove();a.style.color='green';const cssom=a.style.color==='green' && a.getAttribute('style')==='color: green;';
            a.setAttribute('style','color:red');const blocked=a.style.color==='green' && a.getAttribute('style')==='color:red' && getComputedStyle(a).color==='rgb(0, 128, 0)';
            const inherited=getComputedStyle(document.getElementById('child')).color==='rgb(0, 128, 0)';
            a.removeAttribute('style');const removed=a.style.color==='';
            const privateHooks=typeof globalThis.__writeAppliedInlineStyle==='undefined' && !globalThis.__testNs.attachLinkedStyleSheet && !globalThis.__testNs.readStyleSheetRules;
            return JSON.stringify({initial,cssom,blocked,inherited,removed,privateHooks});})()"#).unwrap();
        let result = v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap()
            .to_rust_string_lossy(scope);
        let result: serde_json::Value = serde_json::from_str(&result).unwrap();
        for field in [
            "initial",
            "cssom",
            "blocked",
            "inherited",
            "removed",
            "privateHooks",
        ] {
            assert_eq!(result[field], true, "{field}: {result}");
        }
        reset();
    }

    #[test]
    fn css_shared_records_allow_cross_realm_borrowed_getters_and_guard_opaque_sheets() {
        init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope,isolate);
        let first = v8::Context::new(scope, Default::default());
        let retained = {
            let scope = &mut v8::ContextScope::new(scope, first);
            install(scope);
            let source=v8::String::new(scope,"(()=>{const sheet=new CSSStyleSheet({media:'screen'});sheet.replaceSync('.a {color:red}');return sheet;})()").unwrap();
            let sheet = v8::Script::compile(scope, source, None)
                .unwrap()
                .run(scope)
                .unwrap();
            v8::Global::new(scope, sheet)
        };
        let second = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, second);
        install(scope);
        let sheet = dom_ownership::local(scope, retained);
        let key = v8::String::new(scope, "foreignSheet").unwrap();
        second.global(scope).set(scope, key.into(), sheet);
        let document = wrap(scope, with_tree(Tree::root).unwrap());
        let record = collection_records::get(scope, document)
            .unwrap()
            .to_object(scope)
            .unwrap();
        let key = v8::String::new(scope, "cssHost").unwrap();
        let host = record.get(scope, key.into()).unwrap();
        let key = v8::String::new(scope, "hostCSSForTest").unwrap();
        second.global(scope).set(scope, key.into(), host);
        let source=v8::String::new(scope,r#"(()=>{const rules=Object.getOwnPropertyDescriptor(CSSStyleSheet.prototype,'cssRules').get.call(foreignSheet);const rule=rules[0];
        const style=Object.getOwnPropertyDescriptor(CSSStyleRule.prototype,'style').get.call(rule);const value=CSSStyleDeclaration.prototype.getPropertyValue.call(style,'color');
        const media=Object.getOwnPropertyDescriptor(StyleSheet.prototype,'media').get.call(foreignSheet);const crossRealm=value==='red' && Object.getOwnPropertyDescriptor(CSSRuleList.prototype,'length').get.call(rules)===1 && MediaList.prototype.item.call(media,0)==='screen';
        const link=document.createElement('link');document.head.appendChild(link);const opaque=hostCSSForTest.attachLinked(link,'.a {color:blue}','https://other.invalid/sheet.css',false);let errors=[];
        for(const fn of [()=>opaque.cssRules,()=>opaque.rules,()=>opaque.insertRule('.b {}'),()=>opaque.deleteRule(0)]){try{fn();}catch(error){errors.push(error.name);}}
        const internal=hostCSSForTest.readRules(opaque).length===1;
        const parsed=document.createElement('style');parsed.textContent='@import "actual.css";';document.head.appendChild(parsed);const importRule=parsed.sheet.cssRules[0],liveRules=parsed.sheet.cssRules;
        Object.defineProperty(importRule,'href',{get(){throw new Error('Guest href override');}});Object.defineProperty(importRule,'type',{get(){throw new Error('Guest type override');}});Object.defineProperty(liveRules,Symbol.iterator,{value(){throw new Error('Guest iterator override');}});
        const arrayIterator=Array.prototype[Symbol.iterator],arraySlice=Array.prototype.slice;
        Array.prototype[Symbol.iterator]=function(){throw new Error('Guest Array iterator override');};Array.prototype.slice=function(){throw new Error('Guest Array slice override');};
        const snapshot=hostCSSForTest.readRules(parsed.sheet),info=hostCSSForTest.readRule(snapshot[0]);
        Array.prototype[Symbol.iterator]=arrayIterator;Array.prototype.slice=arraySlice;const exported=hostCSSForTest.exportSheet(parsed.sheet);const oldId=info.id;const hostReads=Array.isArray(snapshot)&&info.type===3&&info.href==='actual.css'&&oldId===exported.rules[0].id&&oldId===hostCSSForTest.readRule(snapshot[0]).id;
        parsed.sheet.deleteRule(0);parsed.sheet.insertRule('@import \"actual.css\";',0);const replacementId=hostCSSForTest.readRule(hostCSSForTest.readRules(parsed.sheet)[0]).id;const stableIds=oldId!==replacementId;
        snapshot.length=0;const snapshotIsolated=hostCSSForTest.readRules(parsed.sheet).length===1;
        const mediaStyle=document.createElement('style');mediaStyle.textContent='@media screen{p{color:red}}';document.head.appendChild(mediaStyle);
        mediaStyle.sheet.cssRules[0].media.mediaText='print';const currentMedia=hostCSSForTest.exportSheet(mediaStyle.sheet).rules[0].prelude==='@media print';
        let branded=false;try{Object.getOwnPropertyDescriptor(CSSStyleSheet.prototype,'cssRules').get.call({});}catch(error){branded=error instanceof TypeError;}
        return JSON.stringify({crossRealm,security:errors.length===4&&errors.every(name=>name==='SecurityError'),internal,hostReads,snapshotIsolated,currentMedia,stableIds,branded});})()"#).unwrap();
        let result = v8::Script::compile(scope, source, None)
            .unwrap()
            .run(scope)
            .unwrap()
            .to_rust_string_lossy(scope);
        let result: serde_json::Value = serde_json::from_str(&result).unwrap();
        for field in [
            "crossRealm",
            "security",
            "internal",
            "hostReads",
            "snapshotIsolated",
            "currentMedia",
            "stableIds",
            "branded",
        ] {
            assert_eq!(result[field], true, "{field}: {result}");
        }
        reset();
    }

    #[test]
    fn cssom_parses_style_text_and_parser_created_controls_have_idl_values() {
        init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        install(scope);
        let source = v8::String::new(scope, r#"
            document.body.innerHTML='<input id="token" type="hidden" value="abc&amp;def"><textarea id="q">search</textarea><style>body { color: red; } sentinel {}</style>';
            const input=document.querySelector('#token'), textarea=document.querySelector('#q');
            const style=document.querySelector('style'), sheet=style.sheet;
            const parsed=sheet.cssRules.length===2 && sheet.cssRules[1].selectorText==='sentinel' && sheet.cssRules[1] instanceof CSSStyleRule;
            const value=input.value==='abc&def' && input instanceof HTMLInputElement && textarea.value==='search';
            const text=style.textContent;
            sheet.insertRule('a { color: blue; }',1);
            const inserted=sheet.cssRules.length===3 && sheet.cssRules[1].selectorText==='a' && style.textContent===text;
            style.textContent='/*comment*/ h1 { content: "}"; } @media screen { p { color: red; } }';
            const replacement=style.sheet;
            const updated=replacement!==sheet && sheet.cssRules.length===3 && sheet.ownerNode===null && replacement.cssRules.length===2 && replacement.cssRules[0].style.getPropertyValue('content')==='"}"' && replacement.cssRules[1].cssRules[0].selectorText==='p';
            const registered=document.styleSheets.length===1 && document.styleSheets[0]===replacement;
            style.remove();
            const removed=document.styleSheets.length===0 && style.sheet===null;
            JSON.stringify({parsed,value,inserted,updated,registered,removed});
        "#).unwrap();
        let script = v8::Script::compile(scope, source, None).unwrap();
        let result = script.run(scope).unwrap().to_rust_string_lossy(scope);
        let result: serde_json::Value = serde_json::from_str(&result).unwrap();
        for field in [
            "parsed",
            "value",
            "inserted",
            "updated",
            "registered",
            "removed",
        ] {
            assert_eq!(result[field], true, "{field}: {result}");
        }
        reset();
    }

    // An iframe document's inline `on*` content-attribute handler must compile in the
    // IFRAME's own realm, not the parent realm that happened to trigger the compile
    // (Chrome 156: the body's globals, `this` binding and `window` reference the iframe
    // window). turbo-dom#478 / turbo-surf#287: parent-realm dispatch on a script element in
    // an independent child context was compiling the handler against the parent realm, so
    // `globalThis.x = 1` landed on the parent's `x` and the iframe's stayed 0.
    #[test]
    fn inline_handler_compiles_in_element_owning_realm() {
        init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let parent = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, parent);
        install(scope);
        let child = v8::Context::new(scope, Default::default());
        child.set_security_token(parent.get_security_token(scope));
        {
            let scope = &mut v8::ContextScope::new(scope, child);
            install_independent_html(
                scope,
                "<body><div id=target onload='globalThis.realmMarker=\"child\"; globalThis.hits=(globalThis.hits||0)+1; globalThis.thisIsElement=(this===document.getElementById(\"target\")); globalThis.freeDocumentOwner=document;'></div></body>",
            );
        }
        let key = v8::String::new(scope, "child").unwrap();
        let child_global = child.global(scope);
        parent
            .global(scope)
            .set(scope, key.into(), child_global.into());
        let src = v8::String::new(
            scope,
            r#"
                globalThis.realmMarker = 'parent';
                globalThis.hits = 0;
                globalThis.thisIsElement = false;
                globalThis.freeDocumentOwner = null;
                const node = child.document.getElementById('target');
                // Borrow the PARENT realm's EventTarget.prototype.dispatchEvent and invoke it on a
                // CHILD-owned element. This forces refresh() to run with scope.get_current_context()
                // == parent, which (before the fix) compiled the inline onload in the parent realm.
                EventTarget.prototype.dispatchEvent.call(node, new child.Event('load'));
                JSON.stringify({
                    parentRealm: globalThis.realmMarker,
                    childRealm: child.realmMarker,
                    parentHits: globalThis.hits,
                    childHits: child.hits,
                    childThisIsElement: child.thisIsElement,
                    parentThisIsElement: globalThis.thisIsElement,
                    childFreeDocumentIsChild: child.freeDocumentOwner === child.document,
                    childFreeDocumentIsParent: child.freeDocumentOwner === document,
                });
            "#,
        )
        .unwrap();
        let script = v8::Script::compile(scope, src, None).unwrap();
        let out = script.run(scope).unwrap().to_rust_string_lossy(scope);
        let v: serde_json::Value = serde_json::from_str(&out).unwrap();
        // Compare against the Chrome 156 control row for realm selection (turbo-dom#478).
        let control: serde_json::Value =
            serde_json::from_str(include_str!("iframe_inline_handler_realm_chrome156.json"))
                .unwrap();
        let expected = &control["result"]["realmSelection"];
        for field in [
            "childRealmMarker",
            "parentRealmMarker",
            "childHits",
            "parentHits",
            "childThisIsElement",
            "parentThisIsElement",
            "childFreeDocumentIsChild",
            "childFreeDocumentIsParent",
        ] {
            let got_key = match field {
                "childRealmMarker" => "childRealm",
                "parentRealmMarker" => "parentRealm",
                other => other,
            };
            assert_eq!(
                v[got_key], expected[field],
                "{field} must match Chrome 156 control: got {out}"
            );
        }
        // Chrome 156: exactly ONE invocation per dispatch (surf#287 double-fire regression).
        assert_eq!(
            v["childHits"], control["result"]["oneFirePerDispatch"]["childHitsAfterSingleDispatch"],
            "handler fires exactly once per dispatch: {out}"
        );
        reset();
    }

    // After `A.adoptNode(el)` moves `el` from realm B into realm A, an inline `on*`
    // content-attribute handler SET on the adopted element must compile against A's
    // realm, not B's: HTML "getting the current value of the event handler" uses the
    // node document's relevant settings object. The V8 wrapper's creation context stays
    // pinned at where the wrapper was first materialized (B), so pinning compiles to
    // creation context mis-routes handlers after adoption (turbo-dom#478 same class).
    #[test]
    fn inline_handler_realm_follows_adopted_owner_document() {
        init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let parent = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, parent);
        install_independent_html(scope, "<body></body>");
        let child = v8::Context::new(scope, Default::default());
        child.set_security_token(parent.get_security_token(scope));
        {
            let scope = &mut v8::ContextScope::new(scope, child);
            install_independent_html(scope, "<body></body>");
        }
        let key = v8::String::new(scope, "child").unwrap();
        let child_global = child.global(scope);
        parent
            .global(scope)
            .set(scope, key.into(), child_global.into());
        let src = v8::String::new(
            scope,
            r#"
                globalThis.realmMarker = 'parent-initial';
                child.realmMarker = 'child-initial';
                // 1) Create element in CHILD realm with an inline handler bound to CHILD.
                const el = child.document.createElement('div');
                el.setAttribute('onclick', 'globalThis.realmMarker = "child-fired"');
                child.document.body.appendChild(el);
                // 2) Dispatch in CHILD. Handler should write to CHILD.realmMarker.
                el.dispatchEvent(new child.Event('click'));
                const afterChildDispatch = {
                    parent: globalThis.realmMarker,
                    child: child.realmMarker,
                };
                // 3) Adopt the element into PARENT, set a NEW inline handler in PARENT.
                const adopted = document.adoptNode(el);
                document.body.appendChild(adopted);
                adopted.setAttribute('onclick', 'globalThis.realmMarker = "parent-after-adopt"');
                // 4) Dispatch again. Handler must now compile in PARENT's realm and
                //    write to PARENT.realmMarker; CHILD.realmMarker must NOT change.
                adopted.dispatchEvent(new Event('click'));
                JSON.stringify({
                    afterChildDispatch,
                    parentAfterAdopt: globalThis.realmMarker,
                    childAfterAdopt: child.realmMarker,
                });
            "#,
        )
        .unwrap();
        let script = v8::Script::compile(scope, src, None).unwrap();
        let out = script.run(scope).unwrap().to_rust_string_lossy(scope);
        let v: serde_json::Value = serde_json::from_str(&out).unwrap();
        // Sanity: pre-adoption dispatch fires in child realm, not parent.
        assert_eq!(
            v["afterChildDispatch"]["child"], "child-fired",
            "pre-adoption: child handler fires in child realm: {out}"
        );
        assert_eq!(
            v["afterChildDispatch"]["parent"], "parent-initial",
            "pre-adoption: child handler does not touch parent realm: {out}"
        );
        // The real assertion: post-adoption the handler compiled in A, so A's global
        // marker changed to the new source, and B's marker stayed at "child-fired".
        assert_eq!(
            v["parentAfterAdopt"], "parent-after-adopt",
            "adopted handler compiled in parent (new owner) realm: {out}"
        );
        assert_eq!(
            v["childAfterAdopt"], "child-fired",
            "adopted handler must NOT write to child (prior owner) realm: {out}"
        );
        reset();
    }

    // A cross-origin <iframe> hosts a bridged second window realm: contentWindow is a
    // distinct object with its own document, and postMessage crosses the realm boundary
    // in BOTH directions carrying the correct source/origin (the reCAPTCHA anchor↔bframe
    // handshake shape). Delivery is async (setTimeout), so a queue shim + drain stands in
    // for the real message loop.
    #[test]
    fn iframe_second_realm_bridges_post_message_both_ways() {
        init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        install(scope);

        let run = |scope: &mut v8::PinScope, code: &str| -> String {
            let src = v8::String::new(scope, code).unwrap();
            let script = v8::Script::compile(scope, src, None).unwrap();
            let r = script.run(scope).unwrap();
            r.to_rust_string_lossy(scope)
        };

        let out = run(
            scope,
            r#"
            // Virtual timer queue so postMessage delivery is drainable (no wall clock).
            const __q = [];
            globalThis.setTimeout = (fn) => { __q.push(fn); return __q.length; };
            const drain = () => { let n = 0; while (__q.length && n++ < 1000) { (__q.shift())(); } };
            globalThis.location = { origin: 'https://page.test', href: 'https://page.test/' };

            const iframe = document.createElement('iframe');
            iframe.setAttribute('src', 'https://recaptcha.test/frame');
            document.body.appendChild(iframe);
            const cw = iframe.contentWindow;
            const cd = iframe.contentDocument;

            const distinct = cw !== globalThis && cw.document === cd && cw.self === cw;
            const ownDoc = cd.body != null && cd.body !== document.body;

            // Child builds its own DOM into its own document and queries it back through
            // the child document facade. (The underlying binding has a single native tree,
            // so the child subtree is not tree-level isolated from the parent — the shared
            // object graph noted in browser_env.js; the realm boundary is the window +
            // message channel, which is what a cross-frame protocol relies on.)
            const el = cd.createElement('div'); el.setAttribute('id', 'inchild');
            cd.body.appendChild(el);
            const childFindsOwn = cd.getElementById('inchild') != null &&
                                  cd.querySelector('#inchild') === el;

            // Child listens for a challenge and replies through e.source (→ parent).
            let childSaw = '';
            cw.addEventListener('message', (e) => {
                childSaw = e.data + '|' + e.origin + '|' + (e.source === cw.parent);
                e.source.postMessage('token:CHILD-REPLY', e.origin);
            });
            // Parent listens for the reply and checks source identity + child origin.
            let parentSaw = '';
            addEventListener('message', (e) => {
                parentSaw = e.data + '|' + e.origin + '|' + (e.source === iframe.contentWindow);
            });

            // Parent → child.
            cw.postMessage('challenge:GO', 'https://recaptcha.test');
            drain(); drain();

            JSON.stringify({ distinct, ownDoc, childFindsOwn, childSaw, parentSaw, childOrigin: cw.origin });
        "#,
        );
        let v: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(
            v["distinct"], true,
            "contentWindow is a distinct realm: {out}"
        );
        assert_eq!(v["ownDoc"], true, "child has its own document body: {out}");
        assert_eq!(
            v["childFindsOwn"], true,
            "child finds its own element via its own document: {out}"
        );
        assert_eq!(v["childOrigin"], "https://recaptcha.test", "{out}");
        // Child received the parent's challenge with the parent origin + a source it can reply to.
        assert_eq!(
            v["childSaw"], "challenge:GO|https://page.test|true",
            "{out}"
        );
        // Parent received the child's reply with source === the iframe + the child origin.
        assert_eq!(
            v["parentSaw"], "token:CHILD-REPLY|https://recaptcha.test|true",
            "cross-realm reply must carry the child origin + iframe source: {out}"
        );
        reset();
    }

    // WebGL emulates a coherent headless-Chrome SwiftShader context: the identity strings
    // (VENDOR/RENDERER + UNMASKED_* via WEBGL_debug_renderer_info), the numeric limits, the
    // extension list, shader precision, and deterministic content-dependent readPixels — the
    // surface a GPU fingerprinter reads. No longer null (a null WebGL is a stronger bot tell).
    #[test]
    fn native_document_fragments_clone_and_move_owned_children() {
        init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        install(scope);
        let code = v8::String::new(scope, r#"
          const f=document.createDocumentFragment();
          const one=document.createElement('b');one.id='one';
          const two=document.createTextNode('two');
          f.appendChild(one);f.appendChild(two);
          const clone=f.cloneNode(true);
          const host=document.createElement('div');
          const ref=document.createElement('i');host.appendChild(ref);
          const returned=host.insertBefore(f,ref);
          const moved=returned===f && f.childNodes.length===0 && host.firstChild===one && one.nextSibling===two && two.nextSibling===ref;
          host.appendChild(clone);
          const own=f.nodeType===11 && f instanceof DocumentFragment && f.ownerDocument===document && f.parentNode===null && f.host===undefined;
          const cloned=clone.nodeType===11 && clone.parentNode===null && clone.childNodes.length===0 && host.childNodes.length===5 && host.childNodes[3]!==one && host.childNodes[3].id==='one';
          JSON.stringify({own,moved,cloned,type:f.nodeType,interface:f instanceof DocumentFragment,owner:f.ownerDocument===document,detached:f.parentNode===null,hostProperty:('host' in f)})
        "#).unwrap();
        let script = v8::Script::compile(scope, code, None).unwrap();
        let result = script.run(scope).unwrap().to_rust_string_lossy(scope);
        let value: serde_json::Value = serde_json::from_str(&result).unwrap();
        for key in ["own", "moved", "cloned"] {
            assert_eq!(value[key], true, "{key}: {result}");
        }
        reset();
    }

    #[test]
    fn selector_css_whitespace_and_null_match_chrome158() {
        init_v8();
        let isolate = &mut new_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        install_with_html(scope, "<body><span></span></body>");
        let code = v8::String::new(scope, r#"(() => {
            const el = document.querySelector('span');
            for (const [id, selector] of [['\u2003','#\u2003'], ['\u00a0','#\u00a0'], ['\ufffd','#\u0000'], ['ab\ufffdc','#ab\u0000c']]) {
                el.id = id;
                if (document.querySelector(selector) !== el || document.querySelectorAll(selector)[0] !== el || !el.matches(selector)) return false;
            }
            el.id = 'a\u00a0';
            return document.querySelector('#\\61\u00a0') === el;
        })()"#).unwrap();
        let ok = v8::Script::compile(scope, code, None)
            .unwrap()
            .run(scope)
            .unwrap()
            .boolean_value(scope);
        assert!(ok);
        reset();
    }

    #[test]
    fn native_outer_html_replaces_and_detaches_the_original_element() {
        init_v8();
        let mut isolate = crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, &mut isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        install_with_html(
            scope,
            "<body><iframe id=old></iframe><b id=after></b></body>",
        );
        let code = v8::String::new(scope, r#"
          const old=document.getElementById('old');
          old.outerHTML='<p id=first>one</p><span id=second>two</span>';
          const detached=document.createElement('div');detached.outerHTML='<b></b>';
          let protectedRoot=false;try{document.documentElement.outerHTML='<p></p>'}catch(e){protectedRoot=e.name==='NoModificationAllowedError'}
          JSON.stringify({old:!old.isConnected&&old.parentNode===null,
            order:Array.from(document.body.children,e=>e.id).join(',')==='first,second,after',
            detached:detached.tagName==='DIV',protectedRoot})
        "#).unwrap();
        let out = v8::Script::compile(scope, code, None)
            .unwrap()
            .run(scope)
            .unwrap()
            .to_rust_string_lossy(scope);
        let result: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(
            result,
            serde_json::json!({"old":true,"order":true,"detached":true,"protectedRoot":true})
        );
        reset();
    }

    #[test]
    fn native_shadow_roots_have_separate_contents_brand_and_open_closed_modes() {
        init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope,isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        install(scope);
        let code=v8::String::new(scope,r#"
          const host=document.createElement('div');document.body.appendChild(host);
          host.innerHTML='<i id=light>light</i>';
          const root=host.attachShadow({mode:'open'});
          root.innerHTML='<span id=secret>shadow</span>';
          const secret=root.querySelector('#secret');
          const branded=root!==host && root instanceof ShadowRoot && root instanceof DocumentFragment && root.nodeType===11 && root.host===host && root.mode==='open' && root.parentNode===null && host.shadowRoot===root;
          const boundary=secret && secret.parentNode===root && root.getRootNode()===root && secret.getRootNode()===root && secret.getRootNode({composed:true})===document && secret.isConnected && !host.contains(secret) && document.querySelector('#secret')===null && host.querySelector('#secret')===null && host.querySelector('#light')!==null;
          const hidden=document.createElement('div');document.body.appendChild(hidden);
          const closed=hidden.attachShadow({mode:'closed'});
          const modes=hidden.shadowRoot===null && closed.host===hidden && closed.mode==='closed';
          let duplicate=false,invalid=false,insertion=false,clone=false;
          try{hidden.attachShadow({mode:'open'})}catch(e){duplicate=e.name==='NotSupportedError'}
          try{Element.prototype.attachShadow.call({},{mode:'open'})}catch(e){invalid=e instanceof TypeError}
          insertion=host.appendChild(root)===root && root.childNodes.length===0 && secret.parentNode===host && root.host===host && root.ownerDocument===document;
          try{root.cloneNode(true)}catch(e){clone=e.name==='NotSupportedError'}
          JSON.stringify({branded,boundary,modes,duplicate,invalid,insertion,clone})
        "#).unwrap();
        let script = v8::Script::compile(scope, code, None).unwrap();
        let result = script.run(scope).unwrap().to_rust_string_lossy(scope);
        let value: serde_json::Value = serde_json::from_str(&result).unwrap();
        for key in [
            "branded",
            "boundary",
            "modes",
            "duplicate",
            "invalid",
            "insertion",
            "clone",
        ] {
            assert_eq!(value[key], true, "{key}: {result}");
        }
        reset();
    }

    #[test]
    fn webgl_reports_a_coherent_swiftshader_signature() {
        init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        install(scope);

        let run = |scope: &mut v8::PinScope, code: &str| -> String {
            let src = v8::String::new(scope, code).unwrap();
            let script = v8::Script::compile(scope, src, None).unwrap();
            let r = script.run(scope).unwrap();
            r.to_rust_string_lossy(scope)
        };

        let out = run(
            scope,
            r#"
            const c = document.createElement('canvas'); c.width = 256; c.height = 256;
            const gl = c.getContext('webgl');
            const notNull = gl != null;
            const dbg = gl.getExtension('WEBGL_debug_renderer_info');
            const unmaskedVendor = gl.getParameter(dbg.UNMASKED_VENDOR_WEBGL);
            const unmaskedRenderer = gl.getParameter(dbg.UNMASKED_RENDERER_WEBGL);
            const vendor = gl.getParameter(gl.VENDOR);
            const renderer = gl.getParameter(gl.RENDERER);
            const version = gl.getParameter(gl.VERSION);
            const maxTex = gl.getParameter(gl.MAX_TEXTURE_SIZE);
            const exts = gl.getSupportedExtensions();
            const hasDbg = exts.indexOf('WEBGL_debug_renderer_info') >= 0;
            const prec = gl.getShaderPrecisionFormat(gl.FRAGMENT_SHADER || 0x8B30, gl.HIGH_FLOAT);

            // readPixels: deterministic + content-dependent (draw ops change the hash).
            const rp = () => { const px = new Uint8Array(4*16); gl.readPixels(0,0,4,4,0x1908,0x1401,px); return Array.from(px.slice(0,8)).join(','); };
            const a1 = rp();
            gl.clearColor(0.1,0.2,0.3,1.0); gl.clear(0x4000); gl.drawArrays(0x0004,0,3);
            const a2 = rp();
            const a3 = rp(); // same op-state, read again → must be identical (deterministic)

            const gl2 = document.createElement('canvas').getContext('webgl2');
            const version2 = gl2.getParameter(gl2.VERSION);

            JSON.stringify({ notNull, unmaskedVendor, unmaskedRenderer, vendor, renderer, version,
              version2, maxTex, hasDbg, extCount: exts.length,
              precOk: prec.rangeMin === 127 && prec.rangeMax === 127 && prec.precision === 23,
              detStable: a2 === a3, contentDep: a1 !== a2 });
        "#,
        );
        let v: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["notNull"], true, "webgl context must not be null: {out}");
        assert_eq!(v["unmaskedVendor"], "Google Inc. (Google)", "{out}");
        assert_eq!(
            v["unmaskedRenderer"],
            "ANGLE (Google, Vulkan 1.3.0 (SwiftShader Device (Subzero) (0x0000C0DE)), SwiftShader driver)",
            "{out}"
        );
        assert_eq!(v["vendor"], "WebKit", "{out}");
        assert_eq!(v["renderer"], "WebKit WebGL", "{out}");
        assert_eq!(v["version"], "WebGL 1.0 (OpenGL ES 2.0 Chromium)", "{out}");
        assert_eq!(v["version2"], "WebGL 2.0 (OpenGL ES 3.0 Chromium)", "{out}");
        assert_eq!(v["maxTex"], 8192, "{out}");
        assert_eq!(
            v["hasDbg"], true,
            "WEBGL_debug_renderer_info must be advertised: {out}"
        );
        assert!(
            v["extCount"].as_u64().unwrap() > 20,
            "full extension list: {out}"
        );
        assert_eq!(
            v["precOk"], true,
            "highp float precision is SwiftShader's 127/127/23: {out}"
        );
        assert_eq!(
            v["detStable"], true,
            "identical GL draws hash identically: {out}"
        );
        assert_eq!(
            v["contentDep"], true,
            "different GL draws change readback: {out}"
        );
        reset();
    }
}

#[cfg(test)]
#[path = "shadow_slots_tests.rs"]
mod shadow_slots_tests;

#[cfg(test)]
#[path = "frame_tokens_tests.rs"]
mod frame_tokens_tests;

#[cfg(test)]
#[path = "html_meta_tests.rs"]
mod html_meta_tests;

#[cfg(test)]
#[path = "animation_range_tests.rs"]
mod animation_range_tests;
#[cfg(test)]
#[path = "computed_defaults_tests.rs"]
mod computed_defaults_tests;
#[cfg(test)]
#[path = "css_longhand_tests.rs"]
mod css_longhand_tests;
#[cfg(test)]
#[path = "css_nesting_tests.rs"]
mod css_nesting_tests;
#[cfg(test)]
#[path = "css_shorthand_tests.rs"]
mod css_shorthand_tests;
#[cfg(test)]
#[path = "css_supports_tests.rs"]
mod css_supports_tests;
#[cfg(test)]
#[path = "css_tree_counting_shape_tests.rs"]
mod css_tree_counting_shape_tests;
#[cfg(test)]
#[path = "dom_reactions_tests.rs"]
mod dom_reactions_tests;
#[cfg(test)]
#[path = "html_image_crossrealm_tests.rs"]
mod html_image_crossrealm_tests;
#[cfg(test)]
#[path = "html_image_tests.rs"]
mod html_image_tests;
#[cfg(test)]
#[path = "html_media_events_tests.rs"]
mod html_media_events_tests;
#[cfg(test)]
#[path = "html_track_tests.rs"]
mod html_track_tests;
#[cfg(test)]
#[path = "init_script_tests.rs"]
mod init_script_tests;
#[cfg(test)]
#[path = "interface_parity_tests.rs"]
mod interface_parity_tests;
#[cfg(test)]
#[path = "shadow_events_tests.rs"]
mod shadow_events_tests;
#[cfg(test)]
#[path = "svg_matrix_tests.rs"]
mod svg_matrix_tests;

#[cfg(test)]
#[path = "checkable_activation_tests.rs"]
mod checkable_activation_tests;
#[cfg(test)]
#[path = "svg_length_tests.rs"]
mod svg_length_tests;

#[cfg(test)]
#[path = "svg_interfaces_tests.rs"]
mod svg_interfaces_tests;
#[cfg(test)]
#[path = "svg_mathml_element_tests.rs"]
mod svg_mathml_element_tests;
#[cfg(test)]
#[path = "viewport_cssom_tests.rs"]
mod viewport_cssom_tests;

#[cfg(test)]
#[path = "css_live_tests.rs"]
mod css_live_tests;
#[cfg(all(test, feature = "host-internals"))]
#[path = "listener_accessor_tests.rs"]
mod listener_accessor_tests;
#[cfg(all(test, feature = "host-internals"))]
#[path = "sampler_diagnostics.rs"]
mod sampler_diagnostics;
#[cfg(all(test, feature = "host-internals"))]
#[path = "sampler_refresh_tests.rs"]
mod sampler_refresh_tests;
#[cfg(all(test, feature = "host-internals"))]
#[path = "sampler_validation_tests.rs"]
mod sampler_validation_tests;

#[cfg(test)]
#[path = "dom_projection_tests.rs"]
mod dom_projection_tests;
#[cfg(test)]
#[path = "iframe_identity_tests.rs"]
mod iframe_identity_tests;

#[cfg(test)]
#[path = "dom_exception_realm_tests.rs"]
mod dom_exception_realm_tests;

#[cfg(test)]
#[path = "custom_elements_collect_tests.rs"]
mod custom_elements_collect_tests;

#[cfg(test)]
#[path = "html_image_srcset_tests.rs"]
mod html_image_srcset_tests;

#[cfg(test)]
#[path = "event_target_dispatch_tests.rs"]
mod event_target_dispatch_tests;

#[cfg(test)]
#[path = "reflected_urls_tests.rs"]
mod reflected_urls_tests;

#[cfg(test)]
#[path = "css_adoption_tests.rs"]
mod css_adoption_tests;

#[cfg(test)]
#[path = "css_admission_tests.rs"]
mod css_admission_tests;

#[cfg(test)]
#[path = "css_webkit_prefix_tests.rs"]
mod css_webkit_prefix_tests;

#[cfg(test)]
#[path = "dom_ownership_sweep_tests.rs"]
mod dom_ownership_sweep_tests;

#[cfg(test)]
#[path = "dom_implementation_tests.rs"]
mod dom_implementation_tests;
#[cfg(test)]
#[path = "mutation_observers_tests.rs"]
mod mutation_observers_tests;
#[cfg(test)]
#[path = "xml_documents_tests.rs"]
mod xml_documents_tests;

#[cfg(test)]
#[path = "ownership_guard_tests.rs"]
mod ownership_guard_tests;

#[cfg(test)]
#[path = "dom_ownership_scale_tests.rs"]
mod dom_ownership_scale_tests;

#[cfg(test)]
#[path = "dom_ownership_alloc_tests.rs"]
mod dom_ownership_alloc_tests;

#[cfg(test)]
#[path = "iframe_credentialless_tests.rs"]
mod iframe_credentialless_tests;

#[cfg(test)]
#[path = "utf16_contract_tests.rs"]
mod utf16_contract_tests;

#[cfg(test)]
#[path = "form_outputs_tests.rs"]
mod form_outputs_tests;

#[cfg(test)]
#[path = "animations_tests.rs"]
mod animations_tests;
#[cfg(test)]
#[path = "drag_event_tests.rs"]
mod drag_event_tests;
#[cfg(test)]
#[path = "drag_operation_tests.rs"]
mod drag_operation_tests;
#[cfg(test)]
#[path = "file_inputs_tests.rs"]
mod file_inputs_tests;
#[cfg(test)]
#[path = "form_pseudo_tests.rs"]
mod form_pseudo_tests;
#[cfg(test)]
#[path = "html_dialog_tests.rs"]
mod html_dialog_tests;
#[cfg(test)]
#[path = "key_order_tests.rs"]
mod key_order_tests;
#[cfg(test)]
#[path = "mouse_coordinates_tests.rs"]
mod mouse_coordinates_tests;
#[cfg(test)]
#[path = "mouse_geometry_seam_tests.rs"]
mod mouse_geometry_seam_tests;
#[cfg(test)]
#[path = "pointer_events_tests.rs"]
mod pointer_events_tests;
#[cfg(test)]
#[path = "sanitizer_tests.rs"]
mod sanitizer_tests;
#[cfg(test)]
#[path = "typed_om_tests.rs"]
mod typed_om_tests;
#[cfg(test)]
#[path = "vertical_caret_tests.rs"]
mod vertical_caret_tests;

#[cfg(test)]
#[path = "view_transitions_tests.rs"]
mod view_transitions_tests;

#[cfg(test)]
#[path = "editing_tests.rs"]
mod editing_tests;

#[cfg(test)]
#[path = "keyboard_delete_tests.rs"]
mod keyboard_delete_tests;

// turbo-dom-browser-env crate surface (scripts/browser-env-rewrite.sh).
#[path = "crate_surface.rs"]
mod crate_surface;
pub use crate_surface::*;

#[cfg(test)]
#[path = "stack_edge_tests.rs"]
mod stack_edge_tests;

#[cfg(test)]
#[path = "perf_gates_tests.rs"]
mod perf_gates_tests;

#[cfg(test)]
#[path = "document_stream_tests.rs"]
mod document_stream_tests;

#[cfg(all(test, feature = "host-internals"))]
#[path = "scripting_parse_tests.rs"]
mod scripting_parse_tests;
#[cfg(test)]
#[path = "selector_clone_oracle_tests.rs"]
mod selector_clone_oracle_tests;
#[cfg(test)]
#[path = "selector_receiver_snapshot_regressions.rs"]
mod selector_receiver_snapshot_regressions;
#[cfg(test)]
#[path = "selector_receivers_engine_compare.rs"]
mod selector_receivers_engine_compare;

#[cfg(test)]
#[path = "interest_array_poison_engine_compare.rs"]
mod interest_array_poison_engine_compare;

#[cfg(test)]
#[path = "interest_transition_poison_engine_compare.rs"]
mod interest_transition_poison_engine_compare;

#[cfg(test)]
#[path = "interest_show_reentry_compare.rs"]
mod interest_show_reentry_compare;

#[cfg(test)]
#[path = "focus_removal_587_compare.rs"]
mod focus_removal_587_compare;

#[cfg(test)]
#[path = "focus_reentrant_mutation_compare.rs"]
mod focus_reentrant_mutation_compare;

#[cfg(test)]
#[path = "focus_mutation_continuation_compare.rs"]
mod focus_mutation_continuation_compare;

#[cfg(test)]
#[path = "check_visibility_tests.rs"]
mod check_visibility_tests;

#[cfg(test)]
#[path = "chrome158_surface_tests.rs"]
mod chrome158_surface_tests;
#[cfg(test)]
#[path = "install_element_tests.rs"]
mod install_element_tests;

#[cfg(test)]
#[path = "css_atrules_tests.rs"]
mod css_atrules_tests;
#[cfg(test)]
#[path = "dom_traversal_tests.rs"]
mod dom_traversal_tests;
#[cfg(test)]
#[path = "legacy_event_tests.rs"]
mod legacy_event_tests;
#[cfg(test)]
#[path = "misc_surface_tests.rs"]
mod misc_surface_tests;
#[cfg(test)]
#[path = "observers_tests.rs"]
mod observers_tests;
#[cfg(test)]
#[path = "screen_tests.rs"]
mod screen_tests;

#[cfg(test)]
#[path = "platform_globals_tests.rs"]
mod platform_globals_tests;

#[cfg(test)]
#[path = "observable_tests.rs"]
mod observable_tests;

#[path = "observable_calls.rs"]
mod observable_calls;

#[cfg(test)]
#[path = "conformance_tests.rs"]
mod conformance_tests;

#[cfg(test)]
#[path = "frame_conformance_tests.rs"]
mod frame_conformance_tests;

#[cfg(all(test, feature = "host-internals"))]
#[path = "frame_lifecycle_coverage_tests.rs"]
mod frame_lifecycle_coverage_tests;

#[cfg(test)]
#[path = "browser_public_paths_tests.rs"]
mod browser_public_paths_tests;

#[cfg(test)]
#[path = "incoming_node_contract_tests.rs"]
mod incoming_node_contract_tests;

#[cfg(test)]
#[path = "touch_device_tests.rs"]
mod touch_device_tests;
