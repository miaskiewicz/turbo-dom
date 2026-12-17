//! Opt-in WPT host. Real live CSSOM geometry for the reviewed inline-style
//! documents. Only one directly transferred OffscreenCanvas is supported.
use std::collections::HashMap;
use turbo_dom_browser_env::{browser_env, host_internals as host};
use turbo_dom_layout::cssom_view::metrics::client_metrics;
use turbo_dom_layout::layout_snapshot::SnapshotInputs;
use turbo_dom_layout::live::{
    self, LiveOptions, LiveStyle, LiveTree, MatchedTarget, OriginRules, PreMatched,
};
use turbo_dom_layout::style::{self, CascadeOrigin};
use turbo_dom_layout::{Diagnostics, FontRegistry, ImageCtx, NoImages};
use turbo_dom_parser::rtdom::query::{match_for_cascade, CascadeSelector, LiveNavigator};
use turbo_dom_parser::rtdom::tree::NodeType;
use turbo_dom_parser::{Handle, Tree};

const UA: &str = "html,body,div{display:block}head,script{display:none}";
fn prematch(tree: &Tree, doc: u32) -> Vec<PreMatched> {
    let nav = LiveNavigator(tree);
    style::parse_stylesheet(UA)
        .rules
        .into_iter()
        .map(|rule| {
            let targets = tree
                .handles()
                .filter(|&h| tree.node_type(h) == NodeType::Element)
                .filter_map(|h| {
                    let specificity = rule
                        .selectors
                        .selectors()
                        .iter()
                        .filter(|selector| match_for_cascade(&nav, h, selector))
                        .map(CascadeSelector::specificity)
                        .max()?;
                    Some(MatchedTarget {
                        source: live::source_id(doc, h),
                        specificity,
                    })
                })
                .collect();
            PreMatched {
                depth: 0,
                declarations: rule.declarations.clone(),
                targets,
            }
        })
        .collect()
}
// Feed the intrinsic bitmap dimensions to box generation *after* the cascade.
// Attribute selectors and the DOM continue seeing the authored attributes.
fn dimensions(nodes: &mut [style::StyledNode], target: Handle, size: [u32; 2]) {
    for node in nodes {
        if let style::StyledNode::Element(element) = node {
            if element.source == Some(target) {
                element
                    .attrs
                    .retain(|a| a.name != "width" && a.name != "height");
                for (name, value) in ["width", "height"].into_iter().zip(size) {
                    element.attrs.push(turbo_dom_layout::Attr {
                        name: name.to_owned(),
                        value: value.to_string(),
                    });
                }
            } else {
                dimensions(&mut element.children, target, size);
            }
        }
    }
}
fn snapshot(
    tree: &Tree,
    doc: u32,
    policy: &host::StylePolicy,
    fonts: &FontRegistry,
    target: Handle,
    bitmap: Option<[u32; 2]>,
) -> [i32; 2] {
    assert!(
        policy.blocked_inline.is_empty() && policy.blocked_stylesheets.is_empty(),
        "unsupported CSS policy"
    );
    let children: HashMap<Handle, Vec<Handle>> =
        tree.handles().map(|h| (h, tree.children(h))).collect();
    let provider = |h| children.get(&h).map_or(&[][..], Vec::as_slice);
    let live_tree = LiveTree {
        tree,
        document: doc,
        children: &provider,
    };
    let captured = live::capture(&live_tree).expect("live capture budgets");
    assert_eq!(captured.tree_version, tree.version);
    let rules = prematch(tree, doc);
    let origins = [OriginRules {
        origin: CascadeOrigin::UserAgent,
        rules: rules.iter().map(Some).collect(),
    }];
    let style = LiveStyle {
        tree: live_tree,
        origins: &origins,
        scope_depth: &|_| Ok(0),
        inline_override: &|h| policy.inline_overrides.get(&h).map(String::as_str),
        inline_declarations: &|text| Ok(style::parse_declarations(text)),
    };
    let images = ImageCtx {
        resolver: &NoImages,
        body_height: None,
    };
    let inputs = SnapshotInputs {
        width: 1280.0,
        height: 720.0,
        fonts,
        images: &images,
    };
    let (snapshot, ()) = live::snapshot(
        &style,
        &captured,
        &LiveOptions { layout_scale: 1.0 },
        |nodes| {
            if let Some(size) = bitmap {
                dimensions(nodes, target, size);
            }
            Ok(())
        },
        &inputs,
        &mut Diagnostics::default(),
    )
    .expect("native live snapshot");

    let client =
        client_metrics(&snapshot, live::source_id(doc, target)).expect("native client geometry");
    [client.width, client.height]
}
fn metric(scope: &mut v8::PinScope, args: v8::FunctionCallbackArguments, mut rv: v8::ReturnValue) {
    let element = args.this();
    let _owner = host::enter_document_of(scope, element);
    let Some(target) = host::handle_of(scope, element) else {
        return;
    };
    let policy = host::cascade_policy(scope);
    let doc = host::current_document_id().try_into().unwrap();
    let fonts = turbo_dom_layout::test_support::fixture_fonts();
    let bitmap = v8::Local::<v8::Array>::try_from(args.get(0))
        .ok()
        .map(|size| {
            [0, 1].map(|i| {
                size.get_index(scope, i)
                    .unwrap()
                    .uint32_value(scope)
                    .unwrap()
            })
        });
    let size =
        host::with_tree(|tree| snapshot(tree, doc, &policy, &fonts, target, bitmap)).unwrap();
    let axis = args.data().uint32_value(scope).unwrap();
    rv.set_int32(size[axis as usize]);
}
pub fn install(scope: &mut v8::PinScope) -> Result<(), &'static str> {
    let key = v8::String::new(scope, "document").unwrap();
    let global = scope.get_current_context().global(scope);
    let document = global
        .get(scope, key.into())
        .and_then(|v| v.to_object(scope))
        .ok_or("missing document")?;
    let record = browser_env::get_interface_record(scope, document)
        .and_then(|v| v.to_object(scope))
        .ok_or("missing document record")?;
    let source = v8::String::new(
        scope,
        r#"(function(host,width,height){
      for (const [name,get] of [['clientWidth',width],['clientHeight',height]])
        Object.defineProperty(Element.prototype,name,{configurable:true,enumerable:true,get(){return get.call(this,host.layoutSize(this))}});
      globalThis.structuredClone=(value,options)=>host.cloneOffscreen(value,options?.transfer);
    })"#,
    )
    .unwrap();
    let setup = v8::Script::compile(scope, source, None)
        .and_then(|s| s.run(scope))
        .and_then(|v| v8::Local::<v8::Function>::try_from(v).ok())
        .ok_or("canvas host setup")?;
    let key = v8::String::new(scope, "canvasHost").unwrap();
    let canvas = record.get(scope, key.into()).ok_or("missing canvasHost")?;
    let mut args = vec![canvas];
    for axis in 0..2 {
        let data = v8::Integer::new(scope, axis);
        let callback = v8::Function::builder(metric)
            .data(data.into())
            .build(scope)
            .ok_or("canvas metric binding")?;
        args.push(callback.into());
    }
    setup
        .call(scope, global.into(), &args)
        .ok_or("canvas host failed")?;
    Ok(())
}
