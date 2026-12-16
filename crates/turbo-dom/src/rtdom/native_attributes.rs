//! Exact native attribute identities; the existing scalar record remains a view.
use super::{AttributeData, DomString};
#[derive(Clone)]
pub(super) struct NativeAttribute {
    pub(super) legacy: AttributeData,
    pub(super) ns: Option<DomString>,
    pub(super) prefix: Option<DomString>,
    pub(super) local: DomString,
    pub(super) qualified: DomString,
}
// DOM-DEVIATION:attribute-null-namespace-priority: Chrome prefers null namespace.
// Chrome looks up a null-namespace attribute before namespaced attributes with
// the same qualified name; ties otherwise retain list order.
pub(super) fn qualified_index(
    rows: &[NativeAttribute],
    spec: bool,
    mut matches: impl FnMut(&NativeAttribute) -> bool,
) -> Option<usize> {
    let mut first = None;
    for (index, record) in rows.iter().enumerate() {
        if matches(record) {
            if spec || record.ns.is_none() {
                return Some(index);
            }
            if first.is_none() {
                first = Some(index);
            }
        }
    }
    first
}
impl NativeAttribute {
    pub(super) fn plain(name: DomString, value: smol_str::SmolStr) -> Self {
        let mut legacy = AttributeData::new(None, name.as_str(), "");
        legacy.value = value;
        Self {
            legacy,
            ns: None,
            prefix: None,
            local: name.clone(),
            qualified: name,
        }
    }
    pub(super) fn from_legacy(legacy: AttributeData) -> Self {
        Self {
            ns: legacy
                .namespace
                .as_ref()
                .map(|value| DomString::from(value.as_str())),
            prefix: legacy
                .prefix
                .as_ref()
                .map(|value| DomString::from(value.as_str())),
            local: DomString::from(legacy.local_name.as_str()),
            qualified: DomString::from(legacy.qualified_name.as_str()),
            legacy,
        }
    }
    pub(super) fn from_units(namespace: Option<&[u16]>, qualified: &[u16], value: &str) -> Self {
        let ns = namespace
            .filter(|units| !units.is_empty())
            .map(DomString::from_units);
        let separator = if ns.is_some() {
            qualified.iter().position(|&unit| unit == 58)
        } else {
            None
        };
        let (prefix, local) = separator.map_or((None, qualified), |index| {
            (Some(&qualified[..index]), &qualified[index + 1..])
        });
        let qualified = DomString::from_units(qualified);
        let legacy = AttributeData::new(ns.as_deref(), &qualified, value);
        Self {
            legacy,
            ns,
            prefix: prefix.map(DomString::from_units),
            local: DomString::from_units(local),
            qualified,
        }
    }
    pub(super) fn extra_bytes(&self) -> usize {
        self.ns.as_ref().map_or(0, DomString::extra_bytes)
            + self.prefix.as_ref().map_or(0, DomString::extra_bytes)
            + self.local.extra_bytes()
            + self.qualified.extra_bytes()
    }
}
impl std::ops::Deref for NativeAttribute {
    type Target = AttributeData;
    fn deref(&self) -> &AttributeData {
        &self.legacy
    }
}
/// Lossless namespace, name and value record for native browser consumers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AttributeDataUtf16 {
    pub namespace: Option<Vec<u16>>,
    pub prefix: Option<Vec<u16>>,
    pub local_name: Vec<u16>,
    pub qualified_name: Vec<u16>,
    pub value: Vec<u16>,
}

#[derive(Default)]
pub(super) struct NativeMutationNames {
    pub(super) name: Option<Box<[u16]>>,
    pub(super) namespace: Option<Box<[u16]>>,
}
impl NativeMutationNames {
    pub(super) fn bytes(&self) -> usize {
        self.name.as_ref().map_or(0, |units| units.len() * 2)
            + self.namespace.as_ref().map_or(0, |units| units.len() * 2)
    }
}
use super::{Handle, NewNode, Tree};
impl Tree {
    pub(super) fn record_native_attribute_names(&mut self, data: &NativeAttribute) {
        if !self.is_recording() {
            return;
        }
        let name = data.local.unpaired_units();
        let namespace = data.ns.as_ref().and_then(DomString::unpaired_units);
        if name.is_some() || namespace.is_some() {
            let index = self.mutation_log.as_ref().unwrap().len() - 1;
            self.mutation_name_units
                .insert(index, NativeMutationNames { name, namespace });
        }
    }
    fn unit_record(&self, owner: Handle, data: &NativeAttribute) -> AttributeDataUtf16 {
        AttributeDataUtf16 {
            namespace: data.ns.as_ref().map(DomString::units),
            prefix: data.prefix.as_ref().map(DomString::units),
            local_name: data.local.units(),
            qualified_name: data.qualified.units(),
            value: self.native_attribute_value(owner, data),
        }
    }
    #[must_use]
    pub fn attributes_units(&self, owner: Handle) -> Vec<AttributeDataUtf16> {
        self.native_attributes(owner)
            .iter()
            .map(|data| self.unit_record(owner, data))
            .collect()
    }
    #[must_use]
    pub fn attribute_data_units(&self, node: Handle) -> Option<AttributeDataUtf16> {
        let data = self.native_attribute_data(node)?;
        Some(self.unit_record(self.attribute_owner(node).unwrap_or(node), data))
    }
    #[must_use]
    pub fn get_attribute_units(&self, owner: Handle, name: &[u16]) -> Option<Vec<u16>> {
        if let Some(overlay) = self.attrs_ov.get(owner) {
            return match overlay {
                super::AttrList::Plain(rows) => {
                    let (qualified, value) = rows
                        .iter()
                        .find(|(qualified, _)| qualified.matches_units(name))?;
                    let data = NativeAttribute::plain(qualified.clone(), value.clone());
                    Some(self.native_attribute_value(owner, &data))
                }
                super::AttrList::Namespaced(rows) => {
                    let index = qualified_index(
                        rows,
                        self.uses_standard(super::DomDecision::AttributeNullNamespacePriority),
                        |data| data.qualified.matches_units(name),
                    )?;
                    Some(self.native_attribute_value(owner, &rows[index]))
                }
            };
        }
        let rows = self.native_attributes(owner);
        let index = qualified_index(
            &rows,
            self.uses_standard(super::DomDecision::AttributeNullNamespacePriority),
            |data| data.qualified.matches_units(name),
        )?;
        Some(self.native_attribute_value(owner, &rows[index]))
    }
    /// Exact qualified-name lookup using Chrome's null-namespace priority.
    #[must_use]
    pub fn attribute_by_qualified_units(
        &self,
        owner: Handle,
        name: &[u16],
    ) -> Option<AttributeDataUtf16> {
        let rows = self.native_attributes(owner);
        let index = qualified_index(
            &rows,
            self.uses_standard(super::DomDecision::AttributeNullNamespacePriority),
            |data| data.qualified.matches_units(name),
        )?;
        Some(self.unit_record(owner, &rows[index]))
    }
    #[must_use]
    pub fn get_attribute_ns_units(
        &self,
        owner: Handle,
        namespace: Option<&[u16]>,
        local: &[u16],
    ) -> Option<Vec<u16>> {
        let namespace = namespace
            .filter(|units| !units.is_empty())
            .map(DomString::from_units);
        let data = self
            .native_attributes(owner)
            .into_iter()
            .find(|data| data.ns == namespace && data.local.matches_units(local))?;
        Some(self.native_attribute_value(owner, &data))
    }
    pub fn attribute_node_units(
        &mut self,
        owner: Handle,
        namespace: Option<&[u16]>,
        local: &[u16],
    ) -> Option<Handle> {
        self.attribute_node_key(
            owner,
            namespace
                .filter(|units| !units.is_empty())
                .map(DomString::from_units),
            DomString::from_units(local),
        )
    }
    pub fn create_attribute_units(
        &mut self,
        namespace: Option<&[u16]>,
        qualified: &[u16],
        value: &[u16],
    ) -> Handle {
        let data =
            NativeAttribute::from_units(namespace, qualified, &String::from_utf16_lossy(value));
        let node = self.push_node(NewNode::Attribute {
            data: Box::new(data.clone()),
            owner: None,
            materialized: true,
        });
        self.retain_native_attribute_value(node, &data, value);
        node
    }
    pub fn set_attribute_ns_units(
        &mut self,
        owner: Handle,
        namespace: Option<&[u16]>,
        qualified: &[u16],
        value: &[u16],
    ) {
        let data =
            NativeAttribute::from_units(namespace, qualified, &String::from_utf16_lossy(value));
        self.set_native_attribute_ns_value(owner, &data);
        self.retain_native_attribute_value(owner, &data, value);
    }
    pub fn set_attribute_units(&mut self, owner: Handle, name: &[u16], value: &[u16]) {
        let name = DomString::from_units(name);
        let rows = self.native_attributes(owner);
        let old = qualified_index(
            &rows,
            self.uses_standard(super::DomDecision::AttributeNullNamespacePriority),
            |data| data.qualified == name,
        )
        .map(|index| rows[index].clone());
        let old_units = if self.is_recording() {
            old.as_ref().and_then(|data| {
                self.attribute_units
                    .get(&(owner, data.ns.clone(), data.local.clone()))
                    .cloned()
            })
        } else {
            None
        };
        let text = String::from_utf16_lossy(value);
        let styled = old.as_ref().is_some_and(|data| data.ns.is_some())
            || self.attribute_change_is_styled(owner, &name, Some(&text));
        let spec = self.uses_standard(super::DomDecision::AttributeNullNamespacePriority);
        let data = self.ensure_attrs(owner).set_qualified(name, &text, spec);
        self.retain_native_attribute_value(owner, &data, value);
        self.sync_attribute_node(owner, &data);
        self.bump_owner_attribute(owner, &data.local, styled);
        self.record_attributes(
            owner,
            &data.local_name,
            old.map(|data| data.value.to_string()),
            data.namespace.as_deref(),
        );
        self.record_old_units(old_units);
        self.record_native_attribute_names(&data);
    }
    pub fn remove_attribute_ns_units(
        &mut self,
        owner: Handle,
        namespace: Option<&[u16]>,
        local: &[u16],
    ) {
        self.remove_native_attribute_ns(
            owner,
            namespace
                .filter(|units| !units.is_empty())
                .map(DomString::from_units)
                .as_ref(),
            &DomString::from_units(local),
        );
    }
    pub fn remove_attribute_units(&mut self, owner: Handle, name: &[u16]) {
        let rows = self.native_attributes(owner);
        let Some(index) = qualified_index(
            &rows,
            self.uses_standard(super::DomDecision::AttributeNullNamespacePriority),
            |data| data.qualified.matches_units(name),
        ) else {
            return;
        };
        let data = &rows[index];
        self.remove_native_attribute_ns(owner, data.ns.as_ref(), &data.local);
    }
}

#[cfg(test)]
mod first_match_differential_tests {
    use super::*;

    fn units(value: &str) -> Vec<u16> {
        value.encode_utf16().collect()
    }

    // This is the pre-optimization implementation, kept as the independent reference.
    fn materialized(tree: &Tree, owner: Handle, name: &[u16]) -> Option<Vec<u16>> {
        let data = tree
            .native_attributes(owner)
            .into_iter()
            .find(|data| data.qualified.matches_units(name))?;
        Some(tree.native_attribute_value(owner, &data))
    }

    fn compare(tree: &Tree, owner: Handle, name: &[u16], expected: Option<&[u16]>) {
        let actual = tree.get_attribute_units(owner, name);
        assert_eq!(actual.as_deref(), expected);
        assert_eq!(actual, materialized(tree, owner, name));
    }

    #[test]
    fn namespace_value_update_preserves_lossless_name_and_attr_identity() {
        let mut tree = Tree::parse("<div></div>");
        let owner = tree.query_selector("div").unwrap();
        let namespace = [117, 114, 110, 58, 0xd800];
        let first = units("p:flag");
        let second = units("q:flag");
        let local = units("flag");
        tree.set_attribute_ns_units(owner, Some(&namespace), &first, &[0xd800, 65]);
        let original = tree
            .attribute_node_units(owner, Some(&namespace), &local)
            .unwrap();
        tree.set_attribute_ns_units(owner, Some(&namespace), &second, &[0xdc00, 66]);
        assert_eq!(
            tree.attribute_node_units(owner, Some(&namespace), &local),
            Some(original)
        );
        let data = tree.attribute_data_units(original).unwrap();
        assert_eq!(data.namespace.as_deref(), Some(namespace.as_slice()));
        assert_eq!(data.prefix.as_deref(), Some(units("p").as_slice()));
        assert_eq!(data.qualified_name, first);
        assert_eq!(data.value, [0xdc00, 66]);
        assert_eq!(tree.get_attribute_units(owner, &second), None);
        let replacement = tree.create_attribute_units(Some(&namespace), &second, &[67]);
        assert_eq!(
            tree.set_attribute_node(owner, replacement),
            Ok(Some(original))
        );
        assert_eq!(tree.attribute_owner(original), None);
        assert_eq!(
            tree.attribute_data_units(replacement)
                .unwrap()
                .qualified_name,
            second
        );
        assert_eq!(tree.attribute_owner(replacement), Some(owner));
    }

    #[test]
    fn parsed_overlay_surrogate_namespace_order_and_attr_lifecycle() {
        let mut tree = Tree::parse("<div data-x='parsed'></div><p></p>");
        let element = tree.get_elements_by_tag_name("div")[0];
        let other = tree.get_elements_by_tag_name("p")[0];
        let name = units("data-x");
        compare(&tree, element, &name, Some(&units("parsed")));
        compare(&tree, element, &units("missing"), None);
        tree.set_attribute_units(element, &name, &units("overlay"));
        compare(&tree, element, &name, Some(&units("overlay")));
        tree.remove_attribute_units(element, &name);
        compare(&tree, element, &name, None);
        tree.set_attribute_units(element, &name, &units("reinsert"));
        compare(&tree, element, &name, Some(&units("reinsert")));

        let mut lone_name = units("data-");
        lone_name.push(0xd800);
        let lone_value = [0xd800, 0x61, 0xdc00];
        tree.set_attribute_units(element, &lone_name, &lone_value);
        compare(&tree, element, &lone_name, Some(&lone_value));
        let mut different_name = units("data-");
        different_name.push(0xdc00);
        compare(&tree, element, &different_name, None);

        let ns_a = units("urn:a");
        let ns_b = units("urn:b");
        let qualified = units("p:shared");
        let local = units("shared");
        tree.set_attribute_ns_units(element, Some(&ns_a), &qualified, &units("first"));
        tree.set_attribute_ns_units(element, Some(&ns_b), &qualified, &units("second"));
        compare(&tree, element, &qualified, Some(&units("first")));
        compare(&tree, element, &lone_name, Some(&lone_value));
        tree.remove_attribute_ns_units(element, Some(&ns_a), &local);
        compare(&tree, element, &qualified, Some(&units("second")));
        tree.set_attribute_ns_units(element, Some(&ns_a), &qualified, &units("third"));
        compare(&tree, element, &qualified, Some(&units("second")));

        let attr = tree
            .attribute_node_units(element, None, &lone_name)
            .unwrap();
        assert_eq!(tree.attribute_owner(attr), Some(element));
        tree.set_attribute_value(attr, "attached");
        compare(&tree, element, &lone_name, Some(&units("attached")));
        tree.set_attribute_units(element, &lone_name, &lone_value);
        assert_eq!(tree.attribute_data_units(attr).unwrap().value, lone_value);
        tree.remove_attribute_node(element, attr).unwrap();
        assert_eq!(tree.attribute_owner(attr), None);
        compare(&tree, element, &lone_name, None);
        tree.set_attribute_node(other, attr).unwrap();
        compare(&tree, other, &lone_name, Some(&lone_value));
        compare(&tree, element, &lone_name, None);
    }
}
