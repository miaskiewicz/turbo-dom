//! One native answer set per prepared model. Only the owning adapter can prove
//! that current DOM, sheet and selector inputs still produce these answers.
use super::{
    apply_matching_receipt, apply_native_state, fail, parse, Context, Matching, PreparedStyles,
    ResolveInput, ValidatedMatching,
};
use std::collections::{BTreeSet, VecDeque};
use std::mem::size_of;
use std::sync::{Arc, Mutex};
#[path = "css_native_state_cache.rs"]
pub(crate) mod state_cache;
use state_cache::ResultCache;
use turbo_dom_core::rtdom::computed_css::shadow_routes::ContextRoot;

// This cap applies to retention only. Larger default-adapter requests use the
// ordinary complete transport with the caller's original limits.
const MAX_MATCHING_BYTES: usize = 256 * 1024;
const MAX_RESULT_BYTES: usize = 64 * 1024;
const MAX_RESULT_ENTRIES: usize = 8;

fn available_result_bytes(payload_bytes: usize) -> usize {
    MAX_RESULT_BYTES.min(MAX_MATCHING_BYTES.saturating_sub(payload_bytes))
}

struct CachedResult {
    template: Option<String>,
    wire: Box<str>,
    response: Box<str>,
}
impl CachedResult {
    fn bytes(&self) -> usize {
        self.wire.len() + self.response.len() + self.template.as_ref().map_or(0, String::len)
    }
}

#[derive(Default)]
struct SuccessCache {
    entries: VecDeque<CachedResult>,
    bytes: usize,
}
impl SuccessCache {
    fn get(&mut self, wire: &str) -> Option<String> {
        self.get_template(wire, None)
    }
    fn get_template(&mut self, wire: &str, template: Option<&str>) -> Option<String> {
        let index = self.entries.iter().position(|entry| {
            entry.wire.as_ref() == wire && entry.template.as_deref() == template
        })?;
        let entry = self.entries.remove(index)?;
        let response = entry.response.to_string();
        self.entries.push_back(entry);
        Some(response)
    }
    fn retain_full(&mut self, available: usize) {
        self.entries.retain(|entry| entry.template.is_none());
        self.bytes = self.entries.iter().map(CachedResult::bytes).sum();
        while self.bytes > available {
            self.remove(0);
        }
    }
    fn remove(&mut self, index: usize) {
        if let Some(entry) = self.entries.remove(index) {
            self.bytes -= entry.bytes();
        }
    }
    fn retain(&mut self, entry: Option<CachedResult>, available: usize) {
        let Some(entry) = entry else {
            self.entries.clear();
            self.bytes = 0;
            return;
        };
        if let Some(index) = self
            .entries
            .iter()
            .position(|old| old.wire == entry.wire && old.template == entry.template)
        {
            self.remove(index);
        }
        let bytes = entry.bytes();
        while self.entries.len() >= MAX_RESULT_ENTRIES || self.bytes + bytes > available {
            self.remove(0);
        }
        self.bytes += bytes;
        self.entries.push_back(entry);
    }
}

struct PayloadCounter {
    domains: BTreeSet<u32>,
    match_ids: usize,
    answers: usize,
}
impl PayloadCounter {
    fn row(&mut self, domain: u32, matches: &[u32]) {
        self.domains.insert(domain);
        self.match_ids += matches.len();
        self.answers += 1;
    }
}
fn payload_bytes(facts: &Matching) -> usize {
    let mut count = PayloadCounter {
        domains: BTreeSet::new(),
        match_ids: 0,
        answers: 0,
    };
    for row in &facts.selector_answers {
        count.row(row.domain_id, &row.matches);
    }
    for row in &facts.scope_answers {
        count.row(row.domain_id, &row.matches);
    }
    if let Some(context) = &facts.context_answers {
        for row in &context.selector_answers {
            count.row(row.domain_id, &row.matches);
        }
        for row in &context.scope_answers {
            count.row(row.domain_id, &row.matches);
        }
    }
    // Answer domains are shared by all answers that reference them. The
    // temporary domain map drops unreferenced domains after validation.
    let retained_domain_ids: usize = facts
        .domains
        .iter()
        .filter(|domain| count.domains.contains(&domain.id))
        .map(|domain| domain.node_ids.len())
        .sum();
    // Charge one scalar key per retained answer. B-tree and allocator overhead
    // are outside the existing payload-only metric.
    (count.match_ids + retained_domain_ids + count.answers) * size_of::<u32>()
        + facts.context_roots.len() * size_of::<ContextRoot>()
}
fn next_token() -> Result<String, String> {
    static LAST: Mutex<u64> = Mutex::new(0);
    let mut last = LAST
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    *last = last.checked_add(1).ok_or_else(|| fail("TokenOverflow"))?;
    Ok(last.to_string())
}
#[path = "css_native_assembly.rs"]
pub(crate) mod assembly;
#[path = "css_request_template.rs"]
mod templates;

#[derive(Default)]
struct WireCache {
    cache: SuccessCache,
    template: Option<templates::Template>,
}
impl WireCache {
    fn template_bytes(&self) -> usize {
        self.template.as_ref().map_or(0, templates::Template::bytes)
    }
    fn bytes(&self) -> usize {
        self.cache.bytes + self.template_bytes()
    }
}

pub(crate) struct MatchingSlot {
    facts: ValidatedMatching,
    assembly: Option<assembly::Graph>,
    token: String,
    payload_bytes: usize,
    result: Mutex<ResultCache>,
    #[cfg(test)]
    cascade_calls: std::sync::atomic::AtomicUsize,
    #[cfg(test)]
    parse_calls: std::sync::atomic::AtomicUsize,
}
struct ResolvedRequest {
    response: String,
    contexts: Option<Vec<Context>>,
    cache_hit: bool,
}
impl MatchingSlot {
    pub(crate) fn new(wire: &str, limits: &str) -> Result<Self, String> {
        if wire.len() > MAX_MATCHING_BYTES {
            return Err(fail("ResourceLimit"));
        }
        let facts: Matching = parse(wire)?;
        let limits = parse(limits)?;
        let (facts, bytes) = facts.validate(limits, payload_bytes)?;
        let token = next_token()?;
        Ok(Self {
            facts,
            assembly: None,
            payload_bytes: bytes + token.len(),
            result: Mutex::new(ResultCache::default()),
            #[cfg(test)]
            cascade_calls: std::sync::atomic::AtomicUsize::new(0),
            #[cfg(test)]
            parse_calls: std::sync::atomic::AtomicUsize::new(0),
            token,
        })
    }
    pub(crate) fn new_assembly(
        wire: &str,
        limits: &str,
        graph: &str,
    ) -> Result<Option<Self>, String> {
        if graph.len() > MAX_MATCHING_BYTES {
            return Ok(None);
        }
        let mut next = Self::new(wire, limits)?;
        let graph = assembly::Graph::parse(graph, &next.facts)?;
        let bytes = next.payload_bytes.saturating_add(graph.bytes());
        if bytes > MAX_MATCHING_BYTES {
            return Ok(None);
        }
        next.payload_bytes = bytes;
        next.assembly = Some(graph);
        Ok(Some(next))
    }
    pub(crate) fn resolve_assembled(
        &self,
        prepared: &PreparedStyles,
        wire: &str,
    ) -> Result<String, String> {
        let graph = self
            .assembly
            .as_ref()
            .ok_or_else(|| fail("AssemblyUnavailable"))?;
        if let Some(response) = self
            .result
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .wire_cache_mut()
            .and_then(|cache| cache.cache.get_template(wire, Some("assembly-v1")))
        {
            return Ok(response);
        }
        let input = graph.assemble(wire)?;
        input.validate()?;
        #[cfg(test)]
        self.cascade_calls
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let response = super::apply_matching(prepared, input, &self.facts)?;
        let mut retained = self
            .result
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let available =
            available_result_bytes(self.payload_bytes).saturating_sub(retained.template_bytes());
        let bytes = wire
            .len()
            .saturating_add(response.len())
            .saturating_add("assembly-v1".len());
        let entry = (bytes <= available).then(|| CachedResult {
            template: Some("assembly-v1".into()),
            wire: wire.into(),
            response: response.clone().into_boxed_str(),
        });
        retained.retain_wire(entry, available);
        Ok(response)
    }
    #[cfg(test)]
    pub(crate) fn cascade_calls(&self) -> usize {
        self.cascade_calls
            .load(std::sync::atomic::Ordering::Relaxed)
    }
    #[cfg(test)]
    pub(crate) fn parse_calls(&self) -> usize {
        self.parse_calls.load(std::sync::atomic::Ordering::Relaxed)
    }
    pub(crate) fn token(&self) -> &str {
        &self.token
    }
    pub(crate) fn payload_bytes(&self) -> usize {
        self.payload_bytes
            + self
                .result
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .bytes()
    }
    pub(crate) fn resolve(&self, prepared: &PreparedStyles, wire: &str) -> Result<String, String> {
        self.resolve_with_contexts(prepared, wire, false)
            .map(|resolved| resolved.response)
    }
    // G2: compact binary transport for the retained resolve response. Shares the
    // matching facts and cascade with `resolve`; only the output encode differs.
    // The JSON result cache is bypassed (binary is an opt-in bench prototype).
    pub(crate) fn resolve_bin(
        &self,
        prepared: &PreparedStyles,
        wire: &str,
    ) -> Result<Vec<u8>, String> {
        let input: ResolveInput = parse(wire)?;
        input.validate()?;
        #[cfg(test)]
        {
            self.parse_calls
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            self.cascade_calls
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
        super::apply_matching_bin(prepared, input, &self.facts)
    }
    fn resolve_with_contexts(
        &self,
        prepared: &PreparedStyles,
        wire: &str,
        retain_contexts: bool,
    ) -> Result<ResolvedRequest, String> {
        // The live owner and current token were checked before this slot.
        // An exact wire retained only after successful validation and cascade
        // certifies these immutable prepared/matching facts and all budgets.
        if let Some(response) = self
            .result
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .wire(wire)
        {
            return Ok(ResolvedRequest {
                response,
                contexts: None,
                cache_hit: true,
            });
        }
        #[cfg(test)]
        self.parse_calls
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let input: ResolveInput = parse(wire)?;
        input.validate()?;
        #[cfg(test)]
        self.cascade_calls
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let (response, contexts) =
            apply_matching_receipt(prepared, input, &self.facts, retain_contexts)?;
        let mut retained = self
            .result
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let available =
            available_result_bytes(self.payload_bytes).saturating_sub(retained.template_bytes());
        let entry =
            (wire.len().saturating_add(response.len()) <= available).then(|| CachedResult {
                template: None,
                wire: wire.into(),
                response: response.clone().into_boxed_str(),
            });
        retained.retain_wire(entry, available);
        Ok(ResolvedRequest {
            response,
            contexts,
            cache_hit: false,
        })
    }
    pub(crate) fn project_state(
        &self,
        state: &Arc<super::native_state::NativeStyleState>,
        wire: &str,
    ) -> Result<String, String> {
        // Fresh syntax/ABI checks precede lookup; the complete exact options
        // and immutable state identity certify prior successful budget checks.
        let options = crate::css_serialize::validate_projection(state, wire)?;
        if let Some(response) = self
            .result
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .projection(state, wire)
        {
            return Ok(response);
        }
        let response = crate::css_serialize::project_validated_state(state, &options)?;
        self.result
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .retain_projection(state, wire, &response, self.payload_bytes);
        Ok(response)
    }
    pub(crate) fn resolve_assembled_state(
        &self,
        prepared: &PreparedStyles,
        wire: &str,
    ) -> Result<Arc<super::native_state::NativeStyleState>, String> {
        let graph = self
            .assembly
            .as_ref()
            .ok_or_else(|| fail("AssemblyUnavailable"))?;
        if let Some(state) = self
            .result
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .assembled_state(wire)
        {
            return Ok(state);
        }
        #[cfg(test)]
        self.parse_calls
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let input = graph.assemble(wire)?;
        input.validate()?;
        let prefix = self
            .result
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .assembled_prefix(&input);
        if let Some(source) = prefix {
            let state = Arc::new(super::prefix::validate(
                &source,
                prepared,
                input,
                &self.facts,
            )?);
            self.result
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .retain_prefix(&source, wire, Arc::clone(&state), self.payload_bytes);
            return Ok(state);
        }
        #[cfg(test)]
        self.cascade_calls
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let allowance =
            available_result_bytes(self.payload_bytes).saturating_sub(wire.len().saturating_add(1));
        let state = Arc::new(super::apply_state(
            prepared,
            input,
            &self.facts,
            Some(allowance),
        )?);
        self.result
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .retain_assembled_state(wire, Arc::clone(&state), self.payload_bytes);
        Ok(state)
    }
    pub(crate) fn resolve_state(
        &self,
        prepared: &PreparedStyles,
        wire: &str,
    ) -> Result<Arc<super::native_state::NativeStyleState>, String> {
        if let Some(state) = self
            .result
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .state(wire)
        {
            return Ok(state);
        }
        #[cfg(test)]
        self.parse_calls
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let input: ResolveInput = parse(wire)?;
        input.validate()?;
        #[cfg(test)]
        self.cascade_calls
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let state = Arc::new(apply_native_state(prepared, input, &self.facts)?);
        self.result
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .retain_state(wire, Arc::clone(&state), self.payload_bytes);
        Ok(state)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn matching_slot_remains_send_and_sync() {
        fn check<T: Send + Sync>() {}
        check::<super::MatchingSlot>();
    }
    fn entry(wire: &str, response: &str) -> super::CachedResult {
        super::CachedResult {
            template: None,
            wire: wire.into(),
            response: response.into(),
        }
    }
    #[test]
    fn small_remaining_budget_and_duplicate_accounting_stay_bounded() {
        use super::*;
        assert_eq!(available_result_bytes(0), MAX_RESULT_BYTES);
        assert_eq!(available_result_bytes(MAX_MATCHING_BYTES - 8), 8);
        assert_eq!(available_result_bytes(MAX_MATCHING_BYTES), 0);
        assert_eq!(available_result_bytes(usize::MAX), 0);
        let mut cache = SuccessCache::default();
        cache.retain(Some(entry("a", "aaa")), 8);
        cache.retain(Some(entry("b", "bbb")), 8);
        assert_eq!(cache.bytes, 8);
        assert_eq!(cache.get("a").as_deref(), Some("aaa"));
        cache.retain(Some(entry("c", "cccc")), 8);
        assert_eq!(cache.bytes, 5);
        assert_eq!(cache.entries.len(), 1);
        assert_eq!(cache.get("b"), None);
        cache.retain(Some(entry("c", "ccccc")), 8);
        assert_eq!(cache.bytes, 6);
        assert_eq!(cache.entries.len(), 1);
        cache.retain(None, 0);
        assert_eq!(cache.bytes, 0);
        assert!(cache.entries.is_empty());
    }
    #[test]
    fn entry_storage_capacity_does_not_expand_beyond_fixed_bound() {
        use super::*;
        let mut cache = SuccessCache::default();
        for index in 0..64 {
            let wire = index.to_string();
            cache.retain(Some(entry(&wire, "ok")), MAX_RESULT_BYTES);
            assert!(cache.entries.len() <= MAX_RESULT_ENTRIES);
            assert!(cache.entries.capacity() <= MAX_RESULT_ENTRIES);
            assert_eq!(cache.get(&wire).as_deref(), Some("ok"));
            let sum: usize = cache.entries.iter().map(CachedResult::bytes).sum();
            assert_eq!(cache.bytes, sum);
        }
    }
    #[test]
    fn retained_payload_counts_shared_scope_and_context_domains_once() {
        use super::*;
        let facts: Matching = serde_json::from_value(serde_json::json!({
            "domains": [{"id":0,"nodeIds":[1,2,3]}, {"id":1,"nodeIds":[4,5]}, {"id":2,"nodeIds":[99,100]}],
            "selectorAnswers": [{"selectorId":0,"itemId":0,"rootId":null,"domainId":0,"matches":[2]}],
            "scopeAnswers": [{"groupId":0,"boundary":"start","rootId":1,"domainId":0,"matches":[2,3]}],
            "contextAnswers": {
                "selectorAnswers": [{"treeScope":1,"selectorId":1,"itemId":0,"rootId":null,"domainId":1,"matches":[4]}],
                "scopeAnswers": [{"treeScope":1,"groupId":1,"boundary":"end","rootId":4,"domainId":1,"matches":[5]}]
            },
            "contextRoots": [{"treeScope":0,"root":1,"host":null,"parentTreeScope":null}, {"treeScope":1,"root":4,"host":2,"parentTreeScope":0}]
        })).unwrap();
        assert_eq!(
            payload_bytes(&facts),
            14 * size_of::<u32>() + 2 * size_of::<ContextRoot>()
        );
    }
}
