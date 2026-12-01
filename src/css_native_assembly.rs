//! Immutable native assembly inputs belong to one prepared/matching token.
use super::super::{
    add, fail, parse, Context, Limits, ResolveInput, Target, Usage, ValidatedMatching,
};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::mem::size_of;
#[cfg(test)]
thread_local! {
    pub(crate) static ASSEMBLED_TARGETS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    pub(crate) static PARENT_READS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    pub(crate) static CLONED_CONTEXTS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    pub(crate) static COPIED_PATH_UNITS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Snapshot {
    abi_version: u32,
    document_id: u32,
    nodes: Vec<Node>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Node {
    id: u32,
    parent: u32,
    inline: Option<Vec<u16>>,
}
pub(super) struct Graph {
    document: u32,
    nodes: BTreeMap<u32, Node>,
    bytes: usize,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Request {
    abi_version: u32,
    target_id: u32,
    context: Context,
    limits: Limits,
}
struct ExpansionBudget {
    context_units: Option<usize>,
    paths: usize,
    input: usize,
    limits: Limits,
}
impl ExpansionBudget {
    fn new(context: &Context, limits: Limits) -> Self {
        let mut usage = Usage::default();
        let context_units = usage
            .context(context, None, limits)
            .ok()
            .map(|()| usage.input);
        Self {
            context_units,
            paths: 0,
            input: 0,
            limits,
        }
    }
    fn includes(&mut self, target: &Target) -> bool {
        let Some(context_units) = self.context_units else {
            return false;
        };
        add(&mut self.paths, target.path.len(), self.limits.path_nodes)
            .and_then(|()| {
                add(
                    &mut self.input,
                    target.inline.as_ref().map_or(0, Vec::len),
                    self.limits.input_units,
                )
            })
            .and_then(|()| add(&mut self.input, context_units, self.limits.input_units))
            .is_ok()
    }
}
fn validate_context(facts: &ValidatedMatching, document: u32) -> Result<(), String> {
    let context = facts
        .contexts
        .first()
        .ok_or_else(|| fail("AssemblyContext"))?;
    if facts.contexts.len() != 1
        || context.root != document
        || context.tree_scope != document
        || context.host.is_some()
        || context.parent_tree_scope.is_some()
    {
        return Err(fail("AssemblyContext"));
    }
    Ok(())
}
impl Graph {
    pub(super) fn parse(wire: &str, facts: &ValidatedMatching) -> Result<Self, String> {
        let snapshot: Snapshot = parse(wire)?;
        if snapshot.abi_version != 1 {
            return Err(fail("AbiVersion"));
        }
        validate_context(facts, snapshot.document_id)?;
        let mut graph = Self {
            document: snapshot.document_id,
            nodes: BTreeMap::new(),
            bytes: size_of::<u32>(),
        };
        for node in snapshot.nodes {
            if node.id == graph.document || graph.nodes.contains_key(&node.id) {
                return Err(fail("DuplicateTarget"));
            }
            graph.bytes += size_of::<Node>()
                + node
                    .inline
                    .as_ref()
                    .map_or(0, |v| v.len() * size_of::<u16>());
            graph.nodes.insert(node.id, node);
        }
        graph.validate_paths()?;
        Ok(graph)
    }
    fn validate_paths(&self) -> Result<(), String> {
        let mut states = BTreeMap::from([(self.document, true)]);
        let mut path = Vec::new();
        // A proven suffix belongs to this immutable graph. Reuse it across
        // starting nodes without changing their ascending validation order.
        for start in self.nodes.keys() {
            let mut id = *start;
            loop {
                match states.get(&id) {
                    Some(true) => break,
                    Some(false) => return Err(fail("InvalidPath")),
                    None => {}
                }
                #[cfg(test)]
                PARENT_READS.with(|count| count.set(count.get() + 1));
                let node = self.nodes.get(&id).ok_or_else(|| fail("MissingParent"))?;
                states.insert(id, false);
                path.push(id);
                id = node.parent;
            }
            for id in path.drain(..) {
                states.insert(id, true);
            }
        }
        Ok(())
    }
    pub(super) fn bytes(&self) -> usize {
        self.bytes
    }
    fn path(&self, mut id: u32) -> Result<Vec<u32>, String> {
        let mut path = Vec::new();
        let mut visited = BTreeSet::new();
        while id != self.document {
            if !visited.insert(id) {
                return Err(fail("InvalidPath"));
            }
            #[cfg(test)]
            PARENT_READS.with(|count| count.set(count.get() + 1));
            let node = self.nodes.get(&id).ok_or_else(|| fail("MissingParent"))?;
            path.push(id);
            id = node.parent;
        }
        path.push(self.document);
        Ok(path)
    }
    fn target(&self, path: &[u32], index: usize, mut context: Context) -> Target {
        #[cfg(test)]
        COPIED_PATH_UNITS.with(|count| count.set(count.get() + path.len() - index));
        let node = &self.nodes[&path[index]];
        context.is_root = node.parent == self.document;
        Target {
            id: node.id,
            subject_id: Some(node.id),
            parent_id: (node.parent != self.document).then_some(node.parent),
            path: path[index..].to_vec(),
            implicit_scope_root: self.document,
            tree_scope: self.document,
            scope_depth: 0,
            pseudo: None,
            inline: node.inline.clone(),
            context,
            host_of: None,
            assigned_slot: None,
            container_ancestors: None,
        }
    }
    fn targets(&self, path: &[u32], context: Context, limits: Limits) -> Vec<Target> {
        let mut targets = Vec::with_capacity(path.len() - 1);
        let mut budget = ExpansionBudget::new(&context, limits);
        for index in (1..path.len() - 1).rev() {
            #[cfg(test)]
            CLONED_CONTEXTS.with(|count| count.set(count.get() + 1));
            let target = self.target(path, index, context.clone());
            let included = budget.includes(&target);
            targets.push(target);
            // Keep the failing target so the resolver still observes all
            // earlier style/route errors before the original budget error.
            if !included {
                return targets;
            }
        }
        targets.push(self.target(path, 0, context));
        targets
    }
    pub(super) fn assemble(&self, wire: &str) -> Result<ResolveInput, String> {
        let request: Request = parse(wire)?;
        if request.abi_version != 1 {
            return Err(fail("AbiVersion"));
        }
        if request.context.is_root {
            return Err(fail("AssemblyContext"));
        }
        if !self.nodes.contains_key(&request.target_id) {
            return Err(fail("MissingTarget"));
        }
        let path = self.path(request.target_id)?;
        if path.len() - 1 > request.limits.targets {
            return Err(fail("ResourceLimit"));
        }
        let targets = self.targets(&path, request.context, request.limits);
        #[cfg(test)]
        ASSEMBLED_TARGETS.with(|count| count.set(count.get() + targets.len()));
        Ok(ResolveInput {
            abi_version: request.abi_version,
            targets,
            limits: request.limits,
        })
    }
}
