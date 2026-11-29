//! Compare actual V8-mutated live-tree geometry with a fresh Chrome control.
//! Run with `--features host-internals --example v8_live_mutation -- CONTROL_DIR`.
#[cfg(not(feature = "host-internals"))]
fn main() {
    panic!("enable host-internals");
}

#[cfg(feature = "host-internals")]
mod live_control {
    use sha2::{Digest, Sha256};
    use std::{collections::HashMap, env, fs, path::Path};
    use turbo_dom_browser_env::{browser_env, host_internals as host};
    use turbo_dom_layout::cssom_view::metrics::element_geometry;
    use turbo_dom_layout::layout_snapshot::SnapshotInputs;
    use turbo_dom_layout::live::{
        self, LiveOptions, LiveStyle, LiveTree, MatchedTarget, OriginRules, PreMatched,
    };
    use turbo_dom_layout::style::{self, CascadeOrigin};
    use turbo_dom_layout::{Diagnostics, FontRegistry, ImageCtx, NoImages};
    use turbo_dom_parser::rtdom::query::{match_for_cascade, CascadeSelector, LiveNavigator};
    use turbo_dom_parser::rtdom::tree::NodeType;
    use turbo_dom_parser::{Handle, Tree};

    const INPUT: &str = include_str!("../../../tools/parity/render/live-mutation-input.json");
    const PROBE: &str = include_str!("../../../tools/parity/render/live-mutation-probe.js");
    const UA: &str = "html,body,div{display:block}head{display:none}";
    const PHASES: [&str; 6] = [
        "baseline",
        "cssom-width",
        "attribute-move",
        "unrelated-sibling",
        "remove-reinsert",
        "cssom-shrink",
    ];
    fn sha(bytes: &[u8]) -> String {
        format!("{:x}", Sha256::digest(bytes))
    }
    fn eval<'s>(scope: &mut v8::PinScope<'s, '_>, source: &str) -> v8::Local<'s, v8::Value> {
        let source = v8::String::new(scope, source).unwrap();
        v8::Script::compile(scope, source, None)
            .expect("probe compiles")
            .run(scope)
            .expect("probe executes")
    }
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
    fn snapshot(
        tree: &Tree,
        doc: u32,
        policy: &host::StylePolicy,
        fonts: &FontRegistry,
    ) -> [f64; 4] {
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
            width: 320.0,
            height: 240.0,
            fonts,
            images: &images,
        };
        let (snapshot, ()) = live::snapshot(
            &style,
            &captured,
            &LiveOptions { layout_scale: 1.0 },
            |_| Ok(()),
            &inputs,
            &mut Diagnostics::default(),
        )
        .expect("native live snapshot");
        let target = tree
            .query_selector("#target")
            .expect("target remains connected");
        let bounds = element_geometry(&snapshot, live::source_id(doc, target))
            .expect("native target geometry")
            .bounds;
        [
            f64::from(bounds.x),
            f64::from(bounds.y),
            f64::from(bounds.width),
            f64::from(bounds.height),
        ]
    }
    pub fn run() {
        let directory = env::args().nth(1).expect("pass Chrome control directory");
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let input: serde_json::Value = serde_json::from_str(INPUT).unwrap();
        let control: serde_json::Value =
            serde_json::from_slice(&fs::read(Path::new(&directory).join("control.json")).unwrap())
                .unwrap();
        let pin: serde_json::Value = serde_json::from_slice(
            &fs::read(root.join("scripts/agent/chrome-oracle-pin.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(control["schema"], 1);
        assert_eq!(control["channel"], "Stable");
        assert_eq!(control["platform"], "mac-arm64");
        assert_eq!(control["chrome"], pin["version"]);
        assert_eq!(control["binarySha256"], pin["executable_sha256"]);
        assert_eq!(
            control["runtime"]["product"],
            format!("Chrome/{}", pin["version"].as_str().unwrap())
        );
        assert_eq!(control["runtime"]["jsVersion"], pin["v8_version"]);
        assert_eq!(control["inputSha256"], sha(INPUT.as_bytes()));
        assert_eq!(control["probeSha256"], sha(PROBE.as_bytes()));
        assert_eq!(
            control["collectorSha256"],
            sha(&fs::read(root.join("tools/parity/render/chrome-live-mutation.mjs")).unwrap())
        );
        assert_eq!(control["viewport"], serde_json::json!([320, 240]));
        assert_eq!(control["deviceScaleFactor"], 1);
        let phases = control["phases"].as_array().unwrap();
        assert_eq!(phases.len(), PHASES.len());
        assert_eq!(
            v8::V8::get_version(),
            format!("{}-rusty", pin["v8_version"].as_str().unwrap())
        );
        v8::V8::initialize_platform(v8::new_default_platform(0, false).make_shared());
        v8::V8::initialize();
        let isolate = &mut v8::Isolate::new(Default::default());
        isolate.set_microtasks_policy(v8::MicrotasksPolicy::Explicit);
        v8::scope!(let scope, isolate);
        let context = v8::Context::new(scope, Default::default());
        let scope = &mut v8::ContextScope::new(scope, context);
        browser_env::install_independent_html(scope, input["html"].as_str().unwrap());
        eval(scope, PROBE);
        let document = eval(scope, "document").to_object(scope).unwrap();
        let _owner = host::enter_document_of(scope, document);
        let document_id: u32 = host::current_document_id()
            .try_into()
            .expect("document ID fits live source ID");
        let fonts = turbo_dom_layout::test_support::fixture_fonts();
        let mut previous: Option<[f64; 4]> = None;
        for (row, phase) in phases.iter().zip(PHASES) {
            assert_eq!(row["phase"], phase);
            assert_eq!(
                row["screenshotSha256"],
                sha(&fs::read(Path::new(&directory).join(format!("{phase}.png"))).unwrap())
            );
            eval(
                scope,
                &format!("__parityMutate({})", serde_json::to_string(phase).unwrap()),
            );
            let policy = host::cascade_policy(scope);
            let revisions_before = host::style_revisions();
            let (version, actual) = host::with_tree(|tree| {
                (tree.version, snapshot(tree, document_id, &policy, &fonts))
            })
            .expect("live document");
            let version_after = host::with_tree(|tree| tree.version).unwrap();
            let revisions_after = host::style_revisions();
            assert_eq!(version, version_after, "tree changed during capture");
            assert_eq!(
                revisions_before, revisions_after,
                "style changed during capture"
            );
            let expected: Vec<f64> = serde_json::from_value(row["rect"].clone()).unwrap();
            assert_eq!(expected.len(), 4);
            for (index, (actual, expected)) in actual.iter().zip(expected.iter()).enumerate() {
                assert!(
                    (actual - expected).abs() <= 0.01,
                    "{phase}[{index}]: {actual} vs {expected}"
                );
            }
            if matches!(phase, "cssom-width" | "attribute-move" | "cssom-shrink") {
                assert_ne!(
                    previous,
                    Some(actual),
                    "geometry-changing mutation was stale"
                );
            }
            if matches!(phase, "unrelated-sibling" | "remove-reinsert") {
                assert_eq!(
                    previous,
                    Some(actual),
                    "non-geometric control changed target"
                );
            }
            println!("phase={phase} document={document_id} tree_version={version} cssom_revision={} live_revision={} rect={actual:?}", revisions_before.cssom, revisions_before.live_state);
            previous = Some(actual);
        }
        drop(_owner);
        browser_env::reset();
        println!(
            "6 phases and 24 native live geometry coordinates match Chrome {}",
            pin["version"]
        );
    }
}
#[cfg(feature = "host-internals")]
fn main() {
    live_control::run();
}
