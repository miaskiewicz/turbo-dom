//! Stream immutable compiled metadata without constructing its outer JSON tree.
use serde::{ser::SerializeSeq, Serialize, Serializer};
use serde_json::Value;
use turbo_dom_core::rtdom::computed_css::{
    model::{CompiledGroup, CompiledRule, CompiledStyles, MatchSelector},
    stylesheet::GroupKind,
    CssText,
};

pub(super) fn lexical_map_order() -> bool {
    static LEXICAL: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *LEXICAL.get_or_init(|| {
        let map = serde_json::Map::from_iter([
            ("z".to_owned(), Value::Null),
            ("a".to_owned(), Value::Null),
        ]);
        map.keys().next().is_some_and(|key| key == "a")
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Metadata<'a> {
    abi_version: u32,
    groups: Groups<'a>,
    retained_bytes_kind: &'static str,
    rules: Rules<'a>,
    selectors: Selectors<'a>,
}

#[derive(Serialize)]
struct Selector<'a> {
    id: usize,
    items: Value,
    policy: Value,
    units: &'a [u16],
}

struct Selectors<'a>(&'a [MatchSelector]);
impl Serialize for Selectors<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut sequence = serializer.serialize_seq(Some(self.0.len()))?;
        for (id, selector) in self.0.iter().enumerate() {
            sequence.serialize_element(&Selector {
                id,
                items: super::selector_items(&selector.compiled, selector.scoped),
                policy: super::selector_policy_metadata(&selector.policy),
                units: selector.source.as_units(),
            })?;
        }
        sequence.end()
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Rule<'a> {
    groups: &'a [usize],
    id: usize,
    selector_id: usize,
    source_id: u32,
}

struct Rules<'a>(&'a [CompiledRule]);
impl Serialize for Rules<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut sequence = serializer.serialize_seq(Some(self.0.len()))?;
        for (id, rule) in self.0.iter().enumerate() {
            sequence.serialize_element(&Rule {
                groups: &rule.groups,
                id,
                selector_id: rule.selector_id,
                source_id: rule.source_id,
            })?;
        }
        sequence.end()
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Group<'a> {
    id: usize,
    invalid_scope: bool,
    kind: &'static str,
    parent: Option<usize>,
    prelude: &'a [u16],
    scope: Option<Scope<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Scope<'a> {
    end: Option<&'a [u16]>,
    end_items: Option<Value>,
    start: Option<&'a [u16]>,
    start_items: Option<Value>,
}

fn scope(group: &CompiledGroup) -> Option<Scope<'_>> {
    group.scope.as_ref().map(|scope| Scope {
        end: scope.end.as_ref().map(CssText::as_units),
        end_items: group
            .scope_end
            .as_ref()
            .map(|items| super::boundary_items(items, group.scope_end_policy.as_ref())),
        start: scope.start.as_ref().map(CssText::as_units),
        start_items: group
            .scope_start
            .as_ref()
            .map(|items| super::boundary_items(items, group.scope_start_policy.as_ref())),
    })
}

fn kind(kind: GroupKind) -> &'static str {
    match kind {
        GroupKind::Media => "Media",
        GroupKind::Supports => "Supports",
        GroupKind::Layer => "Layer",
        GroupKind::Container => "Container",
        GroupKind::Scope => "Scope",
        GroupKind::StartingStyle => "StartingStyle",
    }
}

struct Groups<'a>(&'a [CompiledGroup]);
impl Serialize for Groups<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut sequence = serializer.serialize_seq(Some(self.0.len()))?;
        for (id, group) in self.0.iter().enumerate() {
            sequence.serialize_element(&Group {
                id,
                invalid_scope: group.invalid_scope,
                kind: kind(group.kind),
                parent: group.parent,
                prelude: group.prelude.as_units(),
                scope: scope(group),
            })?;
        }
        sequence.end()
    }
}

pub(super) fn serialize(styles: &CompiledStyles) -> Result<String, String> {
    let data = styles.metadata();
    // The field order matches the existing JSON map's lexical key order.
    super::encode(&Metadata {
        abi_version: 1,
        groups: Groups(&data.groups),
        retained_bytes_kind: "shared-css-payload-lower-bound",
        rules: Rules(&data.rules),
        selectors: Selectors(&data.selectors),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn compiled(units: Vec<u16>) -> super::super::CompiledHandle {
        let request = json!({"abiVersion":1,"sources":[{"id":7,"text":units}],"limits":{
            "sources":4,"sourceUnits":16384,"rules":256,"sourceRulePreludes":256,"selectors":256,
            "declarations":512,"properties":2048,"groupDepth":32,"tokenNesting":64,
        }});
        super::super::CompiledHandle::new(&request.to_string()).unwrap()
    }

    #[test]
    fn selected_encoder_tracks_the_active_json_map_order() {
        let map = serde_json::Map::from_iter([
            ("z".to_owned(), Value::Null),
            ("a".to_owned(), Value::Null),
        ]);
        let expected = serde_json::to_string(&map).unwrap().starts_with("{\"a\":");
        assert_eq!(lexical_map_order(), expected);
    }

    #[test]
    fn streamed_metadata_matches_legacy_bytes_across_group_and_selector_policies() {
        for css in [
            "",
            "#id, .class, div, * { color: red } [data-x='🦀é'] { color: blue }",
            "@media screen { @supports (color:red) { @layer a { .a {color:red} } } } @container (width > 1px) { .b {color:red} } @starting-style { .c {color:red} }",
            "@scope (.root) to (.end) { :scope .a, .b::before {color:red} } @scope { .c {color:red} }",
            "@scope (:host) to (::slotted(.end)) { :host(.x) .a, ::slotted(.b)::after {color:red} }",
            "@scope (:) to (.) { .x {color:red} } :unknown, .good {color:red} :host(.x)::before {color:red} ::slotted(.x) {color:red}",
        ] {
            let handle = compiled(css.encode_utf16().collect());
            let expected = super::super::legacy_compiled_metadata(handle.model().unwrap()).unwrap();
            assert_eq!(handle.metadata().unwrap(), expected, "{css}");
            assert_eq!(
                super::super::compiled_metadata_with_order(handle.model().unwrap(), false).unwrap(),
                expected,
                "legacy fallback: {css}"
            );
            let streamed = super::super::compiled_metadata_with_order(handle.model().unwrap(), true)
                .unwrap();
            assert_eq!(
                serde_json::from_str::<Value>(&streamed).unwrap(),
                serde_json::from_str::<Value>(&expected).unwrap(),
                "streaming structure: {css}"
            );
            if lexical_map_order() {
                assert_eq!(streamed, expected, "streaming bytes: {css}");
            }
        }
    }

    #[test]
    fn media_wire_values_round_trip_all_feature_kinds() {
        for wire in [
            json!({"kind":"number","value":2.5}),
            json!({"kind":"lengthPx","value":960.0}),
            json!({"kind":"ratio","value":[16.0,9.0]}),
            json!({"kind":"resolutionDppx","value":2.0}),
            json!({"kind":"ident","value":"dark"}),
            json!({"kind":"boolean","value":true}),
            json!({"kind":"boolean","value":false}),
        ] {
            let fact: super::super::MediaFact = serde_json::from_value(wire.clone()).unwrap();
            let native: super::super::FeatureValue = fact.into();
            let returned: super::super::MediaFact = native.into();
            assert_eq!(serde_json::to_value(returned).unwrap(), wire);
        }
    }

    #[test]
    fn user_origin_wire_and_invalid_policy_keep_their_native_meaning() {
        use turbo_dom_core::rtdom::computed_css::selector_policy::SelectorPolicyInspection;
        let origin: super::super::Origin = serde_json::from_str("\"user\"").unwrap();
        let native: super::super::CascadeOrigin = origin.into();
        assert!(matches!(native, super::super::CascadeOrigin::User));
        assert_eq!(
            super::super::selector_policy_metadata(&SelectorPolicyInspection::Invalid),
            json!({"invalid":true})
        );
    }

    #[test]
    fn raw_utf16_units_and_disposed_errors_remain_unchanged() {
        let mut units: Vec<u16> = ".a[data-x='".encode_utf16().collect();
        units.extend([0xd800, 0xdfff, 0]);
        units.extend("'] {color:red}".encode_utf16());
        let mut handle = compiled(units);
        let expected = super::super::legacy_compiled_metadata(handle.model().unwrap()).unwrap();
        assert_eq!(handle.metadata().unwrap(), expected);
        handle.dispose();
        assert_eq!(
            handle.metadata().unwrap_err(),
            "CSSBackendDisposed:CompiledStylesV1"
        );
    }
}
