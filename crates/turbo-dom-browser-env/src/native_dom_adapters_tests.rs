//! Public test-window adapter regressions, including independent Chromium controls.
use super::*;
use sha2::Digest;

pub(super) fn evaluate(source: &str) -> String {
    evaluate_with("", source)
}

#[test]
fn standalone_location_matches_blank_document_and_history() {
    // Chrome for Testing 158.0.8127.88, executable SHA-256 61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97.
    assert_eq!(
        evaluate(
            r#"JSON.stringify((()=>{
      const base=[document.URL,document.documentURI,document.baseURI,String(location),location.href,location.origin,location.protocol,location.host,location.hostname,location.port,location.pathname,location.search,location.hash];
      const a=document.createElement('a');a.href='x';const relative=[a.getAttribute('href'),a.href];
      history.pushState({},'','#frag');
      const historyResult=[document.URL,document.documentURI,document.baseURI,String(location)];
      history.replaceState({},'','about:blank?x');
      const query=[document.URL,document.documentURI,document.baseURI,String(location)];
      const blocked=[];for(const value of ['/x','?y','about:srcdoc','about:blank/path']){try{history.pushState({},'',value)}catch(e){blocked.push(e.name)}}
      return {base,relative,historyResult,query,blocked};
    })())"#
        ),
        r#"{"base":["about:blank","about:blank","about:blank","about:blank","about:blank","null","about:","","","","blank","",""],"relative":["x","x"],"historyResult":["about:blank#frag","about:blank#frag","about:blank#frag","about:blank#frag"],"query":["about:blank?x","about:blank?x","about:blank?x","about:blank?x"],"blocked":["SecurityError","SecurityError","SecurityError","SecurityError"]}"#
    );
}

fn evaluate_with(prelude: &str, source: &str) -> String {
    evaluate_config(prelude, source, false)
}

fn evaluate_http(source: &str) -> String {
    evaluate_config("", source, true)
}

fn evaluate_http_with(prelude: &str, source: &str) -> String {
    evaluate_config(prelude, source, true)
}

fn evaluate_config(prelude: &str, source: &str, http: bool) -> String {
    tests::init_v8();
    let isolate = &mut if prelude.is_empty() {
        tests::new_isolate()
    } else {
        // A prelude configures globals before the browser bootstrap exists.
        tests::plain_isolate()
    };
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    v8::tc_scope!(let scope, scope);
    let code = v8::String::new(scope, prelude).unwrap();
    v8::Script::compile(scope, code, None)
        .unwrap()
        .run(scope)
        .unwrap();
    crate::browser_env::install_checked(scope);
    if http {
        event_handlers::install(scope, None, "http://localhost/");
        run_js_checked(scope, "Object.assign(location,{href:'http://localhost/',origin:'http://localhost',protocol:'http:',host:'localhost',hostname:'localhost',port:'',pathname:'/',search:'',hash:''})");
    }
    let code = v8::String::new(scope, source).unwrap();
    let result = v8::Script::compile(scope, code, None)
        .and_then(|script| script.run(scope))
        .unwrap_or_else(|| {
            panic!(
                "Native adapter failed: {}",
                scope.exception().unwrap().to_rust_string_lossy(scope)
            )
        });
    let result = result.to_rust_string_lossy(scope);
    reset();
    result
}

#[test]
fn dom_parser_parses_native_inert_html() {
    assert_eq!(
        evaluate(
            r#"(() => {
        const d = new DOMParser().parseFromString('<p>hi</p><script>globalThis.ran=true</script>', 'text/html');
        return [d.querySelector('p').textContent, d.contentType, d.defaultView,
            d.location, d !== document, globalThis.ran === undefined,
            d.querySelector('p').ownerDocument === d].join('|');
    })()"#
        ),
        "hi|text/html|||true|true|true"
    );
}

#[test]
fn dom_parser_xml_uses_the_existing_chrome156_control() {
    let probe = include_str!("xml_documents_probe.js");
    let actual: serde_json::Value = serde_json::from_str(&evaluate(&format!(
        "JSON.stringify({})",
        probe.trim().trim_end_matches(';')
    )))
    .unwrap();
    let control: serde_json::Value =
        serde_json::from_str(include_str!("xml_documents_chrome156.json")).unwrap();
    assert_eq!(actual, control["result"]);
}

#[test]
fn dom_parser_converts_arguments_and_checks_receivers() {
    assert_eq!(
        evaluate(
            r#"(() => {
        const parser = new DOMParser(), errors = [], order = [];
        for (const call of [
            () => DOMParser(),
            () => parser.parseFromString(''),
            () => parser.parseFromString('', 'TEXT/HTML'),
            () => parser.parseFromString(Symbol(), 'text/html'),
            () => parser.parseFromString('', Symbol()),
            () => parser.parseFromString.call({}, '', 'text/html')
        ]) { try { call(); } catch (e) { errors.push(e.name); } }
        parser.parseFromString({toString(){order.push('input');return '<p>ok</p>'}},
            {toString(){order.push('type');return 'text/html'}});
        return errors.join() + '|' + order.join() + '|' + Object.prototype.toString.call(parser);
    })()"#
        ),
        "TypeError,TypeError,TypeError,TypeError,TypeError,TypeError|input,type|[object DOMParser]"
    );
}

#[test]
fn dom_parser_inherits_relevant_document_url() {
    // Chrome for Testing 158.0.8127.88, SHA-256 61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97.
    assert_eq!(
        evaluate_http(
            r#"JSON.stringify((()=>{
      document.head.innerHTML='<base href="https://base.test/folder/">';
      const p=new DOMParser();
      return ['text/html','application/xml','text/xml','application/xhtml+xml','image/svg+xml'].map(t=>{
        const s=t==='text/html'?'<base href="https://other.test/x"><p>x</p>':t==='application/xhtml+xml'?'<html xmlns="http://www.w3.org/1999/xhtml"><head><base href="https://other.test/x"/></head><body/></html>':t==='image/svg+xml'?'<svg xmlns="http://www.w3.org/2000/svg"/>':'<root/>';
        const d=p.parseFromString(s,t);
        return [t,d.URL,d.documentURI,d.baseURI,d.cloneNode(false).baseURI];
      });
    })())"#
        ),
        r#"[["text/html","http://localhost/","http://localhost/","https://other.test/x","http://localhost/"],["application/xml","http://localhost/","http://localhost/","http://localhost/","http://localhost/"],["text/xml","http://localhost/","http://localhost/","http://localhost/","http://localhost/"],["application/xhtml+xml","http://localhost/","http://localhost/","https://other.test/x","http://localhost/"],["image/svg+xml","http://localhost/","http://localhost/","http://localhost/","http://localhost/"]]"#
    );
}

#[test]
fn dom_parser_url_follows_conversion_without_guest_getters() {
    assert_eq!(
        evaluate_http(
            r#"JSON.stringify((()=>{
      let reads=0;
      Object.defineProperty(document,'URL',{configurable:true,get(){reads++;throw Error('guest URL')}});
      Object.defineProperty(document,'baseURI',{configurable:true,get(){reads++;throw Error('guest base')}});
      const p=new DOMParser();
      const d=p.parseFromString({toString(){history.replaceState(null,'','/changed');return '<root/>'}},'application/xml');
      return [d.URL,d.baseURI,reads];
    })())"#
        ),
        r#"["http://localhost/changed","http://localhost/changed",0]"#
    );
}

#[test]
fn dom_parser_uses_its_child_realm_url() {
    assert_eq!(
        evaluate_http(
            r#"JSON.stringify((()=>{
      const frame=document.createElement('iframe');frame.src='http://localhost/child';document.body.append(frame);
      const child=frame.contentWindow;
      const a=new DOMParser().parseFromString('<root/>','application/xml');
      const b=new child.DOMParser().parseFromString('<root/>','application/xml');
      return [document.URL,child.document.URL,a.URL,b.URL];
    })())"#
        ),
        r#"["http://localhost/","http://localhost/child","http://localhost/","http://localhost/child"]"#
    );
}

#[test]
fn selector_svg_attribute_case_matches_chrome() {
    // Chrome for Testing 158.0.8127.88, SHA-256 61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97.
    assert_eq!(
        evaluate(
            r#"JSON.stringify((()=>{
      const s=document.createElementNS('http://www.w3.org/2000/svg','svg');s.setAttribute('viewBox','Upper');s.setAttribute('viewbox','lower');document.body.append(s);
      const x=new DOMParser().parseFromString('<svg xmlns="http://www.w3.org/2000/svg" viewBox="Upper" viewbox="lower"/>','image/svg+xml');
      return [s,x.documentElement].map(e=>['[viewBox]','[viewbox]','[VIEWBOX]','[viewBox=Upper]','[viewbox=Upper]','[viewBox=lower]','[viewbox=lower]'].map(q=>e.matches(q)));
    })())"#
        ),
        r#"[[true,true,true,true,true,false,false],[true,true,false,true,false,false,true]]"#
    );
}

#[test]
fn selector_svg_case_mutations_namespaces_and_adoption() {
    let source = format!(
        "JSON.stringify({})",
        include_str!("svg_selector_case_probe.js").trim()
    );
    assert_eq!(
        evaluate(&source),
        r#"{"single":[true,true],"initial":[true,true,true,true,true,false,true,true],"query":[1,0,0],"removed":[true,true,true,true,false,true,true,false],"readded":[true,true,true,true,false,true,true,false],"units":[true,false],"names":[[true,false,true,false,true,false,true,false],[true,false,true,false,true,false,true,false]],"style":"rgb(1, 2, 3)","xml":[true,false,true,false],"back":[true,true,true,true]}"#
    );
}

#[test]
fn create_document_name_errors_match_chrome() {
    // Chrome for Testing 158.0.8127.88, SHA-256 61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97.
    assert_eq!(
        evaluate(
            r#"JSON.stringify((()=>{
      const calls=[];
      for(const [ns,name] of [[null,'f::oo'],['urn:x','prefix::local'],[null,':foo'],[null,':foo bar'],['urn:x','foo:'],[null,'a:b:c'],['urn:x','xml:a:b']]) {
        try{document.implementation.createDocument(ns,name)}catch(e){calls.push([e.name,e.message])}
      }
      const order=[];try{document.implementation.createDocument({toString(){order.push('ns');return 'urn:x'}},{toString(){order.push('name');return 'foo:'}})}catch(e){order.push(e.name)}
      try{document.implementation.createDocument({toString(){order.push('ns2');return 'urn:x'}},{toString(){order.push('name2');return 'foo:'}},document.body)}catch(e){order.push(e.name)}
      try{document.implementation.createDocument('urn:x','a b:')}catch(e){order.push(e.name)}
      return {calls,order};
    })())"#
        ),
        r#"{"calls":[["InvalidCharacterError","Failed to execute 'createDocument' on 'DOMImplementation': The qualified name provided ('f::oo') has an empty local name."],["InvalidCharacterError","Failed to execute 'createDocument' on 'DOMImplementation': The qualified name provided ('prefix::local') has an empty local name."],["InvalidCharacterError","Failed to execute 'createDocument' on 'DOMImplementation': The qualified name provided (':foo') has an empty namespace prefix."],["InvalidCharacterError","Failed to execute 'createDocument' on 'DOMImplementation': The qualified name provided (':foo bar') has an empty namespace prefix."],["InvalidCharacterError","Failed to execute 'createDocument' on 'DOMImplementation': The qualified name provided ('foo:') has an empty local name."],["NamespaceError","Failed to execute 'createDocument' on 'DOMImplementation': The namespace URI provided ('') is not valid for the qualified name provided ('a:b:c')."],["NamespaceError","Failed to execute 'createDocument' on 'DOMImplementation': The namespace URI provided ('urn:x') is not valid for the qualified name provided ('xml:a:b')."]],"order":["ns","name","InvalidCharacterError","ns2","name2","TypeError","InvalidCharacterError"]}"#
    );
}

#[test]
fn dom_parser_cross_realm_brand_and_document() {
    // Chrome for Testing 158.0.8127.88, SHA-256 61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97.
    assert_eq!(
        evaluate_http(
            r#"JSON.stringify((()=>{
      const f=document.createElement('iframe');f.src='http://localhost/child';document.body.append(f);
      const w=f.contentWindow, pa=new DOMParser(), pb=new w.DOMParser(), mp=DOMParser.prototype.parseFromString, mc=w.DOMParser.prototype.parseFromString;
      const out=[[mp,pa],[mp,pb],[mc,pa],[mc,pb]].map(([m,p])=>{const d=m.call(p,'<root/>','application/xml');return [d.URL,Object.getPrototypeOf(d)===XMLDocument.prototype,Object.getPrototypeOf(d)===w.XMLDocument.prototype]});
      let traps=0;const invalid=[{},Object.create(pa),new Proxy(pa,{get(){traps++;throw Error('trap')},getPrototypeOf(){traps++;throw Error('trap')}})].map(x=>{try{mp.call(x,'<root/>','application/xml');return 'ok'}catch(e){return e.name}});
      const errors=[[mp,pb],[mc,pa]].map(([m,p])=>{try{m.call(p,Symbol(),'text/html')}catch(e){return [e instanceof TypeError,e instanceof w.TypeError]}});
      f.remove();const d=mp.call(pb,'<root/>','application/xml');
      const g=document.createElement('iframe');g.src='http://localhost/late';document.body.append(g);const z=g.contentWindow,q=new z.DOMParser(),zproto=z.XMLDocument.prototype;const late=mp.call(q,{toString(){g.remove();return '<root/>'}},'application/xml');
      return {out,invalid,traps,errors,retired:[d.URL,Object.getPrototypeOf(d)===w.XMLDocument.prototype],late:[late.URL,Object.getPrototypeOf(late)===zproto,document.URL]};
    })())"#
        ),
        r#"{"out":[["http://localhost/",true,false],["http://localhost/child",false,true],["http://localhost/",true,false],["http://localhost/child",false,true]],"invalid":["TypeError","TypeError","TypeError"],"traps":0,"errors":[[true,false],[false,true]],"retired":["http://localhost/child",true],"late":["http://localhost/late",true,"http://localhost/"]}"#
    );
}

#[test]
fn dom_implementation_cross_realm_factories() {
    // Chrome for Testing 158.0.8127.88, SHA-256 61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97.
    assert_eq!(
        evaluate_http(
            r#"JSON.stringify((()=>{
      const f=document.createElement('iframe');f.src='http://localhost/child';document.body.append(f);const w=f.contentWindow;
      const gp=Object.getOwnPropertyDescriptor(Document.prototype,'implementation').get,gc=Object.getOwnPropertyDescriptor(w.Document.prototype,'implementation').get;
      const p=gc.call(document),c=gp.call(w.document);
      const getter=[p===document.implementation,c===w.document.implementation,Object.getPrototypeOf(p)===DOMImplementation.prototype,Object.getPrototypeOf(c)===w.DOMImplementation.prototype];
      const xml=[[DOMImplementation.prototype.createDocument,p],[DOMImplementation.prototype.createDocument,c],[w.DOMImplementation.prototype.createDocument,p],[w.DOMImplementation.prototype.createDocument,c]].map(([m,i])=>{const d=m.call(i,null,'root');return [d.URL,Object.getPrototypeOf(d)===XMLDocument.prototype,Object.getPrototypeOf(d)===w.XMLDocument.prototype,d.documentElement.ownerDocument===d]});
      const html=[[DOMImplementation.prototype.createHTMLDocument,p],[DOMImplementation.prototype.createHTMLDocument,c],[w.DOMImplementation.prototype.createHTMLDocument,p],[w.DOMImplementation.prototype.createHTMLDocument,c]].map(([m,i])=>{const d=m.call(i,'x');return [Object.getPrototypeOf(d)===HTMLDocument.prototype,Object.getPrototypeOf(d)===w.HTMLDocument.prototype,d.title]});
      const dt=[[DOMImplementation.prototype.createDocumentType,p],[DOMImplementation.prototype.createDocumentType,c],[w.DOMImplementation.prototype.createDocumentType,p],[w.DOMImplementation.prototype.createDocumentType,c]].map(([m,i])=>{const d=m.call(i,'x','','');return [Object.getPrototypeOf(d)===DocumentType.prototype,Object.getPrototypeOf(d)===w.DocumentType.prototype,d.ownerDocument===document,d.ownerDocument===w.document]});
      const inert=w.document.implementation.createHTMLDocument('x'),ii=gp.call(inert),idoc=DOMImplementation.prototype.createDocument.call(ii,null,'root');
      return {getter,xml,html,dt,inert:[Object.getPrototypeOf(ii)===w.DOMImplementation.prototype,Object.getPrototypeOf(idoc)===w.XMLDocument.prototype,idoc.documentElement.ownerDocument===idoc]};
    })())"#
        ),
        r#"{"getter":[true,true,true,true],"xml":[["about:blank",true,false,true],["about:blank",false,true,true],["about:blank",true,false,true],["about:blank",false,true,true]],"html":[[true,false,"x"],[false,true,"x"],[true,false,"x"],[false,true,"x"]],"dt":[[true,false,true,false],[false,true,false,true],[true,false,true,false],[false,true,false,true]],"inert":[true,true,true]}"#
    );
}

#[test]
fn dom_implementation_cross_realm_ignores_guest_globals_and_survives_removal() {
    assert_eq!(
        evaluate_http(
            r#"JSON.stringify((()=>{
      const f=document.createElement('iframe');f.src='http://localhost/child';document.body.append(f);
      const w=f.contentWindow,doc=w.document,ip=w.DOMImplementation.prototype,xp=w.XMLDocument.prototype;let reads=0;
      Object.defineProperty(w,'DOMImplementation',{configurable:true,get(){reads++;throw Error('guest')}});
      Object.defineProperty(w,'XMLDocument',{configurable:true,get(){reads++;throw Error('guest')}});
      const getter=Object.getOwnPropertyDescriptor(Document.prototype,'implementation').get,i=getter.call(doc),log=[];
      const d=DOMImplementation.prototype.createDocument.call(i,{toString(){log.push('namespace');f.remove();return 'urn:x'}},{toString(){log.push('name');return 'root'}});
      const clone=d.cloneNode(true),again=getter.call(doc),late=DOMImplementation.prototype.createDocument.call(again,null,'root');
      return [Object.getPrototypeOf(i)===ip,Object.getPrototypeOf(d)===xp,Object.getPrototypeOf(clone)===xp,again===i,Object.getPrototypeOf(late)===xp,reads,d.documentElement.namespaceURI,log,document.URL];
    })())"#
        ),
        r#"[true,true,true,true,true,0,"urn:x",["namespace","name"],"http://localhost/"]"#
    );
}

#[test]
fn dom_parser_preserves_utf16_and_independent_document_ownership() {
    assert_eq!(
        evaluate(
            r#"(() => {
        const parser = new DOMParser();
        const a = parser.parseFromString('<p>\ud800</p>', 'text/html');
        const b = parser.parseFromString('<p>second</p>', 'text/html');
        const p = a.querySelector('p');
        const original = p.textContent.charCodeAt(0);
        b.body.appendChild(p);
        return [original, p.ownerDocument === b, a.querySelector('p') === null,
            document.querySelector('p') === null, p.textContent.charCodeAt(0)].join();
    })()"#
        ),
        "55296,true,true,true,55296"
    );
}

#[test]
fn window_history_updates_location_and_keeps_cloned_state() {
    assert_eq!(
        evaluate_http(
            r#"(() => {
        const state = {value: 1};
        history.replaceState(state, '', '/x?y=1');
        state.value = 2;
        const replaced = [location.href, location.search, history.state.value, history.length].join();
        history.pushState({value: 3}, '', '#next');
        return replaced + '|' + [location.href, location.hash, history.state.value,
            history.length, window.history === history].join();
    })()"#
        ),
        "http://localhost/x?y=1,?y=1,1,1|http://localhost/x?y=1#next,#next,3,2,true"
    );
}

#[test]
fn window_history_refuses_foreign_urls_and_uncloneable_state_atomically() {
    assert_eq!(evaluate_http(r#"(() => {
        history.replaceState({value:1}, '', '/safe');
        const errors = [];
        for (const call of [
            () => history.pushState({}, '', 'https://elsewhere.invalid/x'),
            () => history.replaceState({}, '', 'http://user@localhost/x'),
            () => history.pushState({}, '', 'http://['),
            () => history.pushState(() => {}, '', '/bad'),
            () => history.replaceState(Symbol(), '', '/bad'),
            () => history.pushState({}),
            () => history.pushState.call({}, {}, '', '/bad'),
            () => new History()
        ]) { try { call(); } catch (e) { errors.push(e.name); } }
        const cyclic = {map:new Map([['x',1]])}; cyclic.self = cyclic;
        history.pushState(cyclic, '');
        const state = history.state;
        return [errors.join(),location.pathname,history.length,state !== cyclic,
            state.self === state,state.map.get('x'),state === history.state].join('|');
    })()"#), "SecurityError,SecurityError,SecurityError,DataCloneError,DataCloneError,TypeError,TypeError,TypeError|/safe|2|true|true|1|true");
}

#[test]
fn window_history_traversal_is_queued_and_discards_forward_entries() {
    assert_eq!(
        evaluate_http_with(
            "globalThis.tasks=[];globalThis.setTimeout=function(callback){tasks.push(callback)};",
            r#"(() => {
            const events=[];
            addEventListener('popstate',e=>events.push('pop:'+e.state.n));
            addEventListener('hashchange',e=>events.push('hash:'+e.oldURL.endsWith('#two')+':'+e.newURL.endsWith('#one')));
            history.replaceState({n:0}, '', '/');
            history.pushState({n:1}, '', '#one');
            history.pushState({n:2}, '', '#two');
            history.back();
            const synchronous=history.state.n;
            while(tasks.length)tasks.shift()();
            const back=history.state.n;
            history.pushState({n:3}, '', '#three');
            history.forward();
            while(tasks.length)tasks.shift()();
            history.scrollRestoration='manual';
            history.scrollRestoration='invalid';
            return [synchronous,back,history.state.n,history.length,
                history.scrollRestoration,events.join()].join('|');
        })()"#,
        ),
        "2|1|3|3|manual|pop:1,hash:true:true"
    );
}

#[test]
fn window_history_keeps_embedder_navigation_objects() {
    assert_eq!(evaluate_with(
        "globalThis.location={href:'https://example.invalid/'};globalThis.history={host:true};",
        "[location.href,history.host,typeof globalThis.__historyURL,typeof globalThis.__historyClone].join()",
    ), "https://example.invalid/,true,undefined,undefined");
}

#[test]
fn standalone_install_keeps_host_location_identity_and_values() {
    assert_eq!(evaluate_with(
        "globalThis.hostLocation={href:'https://example.test/a',origin:'https://example.test',custom:17};globalThis.location=hostLocation;",
        "JSON.stringify([location===hostLocation,location.href,location.origin,location.custom])",
    ), r#"[true,"https://example.test/a","https://example.test",17]"#);
}

#[test]
fn window_history_reports_missing_navigation_host() {
    assert_eq!(
        evaluate(
            r#"(() => {
        const errors=[];
        for(const call of [()=>history.go(),()=>history.back()]){
            try{call()}catch(e){errors.push(e.name)}
        }
        return errors.join();
    })()"#
        ),
        "NotSupportedError,NotSupportedError"
    );
}

#[test]
fn native_dom_adapters_match_independent_chromium159_control() {
    let probe = include_str!("native_dom_adapters_probe.js");
    let control: serde_json::Value =
        serde_json::from_str(include_str!("native_dom_adapters_chrome159.json")).unwrap();
    assert_eq!(control["browser"], "159.0.8154.6");
    assert_eq!(
        control["probeSha256"],
        format!("{:x}", sha2::Sha256::digest(probe.as_bytes()))
    );
    let actual: serde_json::Value = serde_json::from_str(&evaluate_http(&format!(
        "JSON.stringify({})",
        probe.trim().trim_end_matches(';')
    )))
    .unwrap();
    assert_eq!(actual, control["result"]);
}

#[test]
fn dom_parser_keeps_an_existing_embedder_parser() {
    assert_eq!(evaluate_with(
        "globalThis.DOMParser=function HostParser(){};DOMParser.prototype.parseFromString=function(){return 'host'};",
        "new DOMParser().parseFromString('x','text/html')",
    ), "host");
}

#[test]
fn host_can_replace_default_navigation_and_parser_after_install() {
    assert_eq!(
        evaluate(
            r#"(() => {
        const host={navigation:true};
        Object.defineProperty(globalThis,'history',{value:host,configurable:true});
        Object.defineProperty(globalThis,'DOMParser',{value:function HostParser(){},configurable:true});
        return [history===host,DOMParser.name].join();
    })()"#
        ),
        "true,HostParser"
    );
}

#[test]
fn history_traversal_restores_serialized_state_after_guest_mutation() {
    let control: serde_json::Value =
        serde_json::from_str(include_str!("native_dom_adapters_chrome159.json")).unwrap();
    assert_eq!(control["traversal"], serde_json::json!([0, 1]));
    assert_eq!(
        evaluate_http_with(
            "globalThis.tasks=[];globalThis.setTimeout=function(callback){tasks.push(callback)};",
            r#"(() => {
            history.replaceState({n:0}, '', '/');
            history.pushState({n:1}, '', '#one');
            history.state.n=99;
            history.back();
            while(tasks.length)tasks.shift()();
            const back=history.state.n;
            history.forward();
            while(tasks.length)tasks.shift()();
            return [back,history.state.n].join();
        })()"#,
        ),
        "0,1"
    );
}

#[test]
fn dom_parser_inert_location_is_null_and_brand_checked() {
    assert_eq!(
        evaluate(
            r#"(() => {
        const parsed=new DOMParser().parseFromString('<p>hi</p>','text/html');
        const descriptor=Object.getOwnPropertyDescriptor(parsed,'location');
        const errors=[];
        for(const call of [()=>{parsed.location='https://elsewhere.invalid/'},()=>descriptor.get.call({}),()=>descriptor.set.call({},'/bad')]){
            try{call()}catch(e){errors.push(e.name)}
        }
        return [parsed.location===null,descriptor.configurable,descriptor.enumerable,errors.join()].join('|');
    })()"#
        ),
        "true|false|true|TypeError,TypeError,TypeError"
    );
}

#[test]
fn complete_html_parser_matrix_matches_chrome158() {
    let bytes = include_bytes!("../tests/fixtures/html_parser_matrix_chrome158.json");
    assert_eq!(
        format!("{:x}", sha2::Sha256::digest(bytes)),
        "0112badd5358691b5fc8820296999d355dfb1a395a4eae7e172c76ed9fb4e8a8"
    );
    let control: serde_json::Value = serde_json::from_slice(bytes).unwrap();
    assert_eq!(control["chrome"], "158.0.8127.108");
    let rows = control["documents"].as_array().unwrap();
    assert_eq!(rows.len(), 200);
    let inputs: Vec<_> = rows
        .iter()
        .map(|row| {
            serde_json::json!({
                "id": row["id"], "html": row["html"], "context": row["context"]
            })
        })
        .collect();
    let source = format!(
        "JSON.stringify(({})({}))",
        include_str!("../tests/fixtures/html_parser_matrix.js")
            .trim()
            .trim_end_matches(';'),
        serde_json::to_string(&inputs).unwrap()
    );
    let actual: serde_json::Value = serde_json::from_str(&evaluate(&source)).unwrap();
    let actual = actual.as_array().unwrap();
    assert_eq!(actual.len(), rows.len());
    for (got, expected) in actual.iter().zip(rows) {
        assert_eq!(got["id"], expected["id"]);
        assert_eq!(got["dump"], expected["dump"], "{}", expected["id"]);
        assert_eq!(
            got["compatMode"], expected["compatMode"],
            "{}",
            expected["id"]
        );
    }
}

#[test]
fn inert_document_location_and_constructor_metadata_match_chrome158() {
    assert_eq!(
        evaluate(
            r#"JSON.stringify((()=>{
      const docs=[new Document(),document.implementation.createHTMLDocument(),document.implementation.createDocument(null,'root'),new DOMParser().parseFromString('<p>x</p>','text/html')];
      const out=docs.map(d=>{const desc=Object.getOwnPropertyDescriptor(d,'location');let set,brand;try{desc.set.call(d,Symbol())}catch(e){set=e.name}try{desc.get.call({})}catch(e){brand=e.name}return [d.location,desc.enumerable,desc.configurable,desc.get.name,desc.set.name,set,brand]});
      const d=docs[0];return [out,[d.URL,d.documentURI,d.compatMode,d.characterSet,d.contentType,d.createElement('DIV').localName,d.createElement('a').constructor.name]];
    })())"#
        ),
        r#"[[[null,true,false,"get location","set location","TypeError","TypeError"],[null,true,false,"get location","set location","TypeError","TypeError"],[null,true,false,"get location","set location","TypeError","TypeError"],[null,true,false,"get location","set location","TypeError","TypeError"]],["about:blank","about:blank","CSS1Compat","UTF-8","application/xml","DIV","Element"]]"#
    );
}

#[test]
fn xml_document_elements_keep_their_namespace_interfaces() {
    assert_eq!(
        evaluate(
            r#"JSON.stringify((()=>{
      const xml=new Document();const html=document.implementation.createHTMLDocument();
      return ['a','input','canvas','iframe'].map(name=>{const x=xml.createElement(name),h=html.createElement(name);return [x.namespaceURI,x.constructor.name,Object.hasOwn(x,'contentWindow'),h.namespaceURI,h.constructor.name]});
    })())"#
        ),
        r#"[[null,"Element",false,"http://www.w3.org/1999/xhtml","HTMLAnchorElement"],[null,"Element",false,"http://www.w3.org/1999/xhtml","HTMLInputElement"],[null,"Element",false,"http://www.w3.org/1999/xhtml","HTMLCanvasElement"],[null,"Element",false,"http://www.w3.org/1999/xhtml","HTMLIFrameElement"]]"#
    );
}

#[test]
fn cloned_documents_are_independent_genuine_documents() {
    assert_eq!(
        evaluate(
            r#"JSON.stringify((()=>{const doc=document.implementation.createHTMLDocument('x');doc.body.innerHTML='<div id=x>text</div>';const deep=doc.cloneNode(true),shallow=doc.cloneNode(false);const xml=new Document(),xmlClone=xml.cloneNode();return [deep.nodeType,deep.constructor.name,deep.contentType,deep.URL,deep.defaultView,deep.location,deep.body.firstChild.ownerDocument===deep,deep.body.textContent,shallow.nodeType,shallow.firstChild,xmlClone.constructor.name,xmlClone.contentType,xmlClone.firstChild,doc.body.firstChild!==deep.body.firstChild]})())"#
        ),
        r#"[9,"HTMLDocument","text/html","about:blank",null,null,true,"text",9,null,"Document","application/xml",null,true]"#
    );
}

#[test]
fn cloned_document_stream_attaches_shadow_during_split_writes() {
    assert_eq!(
        evaluate(
            r#"JSON.stringify((()=>{const d=document.cloneNode();
      d.write('<div id=host><template shadowrootmode=open shadowrootclonable>');
      const h=d.getElementById('host'), root=h.shadowRoot;
      const first=!!root && root.clonable && root.childNodes.length===0;
      d.write('<span>inside</span></template><i>light</i></div>'); d.close();
      const clone=h.cloneNode(true);
      return [first,root.textContent,h.textContent,clone.shadowRoot.textContent,root.ownerDocument===d];})())"#
        ),
        r#"[true,"inside","light","inside",true]"#
    );
}

#[test]
fn legacy_directory_and_font_interfaces_match_chrome158() {
    assert_eq!(
        evaluate(
            r#"JSON.stringify((()=>{const dir=document.createElement('dir'),font=document.createElement('font');
      const surfaces=[dir.constructor.name,font.constructor.name,dir instanceof HTMLDirectoryElement,font instanceof HTMLFontElement];
      const names=[Object.getOwnPropertyNames(HTMLDirectoryElement.prototype),Object.getOwnPropertyNames(HTMLFontElement.prototype)];
      dir.compact=true;const yes=dir.getAttribute('compact')===''&&dir.compact;dir.compact=false;
      font.color=null;font.face=null;font.size=null;
      const reflected=[font.getAttribute('color'),font.getAttribute('face'),font.getAttribute('size')];
      let errors=0;for(const [proto,name] of [[HTMLDirectoryElement.prototype,'compact'],[HTMLFontElement.prototype,'color'],[HTMLFontElement.prototype,'face'],[HTMLFontElement.prototype,'size']]){
        const desc=Object.getOwnPropertyDescriptor(proto,name);if(desc.enumerable&&desc.configurable&&desc.get.length===0&&desc.set.length===1)errors++;
        try{desc.get.call(document.createElement('span'))}catch(e){if(e.name==='TypeError')errors++}
        try{desc.set.call(name==='compact'?dir:font)}catch(e){if(e.name==='TypeError')errors++}
      }
      let constructors=0;for(const C of [HTMLDirectoryElement,HTMLFontElement])try{new C()}catch(e){if(e.name==='TypeError')constructors++}
      const frame=document.createElement('iframe');document.body.append(frame);const foreign=frame.contentDocument.createElement('font');
      const adopted=document.adoptNode(foreign);return [surfaces,names,yes,!dir.compact,reflected,errors,constructors,adopted instanceof frame.contentWindow.HTMLFontElement,adopted instanceof HTMLFontElement];})())"#,
        ),
        r#"[["HTMLDirectoryElement","HTMLFontElement",true,true],[["compact","constructor"],["color","face","size","constructor"]],true,true,["","null","null"],12,2,true,false]"#
    );
}

#[test]
fn cloned_nodes_ignore_source_instance_prototype() {
    assert_eq!(
        evaluate(
            r#"JSON.stringify((()=>{let calls=0;customElements.define('x-clone-probe',class extends HTMLElement{constructor(){super();calls++}});
      const frame=document.createElement('iframe');document.body.append(frame);
      const nodes=[document.createElement('hi'),document.createElement('input'),document.createTextNode('hi'),
        document.createElementNS('http://www.w3.org/2000/svg','rect'),document.createAttribute('a'),
        document.createElement('x-clone-probe'),frame.contentDocument.createElement('input')];
      const values=nodes.map(node=>{const proto=Object.getPrototypeOf(node),fake=Object.create(proto);Object.setPrototypeOf(node,fake);
        const copy=Node.prototype.cloneNode.call(node,true);return [Object.getPrototypeOf(copy)===proto,!fake.isPrototypeOf(copy),copy.ownerDocument===node.ownerDocument];});
      const input=nodes[1], clone=Node.prototype.cloneNode.call(input);clone.type='date';clone.value='bad';
      return [values,calls,clone.value];})())"#,
        ),
        r#"[[[true,true,true],[true,true,true],[true,true,true],[true,true,true],[true,true,true],[true,true,true],[true,true,true]],2,""]"#
    );
}

#[test]
fn cloned_document_ignores_changed_instance_prototype() {
    assert_eq!(
        evaluate(
            r#"JSON.stringify((()=>{const html=document.implementation.createHTMLDocument();
      const xml=document.implementation.createDocument(null,'root');const plain=new Document();
      const clone=Node.prototype.cloneNode; const poison={};
      Object.setPrototypeOf(html,poison);Object.setPrototypeOf(xml,poison);Object.setPrototypeOf(plain,poison);
      return [Object.getPrototypeOf(clone.call(html))===HTMLDocument.prototype,
       Object.getPrototypeOf(clone.call(xml))===XMLDocument.prototype,
       Object.getPrototypeOf(clone.call(plain))===Document.prototype];})())"#
        ),
        r#"[true,true,true]"#
    );
}

#[test]
fn cloned_document_stream_accepts_case_insensitive_shadow_modes() {
    assert_eq!(
        evaluate(
            r#"JSON.stringify((()=>{const d=document.cloneNode();
      d.write('<div id=a><template shadowrootmode=OPEN>open</template></div><div id=b><template shadowrootmode=Closed>closed</template></div>');
      return [d.getElementById('a').shadowRoot.textContent,d.getElementById('b').shadowRoot];})())"#
        ),
        r#"["open",null]"#
    );
}

#[test]
fn cloned_document_uses_source_realm() {
    assert_eq!(
        evaluate(
            r#"JSON.stringify((()=>{const f=document.createElement('iframe');document.body.append(f);
      const w=f.contentWindow, d=f.contentDocument;
      const sources=[d,d.implementation.createHTMLDocument(),d.implementation.createDocument(null,'root'),new w.Document()];
      const prototypes=[w.HTMLDocument.prototype,w.HTMLDocument.prototype,w.XMLDocument.prototype,w.Document.prototype];
      return sources.map((source,i)=>{Object.setPrototypeOf(source,{});const clone=Node.prototype.cloneNode.call(source);
        return [Object.getPrototypeOf(clone)===prototypes[i],clone instanceof w.Document,clone instanceof Document];});})())"#
        ),
        r#"[[true,true,false],[true,true,false],[true,true,false],[true,true,false]]"#
    );
}

#[test]
fn cloned_document_stream_keeps_source_capability_distinct() {
    assert_eq!(
        evaluate(
            r#"JSON.stringify((()=>{const sources=[document.implementation.createHTMLDocument(),new DOMParser().parseFromString('<p>x</p>','text/html')];
      const states=sources.map(d=>{const clone=d.cloneNode(), html='<div id=h><template shadowrootmode=open>x</template></div>';
        let error='';try{d.write(html)}catch(e){error=e.name} clone.write(html);
        return [error,d.getElementById('h')?.shadowRoot===null,clone.getElementById('h').shadowRoot.textContent];});
      const xml=new Document();let a='',b='';try{xml.write('x')}catch(e){a=e.name}try{xml.cloneNode().write('x')}catch(e){b=e.name}
      return [states,a,b];})())"#
        ),
        r#"[[["NotSupportedError",true,"x"],["NotSupportedError",true,"x"]],"InvalidStateError","InvalidStateError"]"#
    );
}

#[test]
fn xml_window_preserves_xml_document_and_encoding() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    assert!(crate::browser_env::install_independent_xml_checked(
        scope,
        "<?xml version=\"1.0\"?><Root xmlns=\"urn:test\"><Child><![CDATA[hi]]></Child></Root>",
        "application/xml",
        "windows-1252"
    )
    .unwrap());
    let script = v8::String::new(scope, r#"JSON.stringify([document instanceof XMLDocument,document.contentType,document.characterSet,document.defaultView===window,document.documentElement.nodeName,document.documentElement.namespaceURI,document.documentElement.firstChild.firstChild.nodeType,document.createElement('x').namespaceURI])"#).unwrap();
    let result = v8::Script::compile(scope, script, None)
        .unwrap()
        .run(scope)
        .unwrap()
        .to_rust_string_lossy(scope);
    assert_eq!(
        result,
        r#"[true,"application/xml","windows-1252",true,"Root","urn:test",4,null]"#
    );
    reset();
}

#[test]
fn xml_window_realizes_html_template_contents() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    assert!(crate::browser_env::install_independent_xml_checked(scope, "<html xmlns=\"http://www.w3.org/1999/xhtml\"><template><b/></template><div><template shadowrootmode=\"open\"><i/></template></div></html>", "application/xhtml+xml", "UTF-8").unwrap());
    let script=v8::String::new(scope,r#"JSON.stringify((()=>{const t=document.querySelector('template'),h=document.querySelector('div');return [t.constructor.name,t.childNodes.length,t.content.childNodes.length,h.shadowRoot,h.firstChild.content.childNodes.length]})())"#).unwrap();
    let result = v8::Script::compile(scope, script, None)
        .unwrap()
        .run(scope)
        .unwrap()
        .to_rust_string_lossy(scope);
    assert_eq!(result, r#"["HTMLTemplateElement",0,1,null,1]"#);
    reset();
}

#[test]
fn xml_window_keeps_nested_template_owners() {
    tests::init_v8();
    let isolate = &mut tests::new_isolate();
    v8::scope!(let scope, isolate);
    let context = v8::Context::new(scope, Default::default());
    let scope = &mut v8::ContextScope::new(scope, context);
    assert!(crate::browser_env::install_independent_xml_checked(scope, "<html xmlns=\"http://www.w3.org/1999/xhtml\"><template><b/><template><em/></template></template><z:template xmlns:z=\"urn:other\"><z:b/></z:template></html>", "application/xhtml+xml", "UTF-8").unwrap());
    let script=v8::String::new(scope,r#"JSON.stringify((()=>{const t=document.querySelector('template'),nested=t.content.querySelector('template'),foreign=document.getElementsByTagNameNS('urn:other','template')[0];return [t.content.childNodes.length,nested.content.firstChild.localName,nested.content.firstChild.ownerDocument===nested.content.ownerDocument,t.content.firstChild.ownerDocument===t.content.ownerDocument,foreign.firstChild.localName]})())"#).unwrap();
    let result = v8::Script::compile(scope, script, None)
        .unwrap()
        .run(scope)
        .unwrap()
        .to_rust_string_lossy(scope);
    assert_eq!(result, r#"[2,"em",true,true,"b"]"#);
    reset();
}

#[test]
fn tag_name_collections_keep_their_creation_mode_after_adoption() {
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "../tests/fixtures/published-controls/chrome-158.json"
    ))
    .unwrap();
    assert_eq!(oracle["browser"], "158.0.8127.88");
    assert_eq!(
        oracle["probeSha256"],
        format!(
            "{:x}",
            sha2::Sha256::digest(include_bytes!(
                "../tests/fixtures/published-controls/tag-collection-adoption-chrome-control.mjs"
            ))
        )
    );
    let chrome = &oracle["result"];
    let expected = serde_json::json!([
        chrome["before"],
        chrome["old"],
        chrome["fresh"],
        chrome["oldAfterMutation"],
        chrome["freshAfterMutation"],
        chrome["sameList"]
    ]);
    let actual: serde_json::Value = serde_json::from_str(&evaluate(r#"JSON.stringify((()=>{const h=document.createElement('div'),ns='http://www.w3.org/1999/xhtml';
      const nodes=[document.createElementNS(ns,'a'),document.createElementNS(ns,'A'),document.createElementNS(null,'a'),document.createElementNS(null,'A')];h.append(...nodes);
      const list=h.getElementsByTagName('A'),indices=l=>Array.from(l,node=>nodes.indexOf(node)),before=indices(list);
      const xml=new DOMParser().parseFromString('<root/>','application/xml');xml.documentElement.append(h);
      const old=indices(list),freshList=h.getElementsByTagName('A'),fresh=indices(freshList);h.append(...nodes);
      return [before,old,fresh,indices(list),indices(freshList),list===freshList];})())"#)).unwrap();
    assert_eq!(actual, expected);
}

#[test]
fn processing_instruction_errors_match_chrome_messages() {
    // Chrome for Testing 158.0.8127.88, SHA-256 61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97.
    assert_eq!(
        evaluate(
            r#"JSON.stringify((()=>{
      const pairs=[['\ufffd','x'],['😀','x'],['\u{effff}','x'],['A‿','x'],['bad name','x'],['','x'],['x','?>'],['bad name','?>'],['\ud800','x'],["a' b",'x'],['x','abc?>def']];
      const errors=pairs.map(([target,data])=>{try{document.createProcessingInstruction(target,data);return 'ok'}catch(e){return [e.name,e.message]}});
      const order=[],sentinel={};let same=false;try{document.createProcessingInstruction({toString(){order.push('target');return 'bad name'}},{toString(){order.push('data');throw sentinel}})}catch(e){same=e===sentinel}
      return {errors,order,same};
    })())"#
        ),
        r#"{"errors":[["InvalidCharacterError","Failed to execute 'createProcessingInstruction' on 'Document': The target provided ('�') is not a valid name."],["InvalidCharacterError","Failed to execute 'createProcessingInstruction' on 'Document': The target provided ('😀') is not a valid name."],["InvalidCharacterError","Failed to execute 'createProcessingInstruction' on 'Document': The target provided ('󯿿') is not a valid name."],["InvalidCharacterError","Failed to execute 'createProcessingInstruction' on 'Document': The target provided ('A‿') is not a valid name."],["InvalidCharacterError","Failed to execute 'createProcessingInstruction' on 'Document': The target provided ('bad name') is not a valid name."],["InvalidCharacterError","Failed to execute 'createProcessingInstruction' on 'Document': The target provided ('') is not a valid name."],["InvalidCharacterError","Failed to execute 'createProcessingInstruction' on 'Document': The data provided ('?>') contains '?>'."],["InvalidCharacterError","Failed to execute 'createProcessingInstruction' on 'Document': The target provided ('bad name') is not a valid name."],["InvalidCharacterError","Failed to execute 'createProcessingInstruction' on 'Document': The target provided ('\ud800') is not a valid name."],["InvalidCharacterError","Failed to execute 'createProcessingInstruction' on 'Document': The target provided ('a' b') is not a valid name."],["InvalidCharacterError","Failed to execute 'createProcessingInstruction' on 'Document': The data provided ('abc?>def') contains '?>'."]],"order":["target","data"],"same":true}"#
    );
}

#[test]
fn processing_instruction_target_messages_match_across_document_types() {
    assert_eq!(
        evaluate(
            r#"JSON.stringify((()=>{
      const docs=[document,new DOMParser().parseFromString('<root/>','application/xml'),new DOMParser().parseFromString('<html xmlns="http://www.w3.org/1999/xhtml"/>','application/xhtml+xml')];
      return docs.map(doc=>['\ufffd','😀','\u{effff}'].map(target=>{try{doc.createProcessingInstruction(target,'x');return false}catch(e){return e.name==='InvalidCharacterError'&&e.message==="Failed to execute 'createProcessingInstruction' on 'Document': The target provided ('"+target+"') is not a valid name."}}));
    })())"#
        ),
        r#"[[true,true,true],[true,true,true],[true,true,true]]"#
    );
}

#[test]
fn processing_instruction_replacement_character_matches_chrome() {
    assert_eq!(
        evaluate(
            r#"(()=>{try{document.createProcessingInstruction('\ufffd','x');return 'accepted'}catch(e){return e.name}})()"#
        ),
        "InvalidCharacterError"
    );
}

#[test]
fn processing_instruction_replacement_character_matches_recorded_chrome_control() {
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "../tests/fixtures/published-controls/xml-pi-name-chrome-158.json"
    ))
    .unwrap();
    assert_eq!(oracle["chromeVersion"], "158.0.8127.88");
    let control = &oracle["controls"][0];
    assert_eq!(control["id"], "replacement-character");
    assert_eq!(control["standardExpected"]["result"], "accepted");
    assert_eq!(control["chromeObserved"]["name"], "InvalidCharacterError");
    assert_eq!(
        evaluate(
            r#"JSON.stringify([document,new DOMParser().parseFromString('<root/>','application/xml'),new DOMParser().parseFromString('<html xmlns="http://www.w3.org/1999/xhtml"/>','application/xhtml+xml')].map(d=>{try{d.createProcessingInstruction('\ufffd','x');return 'accepted'}catch(e){return e.name}}))"#
        ),
        r#"["InvalidCharacterError","InvalidCharacterError","InvalidCharacterError"]"#
    );
}

#[test]
fn processing_instruction_emoji_target_matches_recorded_chrome() {
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "../tests/fixtures/published-controls/xml-pi-emoji-chrome-158.json"
    ))
    .unwrap();
    assert_eq!(oracle["chromeVersion"], "158.0.8127.88");
    assert_eq!(
        oracle["controls"][0]["chromeObserved"]["name"],
        "InvalidCharacterError"
    );
    assert_eq!(
        evaluate(
            r#"JSON.stringify([document,new DOMParser().parseFromString('<root/>','application/xml'),new DOMParser().parseFromString('<html xmlns="http://www.w3.org/1999/xhtml"/>','application/xhtml+xml')].map(d=>{try{d.createProcessingInstruction('\u{1f600}','x');return 'accepted'}catch(e){return e.name}}))"#
        ),
        r#"["InvalidCharacterError","InvalidCharacterError","InvalidCharacterError"]"#
    );
    assert_eq!(
        evaluate(r#"document.createProcessingInstruction('\u{10000}','x').target"#),
        "\u{10000}"
    );
}

#[test]
fn processing_instruction_upper_plane_target_matches_recorded_chrome() {
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "../tests/fixtures/published-controls/xml-pi-upper-plane-chrome-158.json"
    ))
    .unwrap();
    assert_eq!(oracle["chromeVersion"], "158.0.8127.88");
    assert_eq!(
        oracle["controls"][0]["chromeObserved"]["name"],
        "InvalidCharacterError"
    );
    assert_eq!(
        evaluate(
            r#"JSON.stringify([document,new DOMParser().parseFromString('<root/>','application/xml'),new DOMParser().parseFromString('<html xmlns="http://www.w3.org/1999/xhtml"/>','application/xhtml+xml')].map(d=>{try{d.createProcessingInstruction('\u{effff}','x');return 'accepted'}catch(e){return e.name}}))"#
        ),
        r#"["InvalidCharacterError","InvalidCharacterError","InvalidCharacterError"]"#
    );
    assert_eq!(
        evaluate(r#"document.createProcessingInstruction('\u{10000}','x').target"#),
        "\u{10000}"
    );
}

#[test]
fn processing_instruction_feminine_target_matches_recorded_chrome() {
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "../tests/fixtures/published-controls/xml-pi-feminine-chrome-158.json"
    ))
    .unwrap();
    assert_eq!(oracle["chromeVersion"], "158.0.8127.88");
    assert_eq!(oracle["controls"][0]["chromeObserved"]["nodeName"], "ª");
    assert_eq!(
        evaluate(
            r#"JSON.stringify([document,new DOMParser().parseFromString('<root/>','application/xml'),new DOMParser().parseFromString('<html xmlns="http://www.w3.org/1999/xhtml"/>','application/xhtml+xml')].map(d=>{const pi=d.createProcessingInstruction('\u00aa','x');return [pi.target,pi.data,pi.ownerDocument===d]}))"#
        ),
        r#"[["ª","x",true],["ª","x",true],["ª","x",true]]"#
    );
    assert_eq!(
        evaluate(
            r#"(()=>{try{document.createProcessingInstruction('\u00ab','x');return 'accepted'}catch(e){return e.name}})()"#
        ),
        "InvalidCharacterError"
    );
    assert_eq!(
        evaluate(
            r#"(()=>{try{document.createProcessingInstruction('\u00aa','?>');return 'accepted'}catch(e){return e.name}})()"#
        ),
        "InvalidCharacterError"
    );
}

#[test]
fn create_document_undefined_name_matches_chrome() {
    let oracle: serde_json::Value =
        serde_json::from_str(include_str!("create_document_undefined_chrome158.json")).unwrap();
    assert_eq!(oracle["chromeVersion"], "158.0.8127.88");
    let actual: serde_json::Value = serde_json::from_str(&evaluate(include_str!(
        "create_document_undefined_probe.js"
    )))
    .unwrap();
    assert_eq!(actual, oracle["cases"]);
}

#[test]
fn legacy_dom_error_surface_matches_chrome() {
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "../tests/fixtures/published-controls/dom-error-chrome-158.json"
    ))
    .unwrap();
    assert_eq!(oracle["chromeVersion"], "158.0.8127.88");
    let actual: serde_json::Value =
        serde_json::from_str(&evaluate(include_str!("dom_error_probe.js"))).unwrap();
    assert_eq!(actual, oracle["surface"]);
}

#[test]
fn legacy_dom_error_preserves_host_and_captured_weakmap_methods() {
    assert_eq!(
        evaluate_with(
            "globalThis.hostDOMError=function HostDOMError(){};Object.defineProperty(globalThis,'DOMError',{value:hostDOMError,writable:false,configurable:false})",
            "String(Object.getOwnPropertyDescriptor(globalThis,'DOMError').value===hostDOMError)"
        ),
        "true"
    );
    assert_eq!(
        evaluate("(()=>{const e=new DOMError('old');WeakMap.prototype.get=()=>{throw Error('poison')};WeakMap.prototype.set=()=>{throw Error('poison')};const f=new DOMError('new','text');return e.name+':'+f.name+':'+f.message})()"),
        "old:new:text"
    );
}

#[test]
fn attribute_node_prefix_replacement_matches_chrome() {
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "../tests/fixtures/published-controls/attr-prefix-chrome-158.json"
    ))
    .unwrap();
    assert_eq!(oracle["chromeVersion"], "158.0.8127.88");
    let actual: serde_json::Value =
        serde_json::from_str(&evaluate(include_str!("attr_prefix_chrome_probe.js"))).unwrap();
    assert_eq!(actual, oracle["surface"]);
}

#[test]
fn processing_instruction_ordinal_ascii_names_match_recorded_chrome() {
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "../tests/fixtures/published-controls/xml-pi-ordinal-chrome-158.json"
    ))
    .unwrap();
    assert_eq!(oracle["chromeVersion"], "158.0.8127.88");
    assert_eq!(
        oracle["chromeExecutableSha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    let actual: serde_json::Value = serde_json::from_str(&evaluate(r#"JSON.stringify((()=>{
      const d=new DOMParser().parseFromString('<html xmlns="http://www.w3.org/1999/xhtml"/>','application/xhtml+xml');
      const alphabet=[':','_','A','0','-','.','ª','º','?'],names=[];
      for(const a of alphabet){names.push(a);for(const b of alphabet){names.push(a+b);for(const c of alphabet)names.push(a+b+c)}}
      return names.filter(name=>/[ªº]/u.test(name)).map(name=>{try{d.createProcessingInstruction(name,'x');return true}catch(e){if(e.name!=='InvalidCharacterError')throw e;return false}});
    })())"#)).unwrap();
    assert_eq!(actual, oracle["matrix"]);
    let cases: serde_json::Value = serde_json::from_str(&evaluate(r#"JSON.stringify((()=>{
      const docs=[['html',document],['xml',new DOMParser().parseFromString('<root/>','application/xml')],['xhtml',new DOMParser().parseFromString('<html xmlns="http://www.w3.org/1999/xhtml"/>','application/xhtml+xml')]];
      const targets=['Aª','º','Aº','ªº','ºA','ª-º','Aºª','ª?','º/'];
      return docs.flatMap(([kind,d])=>targets.map(target=>{try{return {kind,target,result:'accepted',nodeName:d.createProcessingInstruction(target,'x').nodeName}}catch(e){return {kind,target,result:'exception',name:e.name}}}));
    })())"#)).unwrap();
    assert_eq!(cases, oracle["cases"]);
    assert_eq!(
        evaluate(
            r#"(()=>{const original=String.prototype.includes;let calls=0;try{String.prototype.includes=()=>{calls++;return false};const valid=document.createProcessingInstruction('Aª','x');let invalid;try{document.createProcessingInstruction('º','?>')}catch(e){invalid=e.name}return JSON.stringify([valid.target,invalid,calls])}finally{String.prototype.includes=original}})()"#
        ),
        r#"["Aª","InvalidCharacterError",0]"#
    );
    assert_eq!(
        evaluate(
            r#"(()=>{try{document.createProcessingInstruction('ª','?>');return 'accepted'}catch(e){return e.name}})()"#
        ),
        "InvalidCharacterError"
    );
}

#[test]
fn processing_instruction_legacy_points_match_recorded_chrome() {
    let oracle: serde_json::Value = serde_json::from_str(include_str!(
        "../tests/fixtures/published-controls/xml-pi-legacy-points-chrome-158.json"
    ))
    .unwrap();
    assert_eq!(oracle["chromeVersion"], "158.0.8127.88");
    assert_eq!(
        oracle["chromeExecutableSha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    let cases: serde_json::Value = serde_json::from_str(&evaluate(r#"JSON.stringify((()=>{
      const docs=[['html',document],['xml',new DOMParser().parseFromString('<root/>','application/xml')],['xhtml',new DOMParser().parseFromString('<html xmlns="http://www.w3.org/1999/xhtml"/>','application/xhtml+xml')]];
      const targets=['A‿','ʳA','֑A.B','िA','⃣A','AⅦ','豈','A','x:y','?'];
      return docs.flatMap(([kind,d])=>targets.map(target=>{try{return {kind,target,result:'accepted',nodeName:d.createProcessingInstruction(target,'x').nodeName}}catch(e){return {kind,target,result:'exception',name:e.name}}}));
    })())"#)).unwrap();
    assert_eq!(cases, oracle["cases"]);
    assert_eq!(
        evaluate(
            r#"(()=>{const original=RegExp.prototype.exec;let calls=0;try{RegExp.prototype.exec=()=>{calls++;return null};let invalid;try{document.createProcessingInstruction('A‿','x')}catch(e){invalid=e.name}return JSON.stringify([invalid,calls])}finally{RegExp.prototype.exec=original}})()"#
        ),
        r#"["InvalidCharacterError",0]"#
    );
}
