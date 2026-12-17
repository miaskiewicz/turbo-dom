//! Node-only APIs retain their type checks and foreign-reference error order.
use super::*;

fn check(source: &str) {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html_checked(scope, "<!doctype html><body>");
    let source = v8::String::new(scope, source).unwrap();
    v8::tc_scope!(let scope, scope);
    let answer = v8::Script::compile(scope, source, None)
        .and_then(|code| code.run(scope))
        .unwrap_or_else(|| panic!("{}", scope.exception().unwrap().to_rust_string_lossy(scope)));
    assert!(answer.is_true());
    reset();
}

#[test]
fn incoming_node_contract_preserves_types_and_foreign_error_order() {
    check(
        r#"(() => {
      const error = (name, fn) => {try {fn()} catch(e) {if(e.name===name)return;throw e}throw Error('missing '+name)};
      const frame=document.createElement('iframe');document.body.append(frame);
      const other=frame.contentDocument, p=document.createElement('div'), foreign=other.createElement('span');
      let coerced=0;const fake={toString(){coerced++;return 'text'}};
      for(const value of ['text',null,42,fake,Object.create(Node.prototype)]) {
        error('TypeError',()=>p.appendChild(value));
        error('TypeError',()=>p.insertBefore(value,null));
        error('TypeError',()=>p.replaceChild(value,foreign));
      }
      if(coerced)throw Error('Node input must not stringify');
      error('HierarchyRequestError',()=>p.insertBefore(p,foreign));
      error('HierarchyRequestError',()=>p.replaceChild(p,foreign));
      error('NotFoundError',()=>p.insertBefore(document.createElement('span'),foreign));
      error('NotFoundError',()=>p.replaceChild(document.createElement('span'),foreign));
      error('TypeError',()=>p.insertAdjacentElement('bad',fake));
      error('TypeError',()=>p.insertAdjacentElement('beforeend',document.createTextNode('text')));
      const child=other.createElement('b');
      if(p.insertAdjacentElement('beforeend',child)!==child || child.ownerDocument!==document)throw Error('adopt element');
      const replacement=other.createElement('i');
      if(p.replaceChild(replacement,child)!==child || p.firstChild!==replacement)throw Error('replace identity');
      if(p.removeChild(replacement)!==replacement || replacement.parentNode!==null)throw Error('remove identity');
      if(coerced || p.childNodes.length)throw Error('unexpected effects');
      return true;
    })()"#,
    );
}

#[test]
fn incoming_node_contract_attribute_removal_retains_validated_identity() {
    check(
        r#"(() => {
      const error = (name, fn) => {try {fn()} catch(e) {if(e.name===name)return;throw e}throw Error('missing '+name)};
      const frame=document.createElement('iframe');document.body.append(frame);
      const element=document.createElement('div'), peer=document.createElement('div');
      const attribute=document.createAttribute('data-x');attribute.value='kept';element.setAttributeNode(attribute);
      const foreign=frame.contentDocument.createAttribute('data-x');
      for(const value of [null,1,{},Object.create(Attr.prototype)])error('TypeError',()=>element.removeAttributeNode(value));
      error('NotFoundError',()=>peer.removeAttributeNode(attribute));
      error('NotFoundError',()=>element.removeAttributeNode(foreign));
      if(attribute.ownerElement!==element || element.getAttribute('data-x')!=='kept')throw Error('failed removal mutated');
      if(element.removeAttributeNode(attribute)!==attribute || attribute.ownerElement!==null || attribute.value!=='kept')throw Error('detached attribute identity');
      error('NotFoundError',()=>element.removeAttributeNode(attribute));
      peer.setAttributeNode(attribute);
      if(peer.removeAttributeNode(attribute)!==attribute || attribute.ownerDocument!==document)throw Error('reuse identity');
      return true;
    })()"#,
    );
}
