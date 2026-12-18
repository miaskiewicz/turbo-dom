//! Trusted, direct-manipulation touch input. Hit testing and the activation clock
//! belong to the host. Contacts and capture overrides belong to the physical DOM.
use super::*;
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TouchPhase {
    Start,
    Move,
    End,
    Cancel,
}
use TouchPhase::*;

/// One changed contact, with the current hit-test result in the receiving frame.
/// Coordinates are CSS pixels. Identifier is independent of the UA pointer id.
#[derive(Clone, Copy)]
pub struct TouchPoint<'s> {
    pub identifier: i32,
    pub hit: v8::Local<'s, v8::Object>,
    /// True on Start when the host hit a UA-internal control part (such as
    /// the editor of a text input). The exposed element gets retargeted events,
    /// but does not itself own the internal part's implicit pointer capture.
    pub internal_hit: bool,
    pub client: [f64; 2],
    pub page: [f64; 2],
    pub screen: [f64; 2],
    pub radius: [f32; 2],
    pub force: f32,
    /// Host-recognized tap count for End. Two emits dblclick after click.
    pub tap_count: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TouchError {
    Unavailable,
    InvalidTarget,
    InvalidPoint,
    InvalidSequence,
    Capacity,
    Busy,
    Interrupted,
}

#[derive(Default, Debug)]
pub struct TouchResult {
    /// Pointer ids for the submitted contacts, in input order.
    pub pointer_ids: Vec<i32>,
    pub touch_prevented: bool,
    pub click_dispatched: bool,
}

/// Synchronous embedder hooks. Both run in the receiving frame with no DOM
/// borrow held. Return `Err(TouchError::Interrupted)` to abandon the sequence.
pub trait TouchPolicy {
    /// Resolve a live light-DOM hit at frame-local client coordinates before
    /// hover, press and release. `Ok(None)` suppresses remaining compatibility
    /// events without marking a touch event canceled.
    fn compatibility_hit<'s>(
        &self,
        scope: &mut v8::PinScope<'s, '_>,
        document: v8::Local<'s, v8::Object>,
        original_hit: v8::Local<'s, v8::Object>,
        client: [f64; 2],
    ) -> Result<Option<v8::Local<'s, v8::Object>>, TouchError>;

    /// After pointerdown or pointerup dispatch, before touchstart or touchend.
    /// Use the actual dispatched event for light dismissal. The physical hit
    /// can differ from the event target when pointer capture is active.
    fn pointer_default<'s>(
        &self,
        scope: &mut v8::PinScope<'s, '_>,
        document: v8::Local<'s, v8::Object>,
        hit: v8::Local<'s, v8::Object>,
        client: [f64; 2],
        event: v8::Local<'s, v8::Object>,
    ) -> Result<(), TouchError>;
}

// Only ancestors are clipped. The target's own disabled state is checked
// before dispatching any trusted compatibility button or click event.
pub(super) fn clip_disabled_ancestors(path: &mut Vec<EventPathEntry>) {
    if let Some(index) = path
        .iter()
        .skip(1)
        .position(|entry| entry.node.is_some_and(html_invokers::disabled_control))
    {
        path.truncate(index + 1);
    }
}

// A release over another element clicks the nearest common ancestor.
// A shared target still receives its click when removed by mouseup. Different
// targets must remain in the document to have a shared activation path.
fn click_target(tree: &Tree, down: Handle, up: Handle) -> Option<Handle> {
    if down == up {
        return Some(up);
    }
    if !is_connected(tree, down) || !is_connected(tree, up) {
        return None;
    }
    let path = |node| std::iter::successors(Some(node), |&n| tree.parent(n)).collect::<Vec<_>>();
    path(down)
        .into_iter()
        .rev()
        .zip(path(up).into_iter().rev())
        .take_while(|(a, b)| a == b)
        .last()
        .map(|(node, _)| node)
}

fn inert(tree: &Tree, hit: Handle) -> bool {
    let mut node = Some(hit);
    while let Some(el) = node {
        if tree.node_type_id(el) == 1
            && tree.namespace_id(el) == 0
            && tree.has_attribute(el, "inert")
        {
            return true;
        }
        // A modal dialog escapes inherited inertness, never its own.
        if tree.local_name(el) == Some("dialog") && html_dialog::is_modal(el) {
            return false;
        }
        node = tree.parent(el);
    }
    false
}

#[derive(Clone, Copy)]
struct Position {
    client: [f64; 2],
    page: [f64; 2],
    screen: [f64; 2],
    radius: [f32; 2],
    force: f32,
    tap_count: u8,
}

#[derive(Clone)]
struct Contact {
    identifier: i32,
    pointer: i32,
    primary: bool,
    // A private edge from the document retains its own contacts after detachment.
    // No isolate-global root keeps a discarded frame or document alive.
    target: Rc<v8::Weak<v8::Object>>,
    origin: Handle,
    position: Position,
    hit: Handle,
    over: Option<Handle>,
    capture: Option<Handle>,
    pending: Option<Handle>,
    internal_capture: bool,
    pressed: bool,
    moved: bool,
    tap: bool,
    mouse: bool,
}

#[derive(Default)]
pub(super) struct Device {
    contacts: Vec<Contact>,
    pub(super) last_id: i32,
    hover: Option<Handle>,
    focus_source: Option<v8::Weak<v8::Object>>,
    busy: bool,
}

impl Device {
    fn contact(&self, id: i32) -> Option<&Contact> {
        self.contacts.iter().find(|c| c.pointer == id)
    }
    pub(super) fn active(&self, id: i32) -> bool {
        self.contact(id).is_some()
    }
    pub(super) fn pressed(&self, id: i32) -> bool {
        self.contact(id).unwrap().pressed
    }
    pub(super) fn pending(&self, id: i32) -> Option<Handle> {
        self.contact(id)
            .filter(|c| !c.internal_capture)
            .and_then(|c| c.pending)
    }
    pub(super) fn set_pending(&mut self, id: i32, node: Option<Handle>) {
        let contact = self.contacts.iter_mut().find(|c| c.pointer == id).unwrap();
        contact.internal_capture = false;
        contact.pending = node;
    }
    pub(super) fn disconnect(&mut self, root: Handle, removed: impl Fn(Handle) -> bool) {
        self.hover = self.hover.filter(|&h| !removed(h));
        for contact in &mut self.contacts {
            if contact.capture.is_some_and(&removed) {
                contact.capture = Some(root);
            }
            contact.pending = contact.pending.filter(|&h| !removed(h));
            // A detached initial hit stays the relatedTarget on re-entry.
            contact.over = contact.over.filter(|&h| h == contact.origin || !removed(h));
        }
    }
}

fn device<R>(f: impl FnOnce(&mut Device) -> R) -> R {
    DOM.with(|dom| f(&mut dom.borrow_mut().as_mut().unwrap().pointer.touch))
}

fn retain_targets(scope: &mut v8::PinScope, document: v8::Local<v8::Object>) {
    let contacts = device(|d| d.contacts.clone());
    let objects: Vec<_> = contacts
        .iter()
        .map(|c| dom_ownership::local(scope, &*c.target).into())
        .collect();
    let roots = v8::Array::new_with_elements(scope, &objects);
    let name = v8::String::new(scope, "turbo-dom.touch.targets").unwrap();
    let key = v8::Private::for_api(scope, Some(name));
    document.set_private(scope, key, roots.into());
}

fn update<R>(id: i32, f: impl FnOnce(&mut Contact) -> R) -> R {
    device(|d| f(d.contacts.iter_mut().find(|c| c.pointer == id).unwrap()))
}

fn plan(
    scope: &mut v8::PinScope,
    owner: u64,
    phase: TouchPhase,
    points: &[TouchPoint],
) -> Result<Vec<Contact>, TouchError> {
    let (active, last) = device(|d| (d.contacts.clone(), d.last_id.max(1)));
    if points.is_empty() {
        return Err(TouchError::InvalidSequence);
    }
    if points.len() > 10 || (phase == Start && active.len() + points.len() > 10) {
        return Err(TouchError::Capacity);
    }
    let mut planned: Vec<Contact> = Vec::new();
    for p in points {
        let identifier = p.identifier;
        if planned.iter().any(|c| c.identifier == identifier) {
            return Err(TouchError::InvalidSequence);
        }
        let coords = p.client.into_iter().chain(p.page).chain(p.screen);
        if !coords.into_iter().all(f64::is_finite)
            || !p.radius.into_iter().all(|v| (0.0..=f32::MAX).contains(&v))
            || !(0.0..=1.0).contains(&p.force)
        {
            return Err(TouchError::InvalidPoint);
        }
        if tagged_owner(scope, p.hit) != Some(Some(owner)) {
            return Err(TouchError::InvalidTarget);
        }
        let hit = handle_of(scope, p.hit).ok_or(TouchError::InvalidTarget)?;
        if !with_tree(|tree| {
            tree.node_type_id(hit) == 1
                && shadow_html::tree_root(tree, hit) == tree.root()
                && (phase != Start || !inert(tree, hit))
        })
        .unwrap()
        {
            return Err(TouchError::InvalidTarget);
        }
        let position = Position {
            client: p.client,
            page: p.page,
            screen: p.screen,
            radius: p.radius,
            force: p.force,
            tap_count: p.tap_count.max(1),
        };
        let current = active.iter().find(|c| c.identifier == identifier);
        let contact = match (phase, current) {
            (Start, None) => Contact {
                identifier,
                pointer: last
                    .checked_add(planned.len() as i32 + 1)
                    .ok_or(TouchError::Capacity)?,
                primary: active.is_empty() && planned.is_empty(),
                target: Rc::new(v8::Weak::new(scope, p.hit)),
                origin: hit,
                position,
                hit,
                over: None,
                capture: None,
                pending: None,
                internal_capture: p.internal_hit,
                pressed: true,
                moved: false,
                tap: active.is_empty() && points.len() == 1,
                mouse: true,
            },
            (Start, Some(_)) | (_, None) => return Err(TouchError::InvalidSequence),
            (_, Some(c)) => Contact {
                hit,
                position,
                moved: c.moved || phase == Move,
                tap: c.tap && phase == End,
                ..c.clone()
            },
        };
        planned.push(contact);
    }
    Ok(planned)
}

struct Driver<'s, 'p> {
    policy: Option<&'p dyn TouchPolicy>,
    document: v8::Local<'s, v8::Object>,
    factory: v8::Local<'s, v8::Function>,
    owner: u64,
    phase: TouchPhase,
    tracked: Vec<(v8::Local<'s, v8::Object>, bool)>,
    focus: fn(&mut v8::PinScope, v8::Local<v8::Object>),
}

type Step<T> = Result<T, TouchError>;

fn init<'s>(scope: &mut v8::PinScope<'s, '_>) -> v8::Local<'s, v8::Object> {
    let object = v8::Object::new(scope);
    let null = v8::null(scope);
    object.set_prototype(scope, null.into());
    object
}

fn numbers(scope: &mut v8::PinScope, object: v8::Local<v8::Object>, values: &[(&str, f64)]) {
    for &(key, value) in values {
        let number = v8::Number::new(scope, value);
        set_prop(scope, object, key, number.into());
    }
}

fn flag(scope: &mut v8::PinScope, object: v8::Local<v8::Object>, key: &str, value: bool) {
    let value = v8::Boolean::new(scope, value);
    set_prop(scope, object, key, value.into());
}

fn coordinates(scope: &mut v8::PinScope, object: v8::Local<v8::Object>, p: Position) {
    numbers(
        scope,
        object,
        &[
            ("clientX", p.client[0]),
            ("clientY", p.client[1]),
            ("screenX", p.screen[0]),
            ("screenY", p.screen[1]),
            ("pageX", p.page[0]),
            ("pageY", p.page[1]),
        ],
    );
}

impl<'s> Driver<'s, '_> {
    fn check(&self, scope: &mut v8::PinScope) -> Step<()> {
        if scope.is_execution_terminating()
            || tagged_owner(scope, self.document) != Some(Some(self.owner))
            || !frame_identity::document_live(self.owner)
        {
            return Err(TouchError::Interrupted);
        }
        // A callback may adopt a hit, capture or retained target into a different
        // document, or put it behind a closed shadow boundary. Abort the tick
        // before any further trusted event can reach that tree.
        for &(target, capture) in &self.tracked {
            if tagged_owner(scope, target) != Some(Some(self.owner)) {
                return Err(TouchError::Interrupted);
            }
            let h = handle_of(scope, target).ok_or(TouchError::Interrupted)?;
            if !capture
                && with_tree(|tree| tree.shadow_host(shadow_html::tree_root(tree, h)).is_some())
                    .unwrap()
            {
                return Err(TouchError::Interrupted);
            }
        }
        Ok(())
    }

    fn construct(
        &self,
        scope: &mut v8::PinScope<'s, '_>,
        kind: i32,
        name: &str,
        dict: v8::Local<'s, v8::Object>,
    ) -> Step<v8::Local<'s, v8::Object>> {
        let kind = v8::Integer::new(scope, kind);
        let name = v8::String::new(scope, name).unwrap();
        let receiver = v8::undefined(scope);
        self.factory
            .call(
                scope,
                receiver.into(),
                &[kind.into(), name.into(), dict.into()],
            )
            .and_then(|v| v8::Local::<v8::Object>::try_from(v).ok())
            .ok_or(TouchError::Interrupted)
    }

    fn send(
        &self,
        scope: &mut v8::PinScope<'s, '_>,
        target: v8::Local<'s, v8::Object>,
        name: &str,
        kind: i32,
        dict: v8::Local<'s, v8::Object>,
        bubbles: bool,
        cancelable: bool,
    ) -> Step<(bool, v8::Local<'s, v8::Object>)> {
        flag(scope, dict, "bubbles", bubbles);
        flag(scope, dict, "composed", bubbles);
        flag(scope, dict, "cancelable", cancelable);
        let global = scope.get_current_context().global(scope);
        set_prop(scope, dict, "view", global.into());
        let event = self.construct(scope, kind, name, dict)?;
        self.check(scope)?;
        let button = matches!(name, "mousedown" | "mouseup" | "click" | "dblclick");
        dispatch_checked(scope, event, target, button).ok_or(TouchError::Interrupted)?;
        self.check(scope)?;
        let record = event_record(scope, event).unwrap();
        Ok((get_bool_prop(scope, record, "defaultPrevented"), event))
    }

    fn pointer(
        &self,
        scope: &mut v8::PinScope<'s, '_>,
        c: &Contact,
        h: Handle,
        name: &str,
    ) -> Step<bool> {
        self.pointer_with_related(scope, c, h, name, None)
    }

    fn pointer_with_related(
        &self,
        scope: &mut v8::PinScope<'s, '_>,
        c: &Contact,
        h: Handle,
        name: &str,
        related: Option<Handle>,
    ) -> Step<bool> {
        let dict = init(scope);
        let other = wrap_opt(scope, related);
        set_prop(scope, dict, "relatedTarget", other);
        coordinates(scope, dict, c.position);
        let mouse = name.starts_with("mouse") || name == "dblclick";
        let click = name == "click";
        let compat = mouse || click;
        let down = matches!(self.phase, Start | Move);
        let button = if !compat && matches!(self.phase, Move | Cancel) {
            -1.0
        } else {
            0.0
        };
        let buttons = if compat { name == "mousedown" } else { down };
        let detail = matches!(name, "mousedown" | "mouseup" | "click" | "dblclick");
        let [width, height] = if self.phase == End {
            [1.0; 2]
        } else {
            c.position.radius.map(|v| 2.0 * f64::from(v))
        };
        numbers(
            scope,
            dict,
            &[
                ("pointerId", c.pointer.into()),
                ("button", button),
                ("buttons", u8::from(buttons).into()),
                ("width", width),
                ("height", height),
                ("detail", f64::from(u8::from(detail) * c.position.tap_count)),
                ("pressure", if down { c.position.force.into() } else { 0.0 }),
            ],
        );
        flag(scope, dict, "isPrimary", c.primary && !click);
        let touch = v8::String::new(scope, "touch").unwrap();
        set_prop(scope, dict, "pointerType", touch.into());
        let bubbles = !name.ends_with("enter") && !name.ends_with("leave");
        let cancelable = bubbles
            && !matches!(
                name,
                "gotpointercapture" | "lostpointercapture" | "pointercancel"
            );
        let kind = if click {
            3
        } else if mouse {
            2
        } else {
            1
        };
        let target = wrap(scope, h);
        let (prevented, event) = self.send(scope, target, name, kind, dict, bubbles, cancelable)?;
        if let Some(policy) = self
            .policy
            .filter(|_| matches!(name, "pointerdown" | "pointerup"))
        {
            let hit = wrap(scope, c.hit);
            policy.pointer_default(scope, self.document, hit, c.position.client, event)?;
            self.check(scope)?;
        }
        Ok(prevented)
    }

    fn boundary(
        &self,
        scope: &mut v8::PinScope<'s, '_>,
        c: &Contact,
        from: Option<Handle>,
        to: Option<Handle>,
        mouse: bool,
    ) -> Step<()> {
        if from == to {
            return Ok(());
        }
        let path = |mut h: Option<Handle>| {
            with_tree(|tree| {
                let mut path = Vec::new();
                while let Some(node) = h {
                    path.push(node);
                    h = tree.parent(node).or_else(|| tree.shadow_host(node));
                }
                path
            })
            .unwrap()
        };
        let previous = from;
        let from = from.filter(|&h| with_tree(|t| is_connected(t, h)).unwrap());
        let (mut leave, mut enter) = (path(from), path(to));
        while !leave.is_empty() && leave.last() == enter.last() {
            leave.pop();
            enter.pop();
        }
        let [out, exit, over, entry] = if mouse {
            ["mouseout", "mouseleave", "mouseover", "mouseenter"]
        } else {
            ["pointerout", "pointerleave", "pointerover", "pointerenter"]
        };
        if let Some(h) = from {
            self.pointer_with_related(scope, c, h, out, to)?;
        }
        for h in leave {
            self.pointer_with_related(scope, c, h, exit, to)?;
        }
        if let Some(h) = to {
            self.pointer_with_related(scope, c, h, over, previous)?;
        }
        for h in enter.into_iter().rev() {
            self.pointer_with_related(scope, c, h, entry, previous)?;
        }
        Ok(())
    }

    fn pointers(&self, scope: &mut v8::PinScope<'s, '_>, c: &Contact) -> Step<()> {
        let id = c.pointer;
        let (capture, pending, over) = update(id, |p| (p.capture, p.pending, p.over));
        if capture != pending {
            if let Some(old) = capture {
                self.pointer(scope, c, old, "lostpointercapture")?;
            }
        }
        let target = pending.unwrap_or(c.hit);
        update(id, |p| {
            p.capture = pending;
            p.over = Some(target);
        });
        self.boundary(scope, c, over, Some(target), false)?;
        if capture != pending && pending.is_some() {
            self.pointer(scope, c, target, "gotpointercapture")?;
        }
        match self.phase {
            Start => {
                let connected = with_tree(|tree| is_connected(tree, target)).unwrap();
                update(id, |p| p.pending = connected.then_some(target));
                let prevented = self.pointer(scope, c, target, "pointerdown")?;
                update(id, |p| p.mouse = !prevented);
            }
            Move => {
                self.pointer(scope, c, target, "pointermove")?;
            }
            End | Cancel => {
                update(id, |p| p.pressed = false);
                self.pointer(
                    scope,
                    c,
                    target,
                    if self.phase == End {
                        "pointerup"
                    } else {
                        "pointercancel"
                    },
                )?;
                update(id, |p| p.pending = None);
                if pending.is_some() {
                    let lost = with_tree(|t| {
                        if is_connected(t, target) {
                            target
                        } else {
                            t.root()
                        }
                    })
                    .unwrap();
                    self.pointer(scope, c, lost, "lostpointercapture")?;
                }
                self.boundary(scope, c, Some(target), None, false)?;
            }
        }
        Ok(())
    }

    fn touch(
        &self,
        scope: &mut v8::PinScope<'s, '_>,
        c: &Contact,
    ) -> Step<v8::Local<'s, v8::Value>> {
        let dict = init(scope);
        let p = c.position;
        coordinates(scope, dict, p);
        numbers(
            scope,
            dict,
            &[
                ("identifier", c.identifier.into()),
                ("radiusX", p.radius[0].into()),
                ("radiusY", p.radius[1].into()),
                ("force", p.force.into()),
            ],
        );
        let target = dom_ownership::local(scope, &*c.target);
        set_prop(scope, dict, "target", target.into());
        self.construct(scope, 0, "", dict).map(Into::into)
    }

    fn touches(
        &self,
        scope: &mut v8::PinScope<'s, '_>,
        changed: &[Contact],
        result: &mut TouchResult,
    ) -> Step<()> {
        let active = device(|d| d.contacts.clone());
        let mut touches = Vec::new();
        for c in &active {
            touches.push(self.touch(scope, c)?);
        }
        let name = match self.phase {
            Start => "touchstart",
            Move => "touchmove",
            End => "touchend",
            Cancel => "touchcancel",
        };
        for (index, c) in changed.iter().enumerate() {
            let target = dom_ownership::local(scope, &*c.target);
            if changed[..index]
                .iter()
                .any(|other| dom_ownership::local(scope, &*other.target) == target)
            {
                continue;
            }
            let mut matching = Vec::new();
            for (other, touch) in active.iter().zip(&touches) {
                if dom_ownership::local(scope, &*other.target) == target {
                    matching.push(*touch);
                }
            }
            let mut delta = Vec::new();
            for other in changed {
                if dom_ownership::local(scope, &*other.target) == target {
                    delta.push(self.touch(scope, other)?);
                }
            }
            let dict = init(scope);
            for (key, items) in [
                ("touches", &touches),
                ("targetTouches", &matching),
                ("changedTouches", &delta),
            ] {
                let list = v8::Array::new_with_elements(scope, items);
                set_prop(scope, dict, key, list.into());
            }
            let cancelable = self.phase != Cancel && !(self.phase == End && c.moved);
            result.touch_prevented |= self.send(scope, target, name, 4, dict, true, cancelable)?.0;
        }
        if result.touch_prevented {
            device(|d| {
                for c in &mut d.contacts {
                    c.tap = false;
                }
            });
        }
        Ok(())
    }

    fn dispatch(
        &mut self,
        scope: &mut v8::PinScope<'s, '_>,
        changed: &[Contact],
    ) -> Step<TouchResult> {
        let mut result = TouchResult::default();
        // DOM-DEVIATION:touch-contact-batch Chrome 158 CDP splits down and up only.
        let batch = if matches!(self.phase, Start | End)
            && !dom_conformance(scope).uses_standard(DomDecision::TouchContactBatch)
        {
            1
        } else {
            changed.len()
        };
        for group in changed.chunks(batch) {
            self.group(scope, group, &mut result)?;
        }
        Ok(result)
    }

    fn group(
        &mut self,
        scope: &mut v8::PinScope<'s, '_>,
        changed: &[Contact],
        result: &mut TouchResult,
    ) -> Step<()> {
        for c in changed {
            result.pointer_ids.push(c.pointer);
            if self.phase == Start {
                device(|d| {
                    for other in &mut d.contacts {
                        other.tap = false;
                    }
                    d.last_id = c.pointer;
                    d.contacts.push(c.clone());
                });
            } else {
                update(c.pointer, |current| {
                    current.hit = c.hit;
                    current.position = c.position;
                    current.moved = c.moved;
                    current.tap = c.tap;
                });
            }
            self.pointers(scope, c)?;
            if matches!(self.phase, End | Cancel) {
                device(|d| d.contacts.retain(|p| p.pointer != c.pointer));
            }
        }
        self.touches(scope, changed, result)?;
        let c = &changed[0];
        if self.phase == End && c.tap && !result.touch_prevented {
            self.compatibility(scope, c, result)?;
        }
        Ok(())
    }

    fn mouse_hit(&mut self, scope: &mut v8::PinScope<'s, '_>, c: &Contact) -> Step<Option<Handle>> {
        let hit = if let Some(policy) = self.policy {
            let original = wrap(scope, c.hit);
            let resolved =
                policy.compatibility_hit(scope, self.document, original, c.position.client)?;
            self.check(scope)?;
            let Some(target) = resolved else {
                return Ok(None);
            };
            self.tracked.push((target, false));
            self.check(scope)?;
            handle_of(scope, target).expect("checked target")
        } else {
            c.hit
        };
        if !with_tree(|tree| {
            tree.node_type_id(hit) == 1 && is_connected(tree, hit) && !inert(tree, hit)
        })
        .unwrap()
        {
            return Ok(None);
        }
        let old = device(|d| d.hover.replace(hit));
        self.boundary(scope, c, old, Some(hit), true)?;
        Ok(Some(hit))
    }

    fn compatibility(
        &mut self,
        scope: &mut v8::PinScope<'s, '_>,
        c: &Contact,
        result: &mut TouchResult,
    ) -> Step<()> {
        let Some(mut hit) = self.mouse_hit(scope, c)? else {
            return Ok(());
        };
        if c.mouse {
            self.pointer(scope, c, hit, "mousemove")?;
            let Some(down) = self.mouse_hit(scope, c)? else {
                return Ok(());
            };
            if html_invokers::disabled_control(down) {
                return Ok(());
            }
            if !self.pointer(scope, c, down, "mousedown")?
                && !html_invokers::disabled_control(down)
                && with_tree(|tree| is_connected(tree, down) && !inert(tree, down)).unwrap()
            {
                let dict = init(scope);
                let source = self.construct(scope, 5, "", dict)?;
                let target = wrap(scope, down);
                device(|d| d.focus_source = Some(v8::Weak::new(scope, source)));
                (self.focus)(scope, target);
                self.check(scope)?;
                device(|d| d.focus_source = None);
            }
            let Some(up) = self.mouse_hit(scope, c)? else {
                return Ok(());
            };
            if html_invokers::disabled_control(up) {
                return Ok(());
            }
            self.pointer(scope, c, up, "mouseup")?;
            let Some(common) = with_tree(|tree| click_target(tree, down, up)).unwrap() else {
                return Ok(());
            };
            if common != up {
                let old = device(|d| d.hover.replace(common));
                self.boundary(scope, c, old, Some(common), true)?;
            }
            hit = common;
        }
        if !html_invokers::disabled_control(hit) {
            self.pointer(scope, c, hit, "click")?;
            result.click_dispatched = true;
            if c.position.tap_count == 2 && !html_invokers::disabled_control(hit) {
                self.pointer(scope, c, hit, "dblclick")?;
            }
        }
        Ok(())
    }
}

// Reuse the canonical focus event factory. Attach the device that caused
// this focus change only during the host's synchronous default action.
pub(super) fn focus_origin(scope: &mut v8::PinScope, event: v8::Local<v8::Object>) {
    let source = DOM.with(|dom| {
        dom.borrow().as_ref().and_then(|d| {
            d.pointer
                .touch
                .focus_source
                .as_ref()
                .and_then(|s| s.to_local(scope))
        })
    });
    if let Some(source) = source {
        let record = event_record(scope, event).unwrap();
        let state =
            v8::Local::<v8::Object>::try_from(get_prop(scope, record, "uiState").unwrap()).unwrap();
        set_prop(scope, state, "sourceCapabilities", source.into());
    }
}

/// Deliver a tick of changed contacts to one physical Window. Enter that
/// document’s V8 context and activate its isolate first. The host resolves the
/// current light-DOM hit element (including on release), transforms frame coordinates
/// and grants user activation via its ordinary input hook on End before events.
/// After an uncanceled compatibility mousedown, the host receives the hit
/// element in `focus`. Apply its normal focus policy with a captured intrinsic.
/// A Move means the host recognized manipulation, suppressing tap compatibility.
/// Send Cancel when the gesture is taken by scrolling or a system interruption.
/// Shadow-tree hit targets are refused until touch lists support per-listener
/// retargeting. The host must retire contexts on navigation and owner removal.
/// No guest API enters this function. Invalid batches are rejected atomically.
pub fn host_touch<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    document: v8::Local<'s, v8::Object>,
    phase: TouchPhase,
    points: &[TouchPoint<'s>],
    activate: fn(&mut v8::PinScope, v8::Local<v8::Object>),
    focus: fn(&mut v8::PinScope, v8::Local<v8::Object>),
) -> Result<TouchResult, TouchError> {
    dispatch_contacts(scope, document, phase, points, activate, focus, None)
}

/// Like [`host_touch`], with live compatibility hit-testing and pointer defaults.
pub fn host_touch_with_policy<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    document: v8::Local<'s, v8::Object>,
    phase: TouchPhase,
    points: &[TouchPoint<'s>],
    activate: fn(&mut v8::PinScope, v8::Local<v8::Object>),
    focus: fn(&mut v8::PinScope, v8::Local<v8::Object>),
    policy: &dyn TouchPolicy,
) -> Result<TouchResult, TouchError> {
    dispatch_contacts(
        scope,
        document,
        phase,
        points,
        activate,
        focus,
        Some(policy),
    )
}

fn dispatch_contacts<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    document: v8::Local<'s, v8::Object>,
    phase: TouchPhase,
    points: &[TouchPoint<'s>],
    activate: fn(&mut v8::PinScope, v8::Local<v8::Object>),
    focus: fn(&mut v8::PinScope, v8::Local<v8::Object>),
    policy: Option<&dyn TouchPolicy>,
) -> Result<TouchResult, TouchError> {
    let owner = tagged_owner(scope, document)
        .flatten()
        .ok_or(TouchError::Unavailable)?;
    let _dom = DomScope::enter(owner);
    let context = scope.get_current_context();
    if document.get_creation_context(scope) != Some(context)
        || handle_of(scope, document) != with_tree(Tree::root)
        || !frame_identity::document_live(owner)
    {
        return Err(TouchError::Unavailable);
    }
    let factory = context
        .get_slot::<pointer_events::TouchFactory>()
        .and_then(|slot| slot.0.to_local(scope))
        .ok_or(TouchError::Unavailable)?;
    if device(|d| d.busy) {
        return Err(TouchError::Busy);
    }
    let changes = plan(scope, owner, phase, points)?;
    let mut tracked: Vec<_> = points.iter().map(|p| (p.hit, false)).collect();
    for c in device(|d| d.contacts.clone()) {
        tracked.push((dom_ownership::local(scope, &*c.target), false));
        for h in [c.pending, c.capture, c.over].into_iter().flatten() {
            tracked.push((wrap(scope, h), true));
        }
    }
    let mut driver = Driver {
        policy,
        document,
        factory,
        owner,
        phase,
        tracked,
        focus,
    };
    device(|d| d.busy = true);
    if phase == End {
        activate(scope, document);
    }
    let result = driver
        .check(scope)
        .and_then(|()| driver.dispatch(scope, &changes));
    if tagged_owner(scope, document) == Some(Some(owner)) {
        device(|d| {
            d.busy = false;
            d.focus_source = None;
            if result.is_err() {
                d.contacts.clear();
            }
        });
        retain_targets(scope, document);
    }
    result
}
