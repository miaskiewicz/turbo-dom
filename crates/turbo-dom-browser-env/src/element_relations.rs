//! Invalidate explicit ARIA references on native attribute mutation, including Attr writes.
use super::*;

pub(super) fn attribute_node_changed(scope: &mut v8::PinScope, node: Handle) {
    let owner = with_tree(|tree| {
        let data = tree.attribute_data(node)?;
        if data.namespace.is_some() {
            return None;
        }
        Some((tree.attribute_owner(node)?, data.local_name.clone()))
    })
    .flatten();
    if let Some((owner, name)) = owner {
        let owner = wrap(scope, owner);
        attribute_changed(scope, owner, &name);
    }
}

pub(super) fn attribute_changed<'s>(
    scope: &mut v8::PinScope<'s, '_>,
    element: v8::Local<'s, v8::Object>,
    name: &str,
) {
    if name == "selected" {
        let none = v8::undefined(scope);
        select_element::move_hook(scope, element, "attribute", none.into());
    }
    if matches!(name, "href" | "target") {
        if let Some(handle) = handle_of(scope, element) {
            document_base::attribute_changed(handle, name);
        }
    }
    if matches!(name, "disabled" | "form" | "id") {
        element_internals::attribute_changed(scope, element, name);
    }
    file_inputs::attribute_changed(scope, element, name);
    image_data::canvas_attribute_changed(scope, element, name);
    if let Some(handle) = handle_of(scope, element) {
        script_state::attribute_changed(handle, name);
        form_checked_state::attribute_changed(handle, name);
        user_activation_gates::attribute_changed(scope, handle, name);
    }
    if name == "interestfor" {
        interest_invokers::attribute_changed(scope, element);
    }
    if name == "type" {
        selection::type_changed(scope, element);
    }
    if name == "src" {
        collection_records::image_source_changed(scope, element);
        html_media::attribute_changed(scope, element);
    }
    if !name.starts_with("aria-") && !matches!(name, "popovertarget" | "commandfor" | "interestfor")
    {
        return;
    }
    let Some(record) = collection_records::get(scope, element)
        .filter(|value| value.is_object())
        .and_then(|value| value.to_object(scope))
    else {
        return;
    };
    let key = v8::String::new(scope, "aria").unwrap();
    if !record.has_own_property(scope, key.into()).unwrap_or(false) {
        return;
    }
    let Some(references) = record
        .get(scope, key.into())
        .and_then(|value| value.to_object(scope))
    else {
        return;
    };
    // invariant: engine-built name, far below V8's string length limit
    let key = v8::String::new(scope, name).unwrap();
    references.delete(scope, key.into());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check_contract(source: &str) {
        super::super::tests::init_v8();
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        install(scope);
        let source = v8::String::new(scope, source).unwrap();
        v8::tc_scope!(let scope, scope);
        let result = v8::Script::compile(scope, source, None).and_then(|script| script.run(scope));
        let Some(result) = result else {
            let key = v8::String::new(scope, "stack").unwrap();
            panic!(
                "contract threw: {}",
                scope
                    .exception()
                    .and_then(|value| value.to_object(scope))
                    .and_then(|value| value.get(scope, key.into()))
                    .map(|value| value.to_rust_string_lossy(scope))
                    .unwrap_or_default()
            );
        };
        let value: serde_json::Value =
            serde_json::from_str(&result.to_rust_string_lossy(scope)).unwrap();
        for (name, value) in value.as_object().unwrap() {
            assert_eq!(*value, true, "{name}: {value}");
        }
        reset();
    }

    #[test]
    fn token_lists_have_cached_native_brands_live_indices_and_atomic_validation() {
        check_contract(
            r#"(()=>{
          const el=document.createElement('div');el.className=' a a\tb  c ';const list=el.classList;
          const identity=list===el.classList&&list instanceof DOMTokenList&&Object.prototype.toString.call(list)==='[object DOMTokenList]';
          const indices=Object.keys(list).join(',')==='0,1,2'&&list.length===3&&list[1]==='b'&&list.item(99)===null;
          const raw=list.value===' a a\tb  c '&&String(list)===el.className;
          let atomic=false,empty=false,whitespace=false,supports=false,brand=false;
          try{list.add('new','a b')}catch(e){whitespace=e.name==='InvalidCharacterError';atomic=el.className===' a a\tb  c ';}
          try{list.remove('')}catch(e){empty=e.name==='SyntaxError';}
          try{list.supports('a')}catch(e){supports=e instanceof TypeError;}
          try{DOMTokenList.prototype.add.call({},'a')}catch(e){brand=e instanceof TypeError;}
          const contains=!list.contains('')&&!list.contains('a b');
          const forced=list.toggle('b',undefined)===false&&list.value==='a c';
          const replace=list.replace('a','c')&&list.value==='c'&&!list.replace('missing','next');
          list.value='a b c';list.replace('a','c');const replaceOrder=list.value==='c b';
          el.classList='x x\ny';const assigned=list.value==='x x\ny'&&Array.from(list).join(',')==='x,y';
          el.setAttribute('class','later');const live=list[0]==='later'&&list.length===1;
          el.part='one two';const part=el.part===el.part&&el.part instanceof DOMTokenList&&el.getAttribute('part')==='one two';
          let argumentsValid=false;try{list.toggle()}catch(e){argumentsValid=e instanceof TypeError;}
          let third=true;list.forEach((value,index,owner)=>{third=third&&owner===list&&owner[index]===value;});
          const keys=Array.from(list.keys()).join(',')==='0'&&Array.from(list.entries()).map(pair=>pair.join(':')).join(',')==='0:later';
          return JSON.stringify({identity,indices,raw,atomic,empty,whitespace,supports,brand,contains,forced,replace,replaceOrder,assigned,live,part,argumentsValid,third,keys});
        })()"#,
        );
    }

    #[test]
    fn token_list_for_each_matches_array_prototype_and_live_iteration() {
        check_contract(
            r#"(()=>{
              const el=document.createElement('span');el.className='a b c';const list=el.classList;
              const descriptor=Object.getOwnPropertyDescriptor(DOMTokenList.prototype,'forEach');
              const identity=list.forEach===Array.prototype.forEach&&descriptor.writable&&descriptor.enumerable&&descriptor.configurable;
              const seen=[];list.forEach((v,i)=>{seen.push([v,i]);if(i===0){list.remove('b');list.add('d','e');}});
              const live=JSON.stringify(seen)==='[["a",0],["c",1],["d",2]]';
              const values=[];list.forEach.call({0:'x',2:'z',length:3},(v,i)=>values.push([v,i]));
              const generic=JSON.stringify(values)==='[["x",0],["z",2]]';
              let bad=false;try{list.forEach(null)}catch(e){bad=e instanceof TypeError;}
              return JSON.stringify({identity,live,generic,bad});
            })()"#,
        );
    }

    #[test]
    fn svg_anchor_rel_list_matches_chrome158() {
        check_contract(
            r#"(()=>{
              const n='http://www.w3.org/2000/svg',a=document.createElementNS(n,'a'),g=document.createElementNS(n,'g'),h=document.createElement('a');
              const d=Object.getOwnPropertyDescriptor(SVGAElement.prototype,'relList'),list=a.relList;
              const surface=a.constructor.name==='SVGAElement'&&a instanceof SVGGraphicsElement&&Object.prototype.toString.call(list)==='[object DOMTokenList]'&&list===a.relList&&g.relList===undefined&&d.enumerable&&d.configurable&&d.get.length===0&&d.set.length===1;
              a.relList='noopener noreferrer';const assign=a.getAttribute('rel')==='noopener noreferrer'&&list.length===2;
              list.add('external');const mutate=a.getAttribute('rel')==='noopener noreferrer external'&&list.supports('noopener')&&!list.supports('external');
              let brands=true;for(const value of [g,h,{}])try{d.get.call(value);brands=false}catch(e){brands=brands&&e instanceof TypeError;}
              const borrowed=d.get.call(a)===list;
              return JSON.stringify({surface,assign,mutate,brands,borrowed});
            })()"#,
        );
    }

    #[test]
    fn svg_anchor_rel_list_foreign_realm_and_adoption() {
        super::super::tests::init_v8();
        let isolate = &mut super::super::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let parent = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, parent);
        install_with_html_checked(scope, "<!doctype html><body>");
        let child = v8::Context::new(scope, Default::default());
        child.set_security_token(parent.get_security_token(scope));
        {
            let scope = &mut v8::ContextScope::new(scope, child);
            install_independent_html_checked(scope, "<!doctype html><body>");
        }
        let key = v8::String::new(scope, "child").unwrap();
        parent
            .global(scope)
            .set(scope, key.into(), child.global(scope).into());
        run_js_checked(
            scope,
            r#"(() => {
          const n='http://www.w3.org/2000/svg',a=child.document.createElementNS(n,'a');
          const own=Object.getOwnPropertyDescriptor(SVGAElement.prototype,'relList').get;
          const foreign=Object.getOwnPropertyDescriptor(child.SVGAElement.prototype,'relList').get;
          const list=own.call(a);if(list!==foreign.call(a))throw Error('foreign list identity');
          a.setAttribute('rel','noopener');const clone=a.cloneNode(false);
          if(own.call(clone).value!=='noopener')throw Error('clone lost rel');
          document.adoptNode(a);if(own.call(a)!==list||list.value!=='noopener')throw Error('adopt lost rel');
          Object.defineProperty(Element.prototype,'namespaceURI',{get(){throw Error('poison')}});
          Object.defineProperty(Element.prototype,'localName',{get(){throw Error('poison')}});
          if(own.call(a)!==list)throw Error('poisoned receiver check');
          let rejected=false;try{own.call(document.createElementNS(n,'g'))}catch(e){rejected=e instanceof TypeError}if(!rejected)throw Error('wrong brand');
        })()"#,
        );
        reset();
    }

    #[test]
    fn svg_anchor_rel_list_foreign_realm_survives_snapshot() {
        super::super::tests::init_v8();
        snapshot_blob().expect("browser environment snapshot");
        struct Restore(bool);
        impl Drop for Restore {
            fn drop(&mut self) {
                SNAPSHOT_PATH_FOR_TEST.with(|value| value.set(self.0));
            }
        }
        let _restore = Restore(SNAPSHOT_PATH_FOR_TEST.with(|value| value.replace(true)));
        svg_anchor_rel_list_foreign_realm_and_adoption();
    }

    #[test]
    fn token_list_replace_converts_both_arguments_before_validation() {
        check_contract(
            r#"(()=>{
          const list=document.createElement('i').classList;list.value='keep';
          const cases=[[' ','','SyntaxError'],['',' ','SyntaxError'],[' ','x','InvalidCharacterError'],['x',' ','InvalidCharacterError'],['x','','SyntaxError']];
          let precedence=true;for(const [a,b,want] of cases){let got;try{list.replace(a,b)}catch(e){got=e.name}if(got!==want)precedence=false;}
          const calls=[];let error;try{list.replace({toString(){calls.push('old');return ' '}},{toString(){calls.push('new');return ''}})}catch(e){error=e.name}
          let thrown=false;try{list.replace(' ',{toString(){throw new RangeError('new')}})}catch(e){thrown=e instanceof RangeError}
          return JSON.stringify({precedence,conversion:calls.join(',')==='old,new'&&error==='SyntaxError',thrown,atomic:list.value==='keep'});
        })()"#,
        );
    }

    #[test]
    fn aria_references_use_frozen_caches_and_native_attribute_invalidation() {
        check_contract(
            r#"(()=>{
          const el=document.createElement('div'),a=document.createElement('span'),b=document.createElement('span');a.id='a';b.id='b';document.body.append(el,a,b);
          const absent=el.ariaControlsElements===null&&el.ariaActiveDescendantElement===null;
          el.setAttribute('aria-controls','a missing b a');const refs=el.ariaControlsElements;
          const attribute=refs.map(node=>node.id).join(',')==='a,b,a'&&refs===el.ariaControlsElements&&Object.isFrozen(refs);
          const assigned=[b,a,b];el.ariaControlsElements=assigned;assigned.length=0;
          const explicit=el.getAttribute('aria-controls')===''&&el.ariaControlsElements.map(node=>node.id).join(',')==='b,a';
          el.setAttribute('aria-controls','');const reset=el.ariaControlsElements.length===0;
          el.ariaControlsElements=[a];el.getAttributeNode('aria-controls').value='';const attrValue=el.ariaControlsElements.length===0;
          el.ariaControlsElements=[a];el.getAttributeNode('aria-controls').nodeValue='';const nodeValue=el.ariaControlsElements.length===0;
          el.ariaControlsElements=[a];el.getAttributeNode('aria-controls').textContent='';const textContent=el.ariaControlsElements.length===0;
          el.ariaControlsElements=[a];document.adoptNode(el.getAttributeNode('aria-controls'));const attrAdopt=el.ariaControlsElements===null;
          el.ariaControlsElements=[a];el.setAttributeNS(null,'aria-controls','');const namespace=el.ariaControlsElements.length===0;
          el.ariaControlsElements=[a];const replacement=document.createAttribute('aria-controls');replacement.value='b';el.setAttributeNode(replacement);const attrNode=el.ariaControlsElements[0]===b;
          el.ariaControlsElements=null;const cleared=el.ariaControlsElements===null&&el.getAttribute('aria-controls')===null;
          let invalid=false;try{el.ariaControlsElements=[a,{}]}catch(e){invalid=e instanceof TypeError&&el.getAttribute('aria-controls')===null;}
          el.ariaActiveDescendantElement=b;const single=el.ariaActiveDescendantElement===b&&el.getAttribute('aria-activedescendant')==='';
          el.setAttribute('aria-activedescendant','a');const resetSingle=el.ariaActiveDescendantElement===a;
          a.remove();const live=el.ariaActiveDescendantElement===null;
          const aliases=['ariaActionsElements','ariaDescribedByElements','ariaDetailsElements','ariaErrorMessageElements','ariaFlowToElements','ariaLabelledByElements'].every(name=>{el[name]=[b];return el[name][0]===b&&Object.isFrozen(el[name]);});
          return JSON.stringify({absent,attribute,explicit,reset,attrValue,nodeValue,textContent,attrAdopt,namespace,attrNode,cleared,invalid,single,resetSingle,live,aliases});
        })()"#,
        );
    }

    #[test]
    fn aria_reference_scope_tracks_shadow_roots_detachment_and_reconnection() {
        check_contract(
            r#"(()=>{
          const parent=document.createElement('div'),target=document.createElement('span'),host=document.createElement('div');target.id='target';document.body.append(parent,target,host);
          const shadow=host.attachShadow({mode:'open'}),child=document.createElement('div'),inside=document.createElement('i');inside.id='inside';shadow.append(child,inside);
          child.ariaControlsElements=[target,inside];const ancestors=child.ariaControlsElements[0]===target&&child.ariaControlsElements[1]===inside;
          parent.ariaControlsElements=[inside];const descendant=parent.ariaControlsElements.length===0;
          child.setAttribute('aria-controls','target inside');const attributes=child.ariaControlsElements.length===1&&child.ariaControlsElements[0]===inside;
          const detached=document.createElement('b');parent.ariaControlsElements=[detached];const filtered=parent.ariaControlsElements.length===0;
          document.body.append(detached);const reconnected=parent.ariaControlsElements[0]===detached;
          detached.remove();const removed=parent.ariaControlsElements.length===0;
          child.ariaActiveDescendantElement=target;const oneAncestor=child.ariaActiveDescendantElement===target;
          parent.ariaActiveDescendantElement=inside;const oneDescendant=parent.ariaActiveDescendantElement===null;
          return JSON.stringify({ancestors,descendant,attributes,filtered,reconnected,removed,oneAncestor,oneDescendant});
        })()"#,
        );
    }
}
