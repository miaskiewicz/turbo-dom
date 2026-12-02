//! Native-owned computed results. No DOM handles or JavaScript references.
#[cfg(test)]
use super::encode_rows;
use super::{result_row, ComputedStyle, RendererDefaults, ResultRow};
use std::collections::BTreeMap;
use std::mem::size_of;
use std::sync::Arc;
use turbo_dom_core::rtdom::computed_css::CssText;

pub(crate) struct NativeStyleState {
    pub(crate) geometry_only: bool,
    order: Box<[u32]>,
    backing: Arc<Backing>,
    pub(crate) receipt: Option<Arc<super::prefix::Receipt>>,
}
struct Backing {
    styles: BTreeMap<u32, ComputedStyle>,
    extras: BTreeMap<u32, RendererDefaults>,
}
fn text_bytes(value: &CssText) -> usize {
    value.as_units().len().saturating_mul(size_of::<u16>())
}
fn map_bytes(values: &BTreeMap<String, CssText>) -> usize {
    values.iter().fold(0usize, |sum, (key, value)| {
        sum.saturating_add(key.len())
            .saturating_add(text_bytes(value))
    })
}
fn style_bytes(style: &ComputedStyle) -> usize {
    let mut bytes =
        map_bytes(&style.values.values).saturating_add(map_bytes(style.custom.as_map()));
    bytes = bytes.saturating_add(2 * size_of::<f64>());
    for key in &style.public_keys {
        bytes = bytes.saturating_add(key.len());
    }
    if let Some(marker) = &style.declared_text_decoration {
        bytes = bytes
            .saturating_add(text_bytes(&marker.value))
            .saturating_add(size_of_val(&marker.origin))
            .saturating_add(2 * size_of::<bool>())
            .saturating_add(2 * size_of::<usize>());
    }
    bytes
}
impl NativeStyleState {
    pub(crate) fn new(
        geometry_only: bool,
        order: Box<[u32]>,
        styles: BTreeMap<u32, ComputedStyle>,
        extras: BTreeMap<u32, RendererDefaults>,
    ) -> Self {
        Self {
            geometry_only,
            order,
            backing: Arc::new(Backing { styles, extras }),
            receipt: None,
        }
    }
    pub(crate) fn order(&self) -> &[u32] {
        &self.order
    }
    fn admits(&self, id: u32) -> bool {
        // new() receives the unique complete batch order; prefix() only narrows
        // that immutable order. Full states need no membership scan.
        if self.order.len() == self.backing.styles.len() {
            return true;
        }
        self.order.iter().any(|candidate| {
            #[cfg(test)]
            MEMBERSHIP_CHECKS.with(|count| count.set(count.get() + 1));
            *candidate == id
        })
    }
    pub(crate) fn style(&self, id: u32) -> Option<&ComputedStyle> {
        self.admits(id)
            .then(|| self.backing.styles.get(&id))
            .flatten()
    }
    pub(crate) fn extras(&self, id: u32) -> Option<&RendererDefaults> {
        self.admits(id)
            .then(|| self.backing.extras.get(&id))
            .flatten()
    }
    pub(crate) fn prefix(&self, order: Box<[u32]>) -> Option<Self> {
        self.order.starts_with(&order).then(|| Self {
            geometry_only: self.geometry_only,
            order,
            backing: Arc::clone(&self.backing),
            receipt: self.receipt.clone(),
        })
    }
    #[cfg(test)]
    pub(crate) fn style_mut(&mut self, id: u32) -> Option<&mut ComputedStyle> {
        self.order
            .contains(&id)
            .then(|| Arc::get_mut(&mut self.backing)?.styles.get_mut(&id))
            .flatten()
    }
    #[cfg(test)]
    pub(crate) fn extras_mut(&mut self, id: u32) -> Option<&mut RendererDefaults> {
        self.order
            .contains(&id)
            .then(|| Arc::get_mut(&mut self.backing)?.extras.get_mut(&id))
            .flatten()
    }
    pub(crate) fn payload_bytes(&self) -> usize {
        let mut bytes =
            size_of::<bool>().saturating_add(self.order.len().saturating_mul(size_of::<u32>()));
        for style in self.backing.styles.values() {
            bytes = bytes
                .saturating_add(size_of::<u32>())
                .saturating_add(style_bytes(style));
        }
        for extras in self.backing.extras.values() {
            bytes = bytes.saturating_add(size_of::<u32>());
            for (name, value) in extras {
                bytes = bytes
                    .saturating_add(name.len())
                    .saturating_add(text_bytes(value));
            }
        }
        bytes.saturating_add(self.receipt.as_ref().map_or(0, |r| r.bytes()))
    }
    pub(crate) fn renderer(&self, id: u32) -> Option<BTreeMap<String, CssText>> {
        let mut values = self.style(id)?.values.values.clone();
        for (name, value) in self.extras(id)? {
            values.insert((*name).to_owned(), value.clone());
        }
        Some(values)
    }
    pub(crate) fn rows(&self) -> Vec<ResultRow> {
        self.order
            .iter()
            .map(|id| {
                result_row(
                    *id,
                    &self.backing.styles[id],
                    self.backing.extras[id].clone(),
                )
            })
            .collect()
    }
    #[cfg(test)]
    pub(crate) fn legacy_wire(&self) -> Result<String, String> {
        encode_rows(self.geometry_only, self.rows())
    }
}

#[cfg(test)]
thread_local! { static MEMBERSHIP_CHECKS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) }; }
#[cfg(test)]
pub(crate) fn take_membership_checks() -> usize {
    MEMBERSHIP_CHECKS.with(|count| count.replace(0))
}
