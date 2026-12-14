//! Incremental HTML fragments. V8 owns the token and its parser-node pins.
use super::*;
use std::{cell::Cell, rc::Rc};
use turbo_dom_parser::rtdom::tree::{DocumentStream, FragmentFilter};
#[path = "fragment_projection.rs"]
mod projection;

struct Parser {
    stream: DocumentStream,
    owner: u64,
    context: Handle,
    target: Handle,
    wrappers: rustc_hash::FxHashMap<Handle, v8::Weak<v8::Object>>,
}
struct Record {
    owner: u64,
    serial: u64,
    roots: RefCell<Vec<Handle>>,
    parser: RefCell<Option<Parser>>,
}
struct Entry {
    _token: v8::Weak<v8::Object>,
    parser: Rc<Record>,
}
#[derive(Default)]
struct Registry {
    next: Cell<u64>,
    entries: RefCell<rustc_hash::FxHashMap<u64, Entry>>,
}
fn id_key<'s>(scope: &mut v8::PinScope<'s, '_>) -> v8::Local<'s, v8::Private> {
    let name = v8::String::new(scope, "turbo.fragment-stream.id").unwrap();
    v8::Private::for_api(scope, Some(name))
}
fn pins_key<'s>(scope: &mut v8::PinScope<'s, '_>) -> v8::Local<'s, v8::Private> {
    let name = v8::String::new(scope, "turbo.fragment-stream.pins").unwrap();
    v8::Private::for_api(scope, Some(name))
}
fn unpin(scope: &mut v8::PinScope, token: v8::Local<v8::Object>) {
    let key = pins_key(scope);
    let empty = v8::undefined(scope);
    token.set_private(scope, key, empty.into());
}
fn registry(scope: &mut v8::PinScope) -> Rc<Registry> {
    if let Some(registry) = scope.get_slot::<Rc<Registry>>() {
        return registry.clone();
    }
    let registry = Rc::new(Registry::default());
    scope.set_slot(registry.clone());
    registry
}
impl Parser {
    fn object<'s>(
        &mut self,
        scope: &mut v8::PinScope<'s, '_>,
        node: Handle,
    ) -> v8::Local<'s, v8::Object> {
        if let Some(object) = self
            .wrappers
            .get(&node)
            .and_then(|weak| weak.to_local(scope))
        {
            return object;
        }
        let object = wrap(scope, node);
        self.wrappers.insert(node, v8::Weak::new(scope, object));
        object
    }
}
pub(in crate::browser_env) fn roots(scope: &v8::PinScope, owner: u64) -> Vec<Handle> {
    let serial = DOM.with(|state| state.borrow().as_ref().expect("collection owner").serial);
    scope
        .get_slot::<Rc<Registry>>()
        .map(|registry| {
            registry
                .entries
                .borrow()
                .values()
                .filter(|entry| entry.parser.owner == owner && entry.parser.serial == serial)
                .flat_map(|entry| entry.parser.roots.borrow().clone())
                .collect()
        })
        .unwrap_or_default()
}
fn pin<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    token: v8::Local<'s, v8::Object>,
    parser: &mut Parser,
    record: &Record,
) {
    let mut roots = parser.stream.roots();
    roots.push(parser.context);
    record.roots.replace(roots.clone());
    let wrappers: Vec<v8::Local<v8::Value>> = roots
        .into_iter()
        .map(|root| parser.object(scope, root).into())
        .collect();
    let array = v8::Array::new_with_elements(scope, &wrappers);
    let key = pins_key(scope);
    token.set_private(scope, key, array.into());
}
fn create<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: &v8::FunctionCallbackArguments<'s>,
) -> v8::Local<'s, v8::Object> {
    // Only the captured JS sink calls this helper, after native DOM brand checks.
    let context = v8::Local::<v8::Object>::try_from(args.get(1)).expect("scratch Element");
    let target = v8::Local::<v8::Object>::try_from(args.get(2)).expect("insertion target");
    let _owner = DomScope::for_object(scope, target);
    let context = handle_of(scope, context).expect("native scratch Element");
    let target = handle_of(scope, target).expect("native insertion target");
    let before = v8::Local::<v8::Object>::try_from(args.get(3))
        .ok()
        .and_then(|node| handle_of(scope, node));
    let config = v8::Local::<v8::Object>::try_from(args.get(4))
        .ok()
        .and_then(|record| sanitizer::Config::read(scope, record));
    let safe = args.get(5).is_true();
    let filter: Option<FragmentFilter> = config.map(|config| {
        Rc::new(move |tree: &mut Tree, node| config.stream_node(tree, node, safe)) as FragmentFilter
    });
    let stream =
        with_tree_mut(|tree| DocumentStream::new_fragment(tree, context, target, before, filter))
            .expect("installed document");
    let stream = stream.expect("the private caller supplies a freshly created Element context");
    let owner = DOM_ID.with(|id| id.get());
    let parser = Rc::new(Record {
        owner,
        serial: DOM.with(|state| state.borrow().as_ref().expect("stream owner").serial),
        roots: RefCell::new(Vec::new()),
        parser: RefCell::new(Some(Parser {
            stream,
            owner: DOM_ID.with(|id| id.get()),
            context,
            target,
            wrappers: rustc_hash::FxHashMap::default(),
        })),
    });
    let token = v8::Object::new(scope);
    pin(
        scope,
        token,
        parser.parser.borrow_mut().as_mut().unwrap(),
        &parser,
    );
    let registry = registry(scope);
    let id = registry.next.get().checked_add(1).expect("stream id space");
    registry.next.set(id);
    let key = id_key(scope);
    let value = v8::BigInt::new_from_u64(scope, id);
    token.set_private(scope, key, value.into());
    let finalized = parser.clone();
    let owner = Rc::downgrade(&registry);
    let token_weak = v8::Weak::with_guaranteed_finalizer(
        scope,
        token,
        Box::new(move || {
            finalized.parser.borrow_mut().take();
            finalized.roots.borrow_mut().clear();
            // The registry owns this Weak; dropping it cancels the finalizer.
            let registry = owner.upgrade().expect("registry owns the live finalizer");
            registry.entries.borrow_mut().remove(&id);
        }),
    );
    registry.entries.borrow_mut().insert(
        id,
        Entry {
            _token: token_weak,
            parser,
        },
    );
    token
}
pub(super) fn native<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    args: v8::FunctionCallbackArguments<'s>,
    mut rv: v8::ReturnValue,
) {
    let operation = args.get(0).to_rust_string_lossy(scope);
    if operation == "open" {
        rv.set(create(scope, &args).into());
        return;
    }
    let token = v8::Local::<v8::Object>::try_from(args.get(1)).expect("private stream token");
    let registry = registry(scope);
    let key = id_key(scope);
    let value = token.get_private(scope, key).expect("private stream id");
    let id = v8::Local::<v8::BigInt>::try_from(value)
        .expect("private stream id")
        .u64_value()
        .0;
    let parser = registry
        .entries
        .borrow()
        .get(&id)
        .map(|entry| entry.parser.clone());
    let parser = parser.expect("private registered stream token");
    if operation == "abort" {
        parser.parser.borrow_mut().take();
        parser.roots.borrow_mut().clear();
        unpin(scope, token);
        registry.entries.borrow_mut().remove(&id);
        return;
    }
    let units = if operation == "write" {
        let value = v8::Local::<v8::String>::try_from(args.get(2)).expect("converted chunk");
        string_code_units(scope, value)
    } else {
        Vec::new()
    };
    let mut chunk = units.as_slice();
    while batch(scope, token, &parser, &operation, chunk) {
        chunk = &[];
    }
    if parser.parser.borrow().is_none() {
        registry.entries.borrow_mut().remove(&id);
    }
}
fn batch<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    token: v8::Local<'s, v8::Object>,
    parser: &Rc<Record>,
    operation: &str,
    units: &[u16],
) -> bool {
    let mut state = parser
        .parser
        .borrow_mut()
        .take()
        .expect("WritableStream invokes only active sinks");
    let _owner = DomScope::enter(state.owner);
    let reactions = custom_elements::reactions(scope);
    let writing = operation == "write";
    state
        .stream
        .yield_custom_elements(writing && custom_elements::definitions_active(scope));
    range_live::prepare_parser(scope);
    let result = with_tree_mut(|tree| {
        if operation == "write" {
            state.stream.write(tree, units)
        } else {
            state.stream.close(tree)
        }
    })
    .unwrap_or(Err("fragment stream owner unavailable"));
    if let Err(message) = result {
        parser.roots.borrow_mut().clear();
        unpin(scope, token);
        throw_dom_error(scope, "InvalidStateError", message);
        return false;
    }
    let paused = state.stream.is_paused();
    range_live::refresh_parser_records(scope);
    let created = state.stream.take_created();
    for &node in &created {
        state.object(scope, node);
        if with_tree(|tree| tree.local_name(node) == Some("script")).unwrap_or(false) {
            script_state::parsed(node, true);
        }
    }
    parser.roots.replace(state.stream.roots());
    let mutations = state.stream.take_mutations();
    projection::replay(scope, &mut state, &created, mutations);
    pin(scope, token, &mut state, parser);
    let target = state.target;
    let inserted = state.stream.take_inserted();
    let target_object = state.object(scope, target);
    let mut nodes = Vec::new();
    for node in inserted {
        let object = state.object(scope, node);
        if node_has_window_owner(scope, object) {
            nodes.push(object);
        }
    }
    let _live_owner = DomScope::for_object(scope, target_object);
    let target = handle_of(scope, target_object).expect("pinned native insertion target");
    form_checked_state::parsed(target);
    if writing {
        parser.parser.replace(Some(state));
    } else {
        parser.roots.borrow_mut().clear();
    }
    custom_elements::parser_inserted(scope, target_object, &nodes, None, None);
    reactions.flush(scope);
    if scope.is_execution_terminating() {
        parser.parser.borrow_mut().take();
        parser.roots.borrow_mut().clear();
        return false;
    }
    if !writing {
        unpin(scope, token);
    }
    paused
}

#[cfg(test)]
pub(in crate::browser_env) fn active_count(scope: &mut v8::PinScope) -> usize {
    registry(scope).entries.borrow().len()
}
