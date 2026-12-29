use super::*;
use crate::{HtmlOptions, StyledElement};
use turbo_dom::{Handle, Tree};

const OWNER: &str = "display:block;position:absolute;left:40px;top:30px;width:100px;height:80px;writing-mode:vertical-rl;transform:translate(10px,20px);overflow:hidden";
const CHILD: &str = "display:block;position:fixed;left:5px;top:7px;width:20px;height:10px";

fn find(nodes: &[StyledNode], source: Handle) -> Option<&StyledElement> {
    nodes.iter().find_map(|node| {
        let StyledNode::Element(element) = node else {
            return None;
        };
        if element.source == Some(source) {
            Some(element)
        } else {
            find(&element.children, source)
        }
    })
}

fn canonical(extra: &str) -> (Tree, StyledElement) {
    let tree = Tree::parse(&format!(
        "<!doctype html><div id=o style='{OWNER};{extra}'><div style='{CHILD}'></div></div>"
    ));
    let styled = crate::style_html_tree(&tree, "", 200.0, &HtmlOptions::default());
    let element = find(&styled, tree.get_element_by_id("o").unwrap())
        .unwrap()
        .clone();
    (tree, element)
}

fn child(owner: &mut StyledElement) -> &mut StyledElement {
    let StyledNode::Element(child) = &mut owner.children[0] else {
        panic!("canonical fixed child");
    };
    child
}

#[test]
fn vertical_guard_accepts_real_html_and_zero_frame_resets() {
    let (_tree, mut element) = canonical("");
    assert!(owner(&element));
    element.style.set("display", "inline".into());
    assert!(owner(&element), "absolute inline boxes are blockified");
    for (property, value) in [
        ("margin", "0px"),
        ("padding", "0 0% 0px 0"),
        ("border-width", "0px"),
        ("border-style", "none"),
        ("border-color", "red"),
        ("box-sizing", "border-box"),
    ] {
        element.style.set(property, value.into());
        assert!(owner(&element), "{property}:{value}");
    }
}

#[test]
fn vertical_guard_rejects_unproved_owner_profiles() {
    for (property, value) in [
        ("display", "table"),
        ("width", "auto"),
        ("height", "auto"),
        ("min-width", "calc(10% + 1px)"),
        ("margin", "1px"),
        ("padding", "1px"),
        ("border-top-width", "1px"),
        ("box-sizing", "padding-box"),
        ("float", "left"),
        ("zoom", "2"),
        ("transform-style", "preserve-3d"),
        ("perspective", "300px"),
        ("translate", "1px"),
        ("rotate", "1deg"),
        ("scale", "2"),
        ("filter", "blur(1px)"),
        ("backdrop-filter", "blur(1px)"),
        ("contain", "paint"),
        ("content-visibility", "hidden"),
        ("will-change", "transform"),
        ("writing-mode", "horizontal-tb"),
        ("position", "relative"),
        ("direction", "unknown"),
        ("transform", "perspective(300px)"),
        ("overflow", "scroll"),
        ("overflow-x", "auto"),
        ("overflow-y", "scroll"),
        ("left", "auto"),
        ("top", "auto"),
    ] {
        let (_tree, mut element) = canonical("");
        element.style.set(property, value.into());
        assert!(!owner(&element), "{property}:{value}");
    }
}

#[test]
fn vertical_guard_rejects_replaced_owners_and_missing_children() {
    for name in [
        "img", "input", "button", "iframe", "video", "audio", "canvas", "object", "embed",
        "textarea", "select", "meter", "progress",
    ] {
        let (_tree, mut element) = canonical("");
        element.tag = crate::Tag::Html(name.into());
        assert!(!owner(&element), "{name}");
        let (_tree, mut element) = canonical("");
        child(&mut element).tag = crate::Tag::Html(name.into());
        assert!(!owner(&element), "fixed replaced {name}");
    }
    let (_tree, mut element) = canonical("");
    element.tag = crate::Tag::Marker(crate::MarkerKind {
        id: 1,
        inline: false,
    });
    assert!(!owner(&element));
    let (_tree, mut element) = canonical("");
    element.children.clear();
    assert!(!owner(&element));
    element.children.push(StyledNode::Text(crate::StyledText {
        text: "x".into(),
        source: None,
    }));
    assert!(!owner(&element));
}

#[test]
fn vertical_guard_requires_native_html_and_cascade_provenance() {
    let tree = Tree::parse(&format!(
        "<svg><g id=o style='{OWNER}'><g style='{CHILD}'></g></g></svg>"
    ));
    let styled = crate::style_html_tree(&tree, "", 200.0, &HtmlOptions::default());
    let element = find(&styled, tree.get_element_by_id("o").unwrap()).unwrap();
    assert!(!element.style.has_html_clip_reference());
    assert!(!owner(element));
    let (_tree, mut element) = canonical("");
    element.style = ComputedStyle::from_pairs(element.style.iter())
        .with_native_clip_context_from(&element.style, 1.0);
    assert!(element.style.has_html_clip_reference());
    assert!(!element.style.has_cascade_provenance());
    assert!(!owner(&element));
}

#[test]
fn vertical_guard_requires_fixed_leaf_and_unambiguous_insets() {
    for (property, value) in [
        ("position", "absolute"),
        ("padding", "1px"),
        ("filter", "blur(1px)"),
        ("width", "auto"),
        ("right", "1px"),
        ("bottom", "1px"),
        ("left", "auto\u{a0}"),
    ] {
        let (_tree, mut element) = canonical("");
        child(&mut element).style.set(property, value.into());
        assert!(!owner(&element), "{property}:{value}");
    }
    let (_tree, mut element) = canonical("");
    child(&mut element)
        .children
        .push(StyledNode::Text(crate::StyledText {
            text: "x".into(),
            source: None,
        }));
    assert!(!owner(&element));
    let (_tree, mut element) = canonical("");
    let style = &mut child(&mut element).style;
    style.remove("left");
    style.remove("top");
    assert!(!axis(style, "left", "right"));
    style.set("right", "5px".into());
    style.set("bottom", "7px".into());
    assert!(leaf(child(&mut element)));
}

#[test]
fn vertical_zero_frame_guard_handles_quads_and_rejects_ambiguous_values() {
    for (name, value, expected) in [
        ("margin", "0", true),
        ("padding", "-0px 0% 0.0 0e2px", true),
        ("border-top-color", "rgb(255,0,0)", true),
        ("border-top-style", "none", true),
        ("border-top-style", "hidden", true),
        ("border-top-style", "solid", false),
        ("margin", "", false),
        ("padding", "0 0 0 0 0", false),
        ("padding", "0\u{a0}", false),
        ("margin", "1px", false),
        ("padding", "calc(1em - 16px)", false),
        ("border-top-width", "NaN", false),
        ("border-radius", "10%", false),
    ] {
        assert_eq!(zero_frame_property(name, value), expected, "{name}:{value}");
    }
    assert!(!frame_property("background"));
    assert!(frame_property("margin-top"));
    assert!(frame_property("padding-left"));
    assert!(frame_property("border-left-width"));
}

#[test]
fn vertical_scope_requires_proof_and_keeps_unproved_nesting_disabled() {
    let (_tree, mut element) = canonical("");
    assert!(!scope_owner(&element, Scope::default()));
    let proved = Scope {
        allow_grid: true,
        ..Scope::default()
    };
    assert!(scope_owner(&element, proved));
    assert!(scope_box(&element, proved));
    assert!(!scope_owner(
        &element,
        Scope {
            transformed: true,
            ..proved
        }
    ));
    assert!(!scope_owner(
        &element,
        Scope {
            complex_context: true,
            ..proved
        }
    ));
    let fixed = child(&mut element);
    assert!(!scope_box(fixed, proved));
    assert!(scope_box(
        fixed,
        Scope {
            vertical_child: true,
            ..proved
        }
    ));
    assert!(!scope_box(
        fixed,
        Scope {
            vertical_child: true,
            ..Scope::default()
        }
    ));
}

#[test]
fn vertical_guard_rejects_real_variable_budget_exhaustion() {
    let declarations = format!(
        "--chunk:\"{}\";content:{}",
        "a".repeat(8190),
        "var(--chunk) ".repeat(129)
    );
    let (_tree, element) = canonical(&declarations);
    assert!(element.style.has_variable_error());
    assert!(!owner(&element));
}

#[test]
fn vertical_certificate_checks_ancestry_identity_and_exact_work_budget() {
    let (_tree, element) = canonical("");
    let id = crate::layout_snapshot::SourceId(u64::from(element.source.unwrap().raw()));
    let StyledNode::Element(fixed) = &element.children[0] else {
        panic!("real fixed HTML child")
    };
    let child_id = crate::layout_snapshot::SourceId(u64::from(fixed.source.unwrap().raw()));
    let root_path = [0];
    let child_path = [0, 0];
    let ids: super::super::CertificateIds = [
        (root_path.as_slice(), id),
        (child_path.as_slice(), child_id),
    ]
    .into_iter()
    .collect();
    let ancestors = Vec::new();
    let visit = CertificateVisit {
        element: &element,
        display: Display::Block,
        id: Some(id),
        path: &[0],
        ancestors: &ancestors,
        unsafe_ancestor: false,
        complete: true,
        unsafe_multi_ancestor: false,
    };
    let mut out = super::super::CertificateMap::new();
    let mut units = 0;
    assert_eq!(
        certify(
            &CertificateVisit {
                unsafe_ancestor: true,
                ..visit
            },
            &mut CertificateState {
                ids: &ids,
                units: &mut units,
                out: &mut out
            }
        ),
        None
    );
    assert!(out.is_empty());
    assert_eq!(
        certify(
            &CertificateVisit {
                complete: false,
                ..visit
            },
            &mut CertificateState {
                ids: &ids,
                units: &mut units,
                out: &mut out
            }
        ),
        None
    );
    assert!(out.is_empty());
    // A prior sibling may consume the whole finite shared work allowance.
    units = MAX_ANCESTRY_UNITS;
    assert_eq!(
        certify(
            &visit,
            &mut CertificateState {
                ids: &ids,
                units: &mut units,
                out: &mut out
            }
        ),
        None
    );
    assert!(out.is_empty());
    // The final owner and its fixed child each retain a one/two-entry chain.
    units = MAX_ANCESTRY_UNITS - 3;
    assert_eq!(
        certify(
            &visit,
            &mut CertificateState {
                ids: &ids,
                units: &mut units,
                out: &mut out
            }
        ),
        Some(())
    );
    assert_eq!(units, MAX_ANCESTRY_UNITS);
    assert_eq!(out.len(), 2);
    let proved = Scope {
        allow_grid: true,
        vertical_child: true,
        ..Scope::default()
    };
    assert!(
        scope_box(&element, proved),
        "owner fallback with child scope must be tested"
    );
}

#[test]
fn vertical_guard_rejects_native_forced_breaks() {
    let tree = Tree::parse(&format!(
        "<!doctype html><div id=o style='{OWNER}'><br id=f style='{CHILD}'></div>"
    ));
    let styled = crate::style_html_tree(&tree, "", 200.0, &HtmlOptions::default());
    let fixed = find(&styled, tree.get_element_by_id("f").unwrap()).unwrap();
    assert!(
        !leaf(fixed),
        "native box generation handles br as a forced break"
    );
    let containing = find(&styled, tree.get_element_by_id("o").unwrap()).unwrap();
    assert!(!owner(containing));
}
