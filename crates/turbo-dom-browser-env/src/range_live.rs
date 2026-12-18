//! Live boundaries follow native tree mutations without retaining collected ranges.
//!
//! Selection editor records (Chromium's `SelectionEditor` anchor/focus positions) share the
//! registry but follow Blink's own position rules: node insertion never shifts them, a text
//! split only moves positions inside the split node, and character-data changes that move
//! them notify the owning selection.
use super::*;
use std::rc::Rc;

struct Entry {
    record: v8::Weak<v8::Object>,
    /// Present for selection editor records: called after a data/split/merge change moved them.
    editor: Option<v8::Weak<v8::Function>>,
}

#[derive(Default)]
struct Records(RefCell<Vec<Entry>>);

#[derive(Clone, Copy, PartialEq)]
enum Change {
    Insert,
    Remove,
    Data,
    Split,
}

fn records(scope: &mut v8::PinScope) -> Rc<Records> {
    scope.get_slot::<Rc<Records>>().cloned().unwrap_or_else(|| {
        let records = Rc::new(Records::default());
        scope.set_slot(records.clone());
        records
    })
}

pub(super) fn register(scope: &mut v8::PinScope, record: v8::Local<v8::Object>) {
    let weak = v8::Weak::new(scope, record);
    records(scope).0.borrow_mut().push(Entry {
        record: weak,
        editor: None,
    });
}

/// Track a selection editor record whose start pair is the anchor and end pair the focus.
pub(super) fn register_editor(
    scope: &mut v8::PinScope,
    record: v8::Local<v8::Object>,
    notify: v8::Local<v8::Function>,
) {
    let weak = v8::Weak::new(scope, record);
    // The notifier is retained by its document's ownership graph, never by this registry.
    let Some(notify) = dom_ownership::helper_function(scope, notify) else {
        return;
    };
    records(scope).0.borrow_mut().push(Entry {
        record: weak,
        editor: Some(notify),
    });
}

/// The captured-function store name of the live records a snapshot carries.
const PERSISTED: &str = "range_live::Records";

/// Keep the current context's live records (the bootstrap registers the window
/// selection's editor record) where [`rehydrate`] finds them: the registry is an isolate
/// slot, which a startup snapshot does not carry (turbo-dom#249). Flat `[record, editor]`
/// pairs, `undefined` for a range record.
pub(super) fn persist(scope: &mut v8::PinScope) {
    let Some(records) = scope.get_slot::<Rc<Records>>().cloned() else {
        return;
    };
    let mut values: Vec<v8::Local<v8::Value>> = Vec::new();
    for entry in records.0.borrow().iter() {
        let Some(record) = entry.record.to_local(scope) else {
            continue;
        };
        let editor = match entry.editor.as_ref().and_then(|weak| weak.to_local(scope)) {
            Some(editor) => editor.into(),
            None => v8::undefined(scope).into(),
        };
        values.push(record.into());
        values.push(editor);
    }
    let array = v8::Array::new_with_elements(scope, &values);
    context_rehydrate::store(scope, PERSISTED, array.into());
}

/// Register again the live records [`persist`] kept, in a context deserialized from a
/// startup snapshot.
pub(super) fn rehydrate(scope: &mut v8::PinScope) {
    let context = scope.get_current_context();
    let Some(array) = context_rehydrate::store_object(scope, context)
        .and_then(|store| {
            let key = v8::String::new(scope, PERSISTED)?;
            store.get(scope, key.into())
        })
        .and_then(|value| v8::Local::<v8::Array>::try_from(value).ok())
    else {
        return;
    };
    for index in (0..array.length()).step_by(2) {
        let Some(record) = array
            .get_index(scope, index)
            .and_then(|value| v8::Local::<v8::Object>::try_from(value).ok())
        else {
            continue;
        };
        match array
            .get_index(scope, index + 1)
            .and_then(|value| v8::Local::<v8::Function>::try_from(value).ok())
        {
            Some(editor) => register_editor(scope, record, editor),
            None => register(scope, record),
        }
    }
}

pub(super) fn clear(isolate: &mut v8::Isolate) {
    isolate.remove_slot::<Rc<Records>>();
    selection::clear();
}

fn update(
    scope: &mut v8::PinScope,
    kind: Change,
    change: impl Fn(Handle, usize, bool) -> Option<(Handle, usize)>,
) {
    update_matching(scope, kind, |_, _| true, change);
}

fn update_matching(
    scope: &mut v8::PinScope,
    kind: Change,
    matches: impl Fn(Handle, bool) -> bool,
    change: impl Fn(Handle, usize, bool) -> Option<(Handle, usize)>,
) {
    let Some(records) = scope.get_slot::<Rc<Records>>().cloned() else {
        return;
    };
    let mut notify = Vec::new();
    let points = [
        (
            "startContainer",
            "startOffset",
            v8::String::new(scope, "startContainer").unwrap(),
            v8::String::new(scope, "startOffset").unwrap(),
        ),
        (
            "endContainer",
            "endOffset",
            v8::String::new(scope, "endContainer").unwrap(),
            v8::String::new(scope, "endOffset").unwrap(),
        ),
    ];
    let current_dom = DOM_ID.with(|id| id.get());
    {
        let mut entries = records.0.borrow_mut();
        entries.retain(|entry| !entry.record.is_empty());
        for entry in entries.iter() {
            let editor = entry.editor.is_some();
            if editor && kind == Change::Insert {
                continue;
            }
            let Some(record) = entry.record.to_local(scope) else {
                continue;
            };
            parser::read_parser_record(scope, record, None);
            let mut moved = false;
            for (container, offset, container_key, offset_key) in points {
                let Some(node) = record
                    .get(scope, container_key.into())
                    .and_then(|value| v8::Local::<v8::Object>::try_from(value).ok())
                else {
                    continue;
                };
                let owner = tagged_owner(scope, node);
                if dom_id_with_owner(scope, node, owner) != current_dom {
                    continue;
                }
                let Some(handle) = handle_with_owner(scope, node, owner) else {
                    continue;
                };
                if !matches(handle, editor) {
                    continue;
                }
                let position = record
                    .get(scope, offset_key.into())
                    .and_then(|value| value.uint32_value(scope))
                    .unwrap_or(0) as usize;
                if let Some((node, position)) = change(handle, position, editor) {
                    // Parser anchors follow their actual previous child, even if
                    // it was reparented away from this boundary's container.
                    if node == handle
                        && matches!(kind, Change::Insert | Change::Remove)
                        && parser::has_boundary(scope, record, offset)
                    {
                        continue;
                    }
                    let node = wrap(scope, node);
                    let position = v8::Number::new(scope, position as f64);
                    parser::clear_boundary(scope, record, offset);
                    set_prop(scope, record, container, node.into());
                    set_prop(scope, record, offset, position.into());
                    moved = true;
                }
            }
            if moved && kind != Change::Remove {
                if let Some(callback) = entry.editor.as_ref().and_then(|weak| weak.to_local(scope))
                {
                    notify.push(v8::Global::new(scope, callback));
                }
            }
        }
    }
    for callback in notify {
        let callback = v8::Local::new(scope, callback);
        let receiver = v8::undefined(scope);
        callback.call(scope, receiver.into(), &[]);
    }
}

pub(super) fn removing(scope: &mut v8::PinScope, node: Handle) {
    removing_inner(scope, node, false);
}

pub(super) fn removing_preserving_frames(scope: &mut v8::PinScope, node: Handle) {
    removing_inner(scope, node, true);
}

fn removing_inner(scope: &mut v8::PinScope, node: Handle, preserve_frames: bool) {
    parser::removing_anchor(scope, node);
    // Adjust any live NodeIterator's reference before the node leaves the tree (the single
    // pre-remove chokepoint; see dom_traversal.rs).
    dom_traversal::removing(scope, node);
    let Some((parent, index)) = with_tree(|tree| {
        let parent = tree.parent(node)?;
        let index = tree
            .children(parent)
            .iter()
            .position(|&child| child == node)?;
        Some((parent, index))
    })
    .flatten() else {
        return;
    };
    selection::textarea_children(scope, parent, false);
    selection::removing(scope, node);
    update(scope, Change::Remove, |container, offset, _| {
        let descendant = with_tree(|tree| {
            let mut current = Some(container);
            while let Some(handle) = current {
                if handle == node {
                    return true;
                }
                current = tree.parent(handle);
            }
            false
        })
        .unwrap_or(false);
        if descendant {
            Some((parent, index))
        } else if container == parent && offset > index {
            Some((parent, offset - 1))
        } else {
            None
        }
    });
    if !preserve_frames {
        frame_identity::removing(node);
    }
}

pub(super) fn inserting(scope: &mut v8::PinScope, parent: Handle, index: usize, count: usize) {
    update(scope, Change::Insert, |container, offset, _| {
        (container == parent && offset > index).then_some((container, offset + count))
    });
}

pub(super) fn replacing_data(
    scope: &mut v8::PinScope,
    node: Handle,
    offset: usize,
    count: usize,
    inserted: usize,
) {
    if let Some(parent) = with_tree(|tree| tree.parent(node)).flatten() {
        selection::textarea_children(scope, parent, false);
    }
    update_matching(
        scope,
        Change::Data,
        |container, _| container == node,
        |container, position, _| {
            if container != node || position <= offset {
                None
            } else if position <= offset.saturating_add(count) {
                Some((container, offset))
            } else {
                Some((container, position - count + inserted))
            }
        },
    );
}

pub(super) fn splitting(scope: &mut v8::PinScope, node: Handle, next: Handle, offset: usize) {
    let parent = with_tree(|tree| {
        let parent = tree.parent(node)?;
        let index = tree
            .children(parent)
            .iter()
            .position(|&child| child == node)?;
        Some((parent, index))
    })
    .flatten();
    // Blink's editor moves only positions inside the split node; parent offsets are insertions.
    update(scope, Change::Split, |container, position, editor| {
        if container == node && position > offset {
            // Detached splits do not insert the new node. The data truncation
            // leaves boundaries at the end of the original node.
            if parent.is_none() {
                Some((node, offset))
            } else {
                Some((next, position - offset))
            }
        } else if !editor
            && parent.is_some_and(|(parent, index)| container == parent && position > index)
        {
            Some((container, position + 1))
        } else {
            None
        }
    });
}

pub(super) fn replacing_children(scope: &mut v8::PinScope, node: Handle) {
    selection::textarea_children(scope, node, true);
    let children = with_tree(|tree| tree.children(node)).unwrap_or_default();
    // Reverse order keeps each removal's sibling index valid until the bulk edit.
    for child in children.into_iter().rev() {
        removing(scope, child);
    }
}

pub(super) fn merging_text(scope: &mut v8::PinScope, into: Handle, from: Handle, length: usize) {
    let position = with_tree(|tree| {
        let parent = tree.parent(from)?;
        let index = tree
            .children(parent)
            .iter()
            .position(|&node| node == from)?;
        Some((parent, index))
    })
    .flatten();
    update(scope, Change::Data, |container, offset, _| {
        if container == from {
            Some((into, offset + length))
        } else if position == Some((container, offset)) {
            Some((into, length))
        } else {
            None
        }
    });
}

pub(super) fn normalize(scope: &mut v8::PinScope, root: Handle) {
    let mut pending = Vec::new();
    if let Some(first) = with_tree(|tree| tree.first_child(root)).flatten() {
        pending.push((root, first));
    }
    while let Some((parent, current)) = pending.pop() {
        if scope.is_execution_terminating() {
            return;
        }
        if with_tree(|tree| tree.node_type_id(current)) != Some(3) {
            if let Some(next) = with_tree(|tree| tree.next_sibling(current)).flatten() {
                pending.push((parent, next));
            }
            if let Some(first) = with_tree(|tree| tree.first_child(current)).flatten() {
                pending.push((current, first));
            }
            continue;
        }
        let mut text = with_tree(|tree| tree.node_value_utf16(current))
            .flatten()
            .unwrap_or_default();
        if text.is_empty() {
            if let Some(next) = with_tree(|tree| tree.next_sibling(current)).flatten() {
                pending.push((parent, next));
            }
            removing(scope, current);
            with_tree_mut(|tree| tree.remove_child(parent, current));
            continue;
        }
        while let Some(next) = with_tree(|tree| tree.next_sibling(current)).flatten() {
            if scope.is_execution_terminating() {
                return;
            }
            if with_tree(|tree| tree.node_type_id(next)) != Some(3) {
                break;
            }
            let next_text = with_tree(|tree| tree.node_value_utf16(next))
                .flatten()
                .unwrap_or_default();
            if next_text.is_empty() {
                removing(scope, next);
                with_tree_mut(|tree| tree.remove_child(parent, next));
                continue;
            }
            let length = text.len();
            text.extend(next_text);
            merging_text(scope, current, next, length);
            with_tree_mut(|tree| tree.set_text_content_utf16(current, &text));
            removing(scope, next);
            with_tree_mut(|tree| tree.remove_child(parent, next));
        }
        if let Some(next) = with_tree(|tree| tree.next_sibling(current)).flatten() {
            pending.push((parent, next));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_removes_empty_text_before_merging_ranges() {
        // Chrome for Testing 158.0.8127.88, executable SHA-256 61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97.
        super::super::tests::init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_with_html_checked(scope, "<!doctype html><body></body>");
        crate::browser_env::run_js_checked(
            scope,
            r#"(()=>{
          const cases=[
            [['a',''],[[true,'parent',1,'parent',1]],['a'],[['childList',null,1]]],
            [['a','','b'],[[true,'text',1,'text',1]],['ab'],[['childList',null,1],['characterData','a',0],['childList',null,1]]],
            [['a','','','b'],[[true,'text',1,'text',1],[true,'text',1,'text',1]],['ab'],[['childList',null,1],['childList',null,1],['characterData','a',0],['childList',null,1]]],
            [['𝄞',''],[[true,'parent',1,'parent',1]],['𝄞'],[['childList',null,1]]],
            [['','a',''],[[true,'parent',0,'parent',0],[true,'parent',1,'parent',1]],['a'],[['childList',null,1],['childList',null,1]]]
          ];
          for(const [parts,expectedRanges,expectedChildren,expectedRecords] of cases){
            const div=document.createElement('div');for(const part of parts)div.append(document.createTextNode(part));
            const ranges=[...div.childNodes].filter(n=>!n.data).map(n=>{const r=document.createRange();r.setStartBefore(n);r.setEnd(n,0);return r});
            const observer=new MutationObserver(()=>{});observer.observe(div,{childList:true,characterData:true,subtree:true,characterDataOldValue:true});
            div.normalize();
            const actual=[ranges.map(r=>[r.collapsed,r.startContainer===div?'parent':'text',r.startOffset,r.endContainer===div?'parent':'text',r.endOffset]),[...div.childNodes].map(n=>n.data),observer.takeRecords().map(r=>[r.type,r.oldValue,r.removedNodes.length])];
            const expected=[expectedRanges,expectedChildren,expectedRecords];
            if(JSON.stringify(actual)!==JSON.stringify(expected))throw Error(JSON.stringify({parts,actual,expected}));
          }
        })()"#,
        );
        reset();
    }

    #[test]
    fn detached_split_clamps_ranges_and_attached_split_moves_them() {
        super::super::tests::init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_with_html_checked(scope, "<!doctype html><body></body>");
        let source = v8::String::new(scope, r#"(()=>{
          for(const attached of [false,true])for(const offset of [1,2,3]){
            const n=document.createTextNode('A\uD834\uDD1EBC');if(attached)document.body.append(n);
            const ranges=[[0,5],[offset,offset],[3,5]].map(([a,b])=>{const r=document.createRange();r.setStart(n,a);r.setEnd(n,b);return r});
            const next=n.splitText(offset);
            const actual=ranges.map(r=>[r.startContainer===n?'old':r.startContainer===next?'new':'other',r.startOffset,r.endContainer===n?'old':r.endContainer===next?'new':'other',r.endOffset]);
            const expected=attached?[["old",0,"new",5-offset],["old",offset,"old",offset],[offset===3?"old":"new",offset===3?3:3-offset,"new",5-offset]]:[["old",0,"old",offset],["old",offset,"old",offset],["old",offset,"old",offset]];
            if(JSON.stringify(actual)!==JSON.stringify(expected))throw Error(JSON.stringify({attached,offset,actual,expected}));
            if(attached){n.remove();next.remove()}
          }
          const n=document.createTextNode('abcd'),r=document.createRange();r.setStart(n,0);r.setEnd(n,4);
          const next=n.splitText({valueOf(){document.body.append(n);return 2}});
          if(r.startContainer!==n||r.endContainer!==next||r.endOffset!==2)throw Error('reentrant attachment');
          const fragment=document.createDocumentFragment(), f=document.createTextNode('abcd'),fr=document.createRange();fragment.append(f);fr.setStart(f,0);fr.setEnd(f,4);const fnext=f.splitText(2);if(fr.endContainer!==fnext||fr.endOffset!==2)throw Error('fragment parent');
          for(const attach of [false,true]){const n=document.createTextNode('abcd'),r=document.createRange(),other=document.implementation.createHTMLDocument('');r.setStart(n,0);r.setEnd(n,4);const next=n.splitText({valueOf(){other.adoptNode(n);if(attach)other.body.append(n);return 2}});if(n.data!=='ab'||next.data!=='cd'||n.ownerDocument!==other||next.ownerDocument!==other||r.startContainer!==n||r.endContainer!==(attach?next:n)||r.endOffset!==2)throw Error('reentrant adoption '+attach);}
          return true;
        })()"#).unwrap();
        let scope = std::pin::pin!(v8::TryCatch::new(scope));
        let scope = &mut scope.init();
        let result = v8::Script::compile(scope, source, None).and_then(|script| script.run(scope));
        if !result.is_some_and(|value| value.is_true()) {
            let error = scope
                .exception()
                .map(|value| value.to_rust_string_lossy(scope));
            panic!("split fixture failed: {error:?}");
        }
        reset();
    }

    #[test]
    fn live_boundaries_match_independent_chrome_mutation_control() {
        super::super::tests::init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_with_html_checked(scope, "<!doctype html><body></body>");
        let source = format!(
            "JSON.stringify({})",
            include_str!("range_live_probe.js")
                .trim()
                .trim_end_matches(';')
        );
        let source = v8::String::new(scope, &source).unwrap();
        v8::tc_scope!(let scope, scope);
        let value = v8::Script::compile(scope, source, None).and_then(|script| script.run(scope));
        let value = value.unwrap_or_else(|| {
            panic!(
                "Live Range collector: {:?}",
                scope
                    .exception()
                    .map(|error| error.to_rust_string_lossy(scope))
            )
        });
        let actual: serde_json::Value =
            serde_json::from_str(&value.to_rust_string_lossy(scope)).unwrap();
        let expected: serde_json::Value =
            serde_json::from_str(include_str!("range_live_chrome155.json")).unwrap();
        assert_eq!(actual, expected["result"]);
        reset();
    }

    #[test]
    fn private_boundaries_ignore_guest_getters() {
        super::super::tests::init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_with_html_checked(
            scope,
            "<!doctype html><body><p>abcdef</p></body>",
        );
        let source = v8::String::new(scope, r#"(()=>{
          const node=document.querySelector('p'),text=node.firstChild,range=document.createRange();range.setStart(text,2);range.setEnd(text,5);
          let hooks=0;const poison=()=>{hooks++;throw new Error('guest boundary hook')};
          for(const key of ['startContainer','endContainer','startOffset','endOffset'])Object.defineProperty(range,key,{get:poison,configurable:true});
          for(const key of ['parentNode','childNodes'])Object.defineProperty(text,key,{get:poison,configurable:true});
          text.insertData(1,'ZZ');node.removeChild(text);
          for(const key of ['startContainer','endContainer','startOffset','endOffset'])delete range[key];
          return hooks===0&&range.startContainer===node&&range.endContainer===node&&range.startOffset===0&&range.endOffset===0;
        })()"#).unwrap();
        v8::tc_scope!(let scope, scope);
        let result = v8::Script::compile(scope, source, None).and_then(|script| script.run(scope));
        assert!(
            result.is_some_and(|result| result.is_true()),
            "Private Range boundary update failed"
        );
        reset();
    }
    #[test]
    fn terminated_parser_range_setter_does_not_retain_invocation_state() {
        super::super::tests::init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_independent_html_checked(scope, "<!doctype html><body></body>");
        fn terminate(
            scope: &mut v8::PinScope,
            _: v8::FunctionCallbackArguments,
            _: v8::ReturnValue,
        ) {
            scope.terminate_execution();
        }
        let global = context.global(scope);
        bind_method(scope, global, "__terminateRange", terminate);
        crate::browser_env::run_js_checked(scope, "document.open();document.write('<body><p>a</p>');globalThis.heldRange=document.createRange();heldRange.selectNodeContents(document.body);document.write('<p>b');document.close();");
        {
            v8::tc_scope!(let scope, scope);
            let code = v8::String::new(
                scope,
                "heldRange.setStart(document.body,{valueOf(){__terminateRange();return 0;}})",
            )
            .unwrap();
            assert!(v8::Script::compile(scope, code, None)
                .unwrap()
                .run(scope)
                .is_none());
            assert!(scope.has_terminated());
            scope.cancel_terminate_execution();
            scope.reset();
        }
        crate::browser_env::run_js_checked(scope, "delete globalThis.heldRange;(()=>{const r=document.createRange();r.selectNodeContents(document.body);r.setStart(document.body,1);if(r.startOffset!==1)throw Error('range recovery');})()");
        scope.low_memory_notification();
        scope.low_memory_notification();
        let records = scope.get_slot::<Rc<Records>>().unwrap();
        assert!(records
            .0
            .borrow()
            .iter()
            .filter(|entry| entry.editor.is_none())
            .all(|entry| entry.record.is_empty()));
        reset();
    }

    #[test]
    fn live_registry_does_not_retain_unused_boundary_records() {
        super::super::tests::init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        crate::browser_env::install_with_html_checked(scope, "<!doctype html><body></body>");
        crate::browser_env::run_js_checked(
            scope,
            "(()=>{for(let i=0;i<100;i++)document.createRange();})()",
        );
        let records = scope.get_slot::<Rc<Records>>().cloned().unwrap();
        assert!(records
            .0
            .borrow()
            .iter()
            .any(|entry| !entry.record.is_empty()));
        scope.low_memory_notification();
        scope.low_memory_notification();
        // Selection editor records stay alive with the document's live Selection; only the
        // unused createRange boundary records must be released.
        assert!(records
            .0
            .borrow()
            .iter()
            .filter(|entry| entry.editor.is_none())
            .all(|entry| entry.record.is_empty()));
        reset();
    }

    #[test]
    fn borrowed_range_boundaries_follow_the_associated_foreign_tree() {
        super::super::tests::init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let main = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, main);
        crate::browser_env::install_with_html_checked(
            scope,
            "<!doctype html><body><p>main</p></body>",
        );
        let foreign = v8::Context::new(scope, Default::default());
        let foreign_range = {
            let scope = &mut v8::ContextScope::new(scope, foreign);
            crate::browser_env::install_independent_html_checked(
                scope,
                "<!doctype html><body><p>abcdef</p></body>",
            );
            let source = v8::String::new(scope, "(()=>{const r=document.createRange();r.setStart(document.querySelector('p').firstChild,2);r.setEnd(r.startContainer,5);return r;})()").unwrap();
            let range = v8::Script::compile(scope, source, None)
                .unwrap()
                .run(scope)
                .unwrap();
            v8::Global::new(scope, range)
        };
        let range = v8::Local::new(scope, foreign_range);
        let key = v8::String::new(scope, "foreignRange").unwrap();
        main.global(scope).set(scope, key.into(), range);
        let source = v8::String::new(scope, "(()=>{const own=document.createRange();own.selectNodeContents(document.querySelector('p').firstChild);const clone=Range.prototype.cloneRange.call(foreignRange);foreignRange.startContainer.insertData(1,'ZZ');return JSON.stringify({clone:[clone.startOffset,clone.endOffset,String(clone)],foreign:[foreignRange.startOffset,foreignRange.endOffset],own:String(own)});})()").unwrap();
        v8::tc_scope!(let scope, scope);
        let result = v8::Script::compile(scope, source, None).and_then(|script| script.run(scope));
        let result = result.unwrap_or_else(|| {
            panic!(
                "Foreign Range error: {:?}",
                scope
                    .exception()
                    .map(|error| error.to_rust_string_lossy(scope))
            )
        });
        let actual: serde_json::Value =
            serde_json::from_str(&result.to_rust_string_lossy(scope)).unwrap();
        assert_eq!(
            actual,
            serde_json::json!({"clone":[4,7,"cde"],"foreign":[4,7],"own":"main"})
        );
        reset();
    }
}

#[path = "range_parser.rs"]
mod parser;
pub(super) use parser::{
    clone_parser_record, prepare_parser, read_parser_record, refresh_parser_records,
};
