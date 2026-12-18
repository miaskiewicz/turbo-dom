use super::*;
use crate::browser_env::crate_surface::harness_tests::thrown;

#[test]
fn inert_initializer_uses_its_creation_realm_with_shared_embedder_ops() {
    tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    {
        v8::scope!(let scope, isolate);
        let main = v8::Context::new(scope, Default::default());
        let child = v8::Context::new(scope, Default::default());
        let main_function = {
            let scope = &mut v8::ContextScope::new(scope, main);
            let source = v8::String::new(scope, "(function mainInitializer(){})").unwrap();
            let value = v8::Script::compile(scope, source, None)
                .unwrap()
                .run(scope)
                .unwrap();
            v8::Local::<v8::Function>::try_from(value).unwrap()
        };
        let child_function = {
            let scope = &mut v8::ContextScope::new(scope, child);
            let source = v8::String::new(scope, "(function childInitializer(){})").unwrap();
            let value = v8::Script::compile(scope, source, None)
                .unwrap()
                .run(scope)
                .unwrap();
            v8::Local::<v8::Function>::try_from(value).unwrap()
        };
        let scope = &mut v8::ContextScope::new(scope, main);
        assert!(dom_implementation::set_initializer(scope, main_function));
        assert!(dom_implementation::set_initializer(scope, child_function));
        let name = v8::String::new(scope, "turbo.native.inert-document.initializer").unwrap();
        let key = v8::Private::for_api(scope, Some(name));
        assert!(main
            .global(scope)
            .get_private(scope, key)
            .unwrap()
            .strict_equals(main_function.into()));
        assert!(child
            .global(scope)
            .get_private(scope, key)
            .unwrap()
            .strict_equals(child_function.into()));
    }
}
#[test]
fn independent_factories_and_constructors_match_authored_chrome155_control() {
    tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope,isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_with_html_checked(
        scope,
        "<!doctype html><html><head></head><body></body></html>",
    );
    let probe = include_str!("dom_implementation_probe.js");
    let source = format!("JSON.stringify({})", probe.trim().trim_end_matches(';'));
    v8::tc_scope!(let scope,scope);
    let source = v8::String::new(scope, &source).unwrap();
    let result = v8::Script::compile(scope, source, None).and_then(|script| script.run(scope));
    let result = result
        .unwrap_or_else(|| panic!("factory probe failed: {}", thrown(scope.exception(), scope)));
    let result: serde_json::Value =
        serde_json::from_str(&result.to_rust_string_lossy(scope)).unwrap();
    let expected: serde_json::Value =
        serde_json::from_str(include_str!("dom_implementation_chrome155.json")).unwrap();
    assert_eq!(result, expected["result"]);
    reset();
}

#[test]
fn raw_parsed_html_without_interface_metadata_keeps_name_getters_exception_free() {
    tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope,isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_with_html_checked(
        scope,
        "<!doctype html><html><body></body></html>",
    );
    let doc = parse_html_document(
        scope,
        "<!doctype html><html><body><div id=x data-value=v>text</div></body></html>",
        false,
    );
    let name = v8::String::new(scope, "rawParsedDocument").unwrap();
    context.global(scope).set(scope, name.into(), doc.into());
    v8::tc_scope!(let scope,scope);
    let source=v8::String::new(scope,"(()=>{const doc=rawParsedDocument,node=doc.getElementById('x'),attribute=node.getAttributeNode('data-value');return doc.documentElement.nodeName==='HTML'&&node.tagName==='DIV'&&attribute.nodeName==='data-value'&&node.firstChild.nodeName==='#text';})()").unwrap();
    let result = v8::Script::compile(scope, source, None).and_then(|script| script.run(scope));
    assert!(
        result.is_some_and(|value| value.is_true()),
        "raw parsed record name read failed: {:?}",
        scope
            .exception()
            .map(|error| error.to_rust_string_lossy(scope))
    );
    reset();
}

#[test]
fn xml_element_case_namespaces_and_receivers_match_authored_chrome155_control() {
    tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope,isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_with_html_checked(
        scope,
        "<!doctype html><html><head></head><body></body></html>",
    );
    let probe = include_str!("xml_factory_elements_probe.js");
    let source = format!("JSON.stringify({})", probe.trim().trim_end_matches(';'));
    v8::tc_scope!(let scope,scope);
    let source = v8::String::new(scope, &source).unwrap();
    let result = v8::Script::compile(scope, source, None).and_then(|script| script.run(scope));
    let result = result
        .unwrap_or_else(|| panic!("factory probe failed: {}", thrown(scope.exception(), scope)));
    let result: serde_json::Value =
        serde_json::from_str(&result.to_rust_string_lossy(scope)).unwrap();
    let expected: serde_json::Value =
        serde_json::from_str(include_str!("xml_factory_elements_chrome155.json")).unwrap();
    assert_eq!(result, expected["result"]);
    reset();
}

#[test]
fn text_and_fragment_constructors_use_native_factories_and_preserve_subclass_semantics() {
    tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    crate::browser_env::install_with_html_checked(
        scope,
        "<!doctype html><html><head></head><body></body></html>",
    );
    let source = v8::String::new(scope, r#"(()=>{
      const descriptor=Object.getOwnPropertyDescriptor,documentText=Document.prototype.createTextNode,documentFragment=Document.prototype.createDocumentFragment;
      let hooks=0;const poison=()=>{hooks++;throw Error('public creation method')};
      Document.prototype.createTextNode=Document.prototype.createDocumentFragment=poison;
      document.createTextNode=document.createDocumentFragment=poison;
      try {
        const values=[new Text().data,new Text(undefined).data,new Text(null).data,new Text(42).data,new Text('a\ud800\udc00\ud800').data];
        if(JSON.stringify(values)!==JSON.stringify(['','','null','42','a\ud800\udc00\ud800']))throw Error('DOMString '+JSON.stringify(values));
        let calls=0;const converted=new Text({toString(){calls++;return 'converted'}});
        if(converted.data!=='converted'||calls!==1)throw Error('conversion');
        for(const operation of [()=>Text(),()=>DocumentFragment(),()=>new Text(Symbol('bad'))]){let name;try{operation()}catch(error){name=error.name}if(name!=='TypeError')throw Error('TypeError required')}
        class ChildText extends Text{}class ChildFragment extends DocumentFragment{}
        const text=new ChildText('child'),fragment=new ChildFragment(Symbol('ignored'));
        if(Object.getPrototypeOf(text)!==ChildText.prototype||!(text instanceof Text)||text.ownerDocument!==document||text.data!=='child'||Object.getPrototypeOf(fragment)!==ChildFragment.prototype||!(fragment instanceof DocumentFragment)||fragment.ownerDocument!==document||fragment.childNodes.length)throw Error('subclass');
        fragment.appendChild(text);document.body.appendChild(fragment);
        if(fragment.childNodes.length||text.parentNode!==document.body||hooks)throw Error('native nodes');
        for(const [constructor,parent] of [[Text,CharacterData],[DocumentFragment,Node],[ShadowRoot,DocumentFragment]])if(Object.getPrototypeOf(constructor)!==parent||constructor.prototype.constructor!==constructor||descriptor(constructor,'prototype').writable||constructor.length!==0)throw Error('constructor descriptor');
        return true;
      }finally{Document.prototype.createTextNode=documentText;Document.prototype.createDocumentFragment=documentFragment;delete document.createTextNode;delete document.createDocumentFragment;}
    })()"#).unwrap();
    v8::tc_scope!(let scope, scope);
    let result = v8::Script::compile(scope, source, None).and_then(|script| script.run(scope));
    assert!(result
        .unwrap_or_else(|| panic!("{}", scope.exception().unwrap().to_rust_string_lossy(scope)))
        .is_true());
    reset();
}

#[test]
fn borrowed_text_and_fragment_constructors_keep_their_creation_document() {
    tests::init_v8();
    let isolate = &mut crate::browser_env::tests::new_isolate();
    v8::scope!(let scope, isolate);
    let parent = v8::Context::new(scope, Default::default());
    {
        let scope = &mut v8::ContextScope::new(scope, parent);
        crate::browser_env::install_with_html_checked(scope, "<!doctype html><body>parent</body>");
    }
    let child = v8::Context::new(scope, Default::default());
    child.set_security_token(parent.get_security_token(scope));
    {
        let scope = &mut v8::ContextScope::new(scope, child);
        crate::browser_env::install_independent_html_checked(
            scope,
            "<!doctype html><body>child</body>",
        );
    }
    let scope = &mut v8::ContextScope::new(scope, parent);
    let global = parent.global(scope);
    let child_global = child.global(scope);
    set_prop(scope, global, "foreign", child_global.into());
    let source = v8::String::new(scope, r#"(()=>{
      const TextConstructor=foreign.Text,FragmentConstructor=foreign.DocumentFragment;
      foreign.Document.prototype.createTextNode=foreign.Document.prototype.createDocumentFragment=function(){throw Error('foreign public factory')};
      const text=new TextConstructor('foreign'),fragment=new FragmentConstructor();
      if(text.ownerDocument!==foreign.document||fragment.ownerDocument!==foreign.document||!(text instanceof foreign.Text)||text instanceof Text||!(fragment instanceof foreign.DocumentFragment)||fragment instanceof DocumentFragment)throw Error('creation realm');
      class LocalText extends Text{}class LocalFragment extends DocumentFragment{}
      const borrowed=Reflect.construct(TextConstructor,['borrowed'],LocalText),borrowedFragment=Reflect.construct(FragmentConstructor,[],LocalFragment);
      if(borrowed.ownerDocument!==foreign.document||borrowedFragment.ownerDocument!==foreign.document||Object.getPrototypeOf(borrowed)!==LocalText.prototype||Object.getPrototypeOf(borrowedFragment)!==LocalFragment.prototype||borrowed.data!=='borrowed')throw Error('new.target realm');
      return true;
    })()"#).unwrap();
    v8::tc_scope!(let scope, scope);
    let result = v8::Script::compile(scope, source, None).and_then(|script| script.run(scope));
    assert!(result
        .unwrap_or_else(|| panic!("{}", scope.exception().unwrap().to_rust_string_lossy(scope)))
        .is_true());
    reset();
}

/// The committed control names and pins its probe, and the collector writes exactly those
/// fields, so a recollected control stays comparable (it wrote "dom-implementation-probe.js"
/// and no probeSha256 while the control says "dom_implementation_probe.js").
#[test]
fn dom_implementation_collector_labels_its_control_like_the_committed_one() {
    use sha2::{Digest, Sha256};
    let probe = include_str!("dom_implementation_probe.js");
    let control: serde_json::Value =
        serde_json::from_str(include_str!("dom_implementation_chrome155.json")).unwrap();
    assert_eq!(control["fixture"], "dom_implementation_probe.js");
    assert_eq!(
        control["probeSha256"],
        format!("{:x}", Sha256::digest(probe.as_bytes()))
    );
    let collector = include_str!("../scripts/dom-implementation-chrome-control.mjs");
    assert!(collector.contains(r#"const probe = join(envSrc, "dom_implementation_probe.js");"#));
    assert!(collector.contains("fixture: basename(probe),"));
    assert!(collector.contains(
        r#"probeSha256: createHash("sha256").update(readFileSync(probe)).digest("hex"),"#
    ));
    assert!(!collector.contains("dom-implementation-probe.js"));
    let fields: Vec<&str> = control
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    let order = [
        "browser",
        "v8",
        "recordedAt",
        "fixture",
        "probeSha256",
        "effectiveExtensionFlags",
        "result",
    ];
    assert_eq!(fields.len(), order.len());
    let mut at = 0;
    for field in order {
        let found = collector[at..]
            .find(&format!("    {field}:"))
            .unwrap_or_else(|| panic!("collector writes {field} in the control's order"));
        at += found;
    }
}

#[test]
fn webidl_required_nullable_node_arguments_and_interface_shapes() {
    tests::init_v8();
    for mode in [DomConformance::Spec, DomConformance::Chrome158] {
        let isolate = &mut crate::browser_env::tests::new_isolate();
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        set_dom_conformance(scope, mode);
        install_with_html_checked(
            scope,
            "<!doctype html><html><head></head><body></body></html>",
        );
        let source = v8::String::new(scope, r#"(()=>{
          const throws=(operation)=>{try{operation()}catch(error){if(error instanceof TypeError)return;throw error}throw Error('missing TypeError')};
          for(const node of [document,document.createElement('div'),document.createTextNode('x'),document.createComment('x'),document.createAttribute('x'),document.createDocumentFragment()]){
            for(const name of ['isEqualNode','isSameNode']){
              throws(()=>node[name]());
              throws(()=>node[name]({}));throws(()=>node[name](new Proxy(node,{})));
              if(node[name](null)!==false||node[name](undefined)!==false||node[name](node)!==true)throw Error('nullable node argument');
              throws(()=>Reflect.apply(Node.prototype[name],{},[]));
            }
          }
          throws(()=>document.createTextNode());throws(()=>document.getElementById());
          if(document.createTextNode(undefined).data!=='undefined'||document.getElementById(undefined)!==null)throw Error('explicit undefined');
          const xml=document.implementation.createDocument(null,'root',null),cdata=xml.createCDATASection('cdata');
          if(Object.getPrototypeOf(CDATASection)!==Text||Object.getPrototypeOf(CDATASection.prototype)!==Text.prototype||!(cdata instanceof Text)||!(cdata instanceof CDATASection))throw Error('CDATA inheritance');
          if(Object.getOwnPropertyDescriptor(Event,'prototype').writable)throw Error('Event prototype writable');
          for(const name of ['timeout','any']){const d=Object.getOwnPropertyDescriptor(AbortSignal,name);if(!d.enumerable||!d.configurable||!d.writable||typeof d.value!=='function')throw Error('AbortSignal descriptor');}
          const event=new Event('test');if(!(event instanceof Event)||event.type!=='test')throw Error('Event construction');
          return true;
        })()"#).unwrap();
        v8::tc_scope!(let scope, scope);
        let result = v8::Script::compile(scope, source, None).and_then(|script| script.run(scope));
        assert!(result
            .unwrap_or_else(|| panic!("{}", thrown(scope.exception(), scope)))
            .is_true());
        reset();
    }
}

#[test]
fn borrowed_document_metadata_getters_reject_other_native_node_kinds() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html_checked(scope, "<!doctype html><body><p>keep</p>");
    v8::tc_scope!(let scope, scope);
    let source = v8::String::new(scope, r#"(() => {
      const nodes=[document.body,document.createTextNode('text'),document.createComment('comment'),document.createAttribute('attr'),document.createDocumentFragment()];
      let errors=0;
      for(const name of ['implementation','contentType','URL','documentURI','defaultView','characterSet','charset','inputEncoding']) {
        const getter=Object.getOwnPropertyDescriptor(Document.prototype,name).get;
        for(const node of nodes){try{getter.call(node);throw Error('accepted wrong node')}catch(error){if(error.name!=='TypeError')throw error;errors++}}
      }
      const inert=document.implementation.createHTMLDocument('good');
      return errors===40&&inert.title==='good'&&inert.contentType==='text/html'&&inert.defaultView===null&&document.body.textContent==='keep';
    })()"#).unwrap();
    let actual = v8::Script::compile(scope, source, None)
        .and_then(|script| script.run(scope))
        .unwrap_or_else(|| panic!("{}", thrown(scope.exception(), scope)));
    assert!(actual.is_true());
    reset();
}

#[test]
fn template_relocation_reports_host_initializer_failure_and_can_be_retried() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    install_independent_html_checked(scope, "<!doctype html><body>");
    let source = v8::String::new(scope, "globalThis.failInit=false;(function(){if(failInit)throw new TypeError('host initializer failed')})").unwrap();
    let initializer = v8::Script::compile(scope, source, None)
        .unwrap()
        .run(scope)
        .unwrap();
    assert!(set_inert_document_initializer(
        scope,
        v8::Local::<v8::Function>::try_from(initializer).unwrap()
    ));
    v8::tc_scope!(let scope, scope);
    let source = v8::String::new(scope, r#"(() => {
      const target=document.implementation.createHTMLDocument('target');
      const template=document.createElement('template');template.innerHTML='<b>keep</b>';
      const content=template.content,child=content.firstChild;
      failInit=true;let error;
      try{target.adoptNode(template)}catch(caught){error=caught.message}
      failInit=false;target.adoptNode(template);
      return JSON.stringify([error,template.ownerDocument===target,template.content===content,content.firstChild===child,child.textContent,content.ownerDocument!==document]);
    })()"#).unwrap();
    let actual = v8::Script::compile(scope, source, None)
        .and_then(|script| script.run(scope))
        .unwrap_or_else(|| panic!("{}", thrown(scope.exception(), scope)));
    assert_eq!(
        actual.to_rust_string_lossy(scope),
        r#"["host initializer failed",true,true,true,"keep",true]"#
    );
    reset();
}
