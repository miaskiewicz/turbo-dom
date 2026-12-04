import {createNativeAssemblyRequests} from './css-native-assembly.mjs';
import {encodeCssRequestState} from './css-rust-wire.mjs';
import {createStyleStateSession} from './css-native-style-state.mjs';
import { matchingIntrinsicsIntact } from './css-matching-integrity.mjs';
import { readCssFactsNavigator } from './css-facts-navigator.mjs';
import { createSharedRouting } from './css-shared-routing.mjs';
import { compileSharedShadowFacts } from './css-shared-shadow-facts.mjs';
import {
	SharedMap,
	sharedInvoke,
	sharedDefine,
	sharedAppend,
} from "./css-shared-codec.mjs";
import {
	sharedApply,
	sharedIsArray,
	sharedKeys,
	sharedDescriptor,
	sharedEntries,
	sharedFromEntries,
} from "./css-shared-codec.mjs";
// Private ABI orchestration. CSS parsing, cascade and property policy stay in Rust.
// captureSnapshot must be the trusted native snapshot producer. Reflection below
// copies already-owned data; it neither brands arbitrary objects nor proves a
// Proxy trap-free. Original hook/Proxy errors propagate unchanged.
import { createSharedComputedStyle } from "./css-gcs-factory.mjs";
import { captureCssSources } from "./css-sources.mjs";
import { parseSelectorList } from "./selectors.mjs";
import { newFeatures, scanSelectorList, splitStyleRules, foldRawText, buildElementSignature } from "./css-element-signature.mjs";
import {
	compileSharedPrograms,
	collectSharedAnswers,
} from "./css-shared-programs.mjs";
import { resolveSharedContainers } from "./css-shared-container.mjs";
import {
	sharedUnits as units,
	sharedText,
	sharedDecode as decode,
	sharedEncode,
} from "./css-shared-codec.mjs";
function required(value, name) {
	if (typeof value !== "function")
		throw new TypeError(`turbo-dom: shared adapter requires ${name}`);
	return value;
}
function call(backend, name, request) {
	return decode(
		sharedInvoke(required(backend[name], name), backend, [
			sharedEncode(request),
		]),
	);
}
function isScalar(value) {
	return (
		value === null ||
		sharedApply("arrayIncludes", ["string", "number", "boolean"], typeof value)
	);
}
const plainPrototype = Object.prototype;
const prototypeOf = Object.getPrototypeOf;
function primitive(value, budget, depth) {
	if (depth > budget.maxDepth)
		throw new RangeError("CSS provider snapshot depth");
	if (isScalar(value)) return value;
	if (typeof value !== "object")
		throw new TypeError("CSS provider snapshot is not primitive data");
	const output = primitiveContainer(value);
	const keys = sharedKeys(value);
	for (let index = 0; index < keys.length; index++) {
		const key = keys[index];
		if (--budget.remaining < 0)
			throw new RangeError("CSS provider snapshot entries");
		const descriptor = sharedDescriptor(value, key);
		if (!descriptor || !("value" in descriptor))
			throw new TypeError("CSS provider snapshot accessor");
		sharedDefine(output, key, {
			value: primitive(descriptor.value, budget, depth + 1),
			enumerable: true,
			writable: true,
			configurable: true,
		});
	}
	return output;
}
function primitiveContainer(value) {
	const proto = prototypeOf(value);
	if (sharedIsArray(value)) return [];
	if (proto !== plainPrototype && proto !== null)
		throw new TypeError("CSS provider snapshot opaque object");
	return {};
}
function cleanRecord(record) {
	const output = {};
	const keys = sharedKeys(record);
	for (let index = 0; index < keys.length; index++) {
		const key = keys[index];
		if (key === "element") continue;
		const descriptor = sharedDescriptor(record, key);
		if (!descriptor || !("value" in descriptor))
			throw new TypeError("CSS provider snapshot accessor");
		sharedDefine(output, key, { value: descriptor.value, enumerable: true });
	}
	return output;
}
export function sharedProviderSnapshot(snapshot, policy) {
	if (
		!Number.isSafeInteger(policy.maxDepth) ||
		policy.maxDepth < 0 ||
		!Number.isSafeInteger(policy.maxEntries) ||
		policy.maxEntries < 0
	)
		throw new TypeError("CSS provider snapshot policy");
	if (snapshot.records.length + snapshot.roots.length > policy.maxEntries)
		throw new RangeError("CSS provider snapshot entries");
	const clean = cleanRecord;
	return primitive(
		{
			roots: sharedApply("arrayMap", snapshot.roots, clean),
			used: snapshot.used,
			records: sharedApply("arrayMap", snapshot.records, clean),
		},
		{ maxDepth: policy.maxDepth, remaining: policy.maxEntries },
		0,
	);
}
function identities(response, id, property) {
	if (
		response.abiVersion !== 1 ||
		response.id !== id ||
		response.property !== property
	)
		throw new Error("CSS used projection identity");
	return response.result;
}
function absentMetric(result) {
	if (result?.status !== "unavailable") return null;
	if (result.reason === "excluded") return { status: "noBox" };
	if (result.reason === "inline_box") return { status: "nonAtomicInline" };
	return null;
}
function metric(result, dimension) {
	const absent = absentMetric(result);
	if (absent) return absent;
	if (result?.status !== "used_box")
		throw new Error(
			"CanonicalUsedMeasurementUnavailable:" + sharedEncode(result),
		);
	return {
		status: "pixels",
		content: result.geometry.contentBox[dimension],
		border: result.geometry.borderBox[dimension],
	};
}
function axisDimension(axis) {
	if (axis === "horizontal") return "width";
	if (axis === "vertical") return "height";
	throw new Error("CSS used projection axis");
}
function publicRow(row, backend, profile, limits) {
	const target = {
		id: row.id,
		values: sharedEntries(row.rendererValues),
		publicKeys: row.publicKeys,
		fontSizePx: row.fontSizePx,
		declaredTextDecoration: row.declaredTextDecoration
			? {
					value: row.declaredTextDecoration.value,
					origin: row.declaredTextDecoration.origin,
				}
			: null,
	};
	const request = {
		abiVersion: 1,
		targets: [target],
		textDecoration: profile.textDecoration,
		includeUsedProperties: true,
		limits: limits.serialize(target),
	};
	const result = call(backend, "serializeCssomV1", request);
	if (
		result.abiVersion !== 1 ||
		result.targets.length !== 1 ||
		result.targets[0].id !== row.id
	)
		throw new Error("CSS serialization identity");
	return {
		...row,
		values: sharedFromEntries(result.targets[0].values),
		usedProperties: result.targets[0].usedProperties,
	};
}
function uses(sources, snapshot, ua, profile, routing) {
	const root = snapshot.documentId;
	const documentRoot = sharedApply(
		"arrayFind",
		snapshot.records,
		(row) => row.kind === "element" && row.parent === root,
	)?.id;
	if (documentRoot === undefined)
		throw new Error("CSS original document element missing");
	const uaUse = (id) => ({
		sourceId: id,
		origin: "userAgent",
		treeScope: root,
		scopeDepth: 0,
		disabled: false,
		media: null,
		implicitScopeRoot: documentRoot,
	});
	return sharedAppend(
		sharedAppend(
            ua.documentText ? [uaUse(0), uaUse(1)] : [uaUse(0)],
            routing ? shadowUserAgentUses(snapshot, routing) : [],
        ),
		sharedApply("arrayMap", sources.uses, (use) => ({
			sourceId: use.sourceId + 2,
			origin: "author",
			treeScope: use.scopeId,
			scopeDepth: routing ? routing.scopeDepth(use.scopeId) : profile.scopeDepth(use.scopeId, snapshot),
			disabled: use.disabled,
			media: use.sheetMedia.length
				? units(sharedApply("arrayJoin", use.sheetMedia, ", "))
				: use.ownerMedia
					? units(use.ownerMedia)
					: null,
			implicitScopeRoot: use.implicitScopeRootId,
		})),
	);
}
function tryParseSelectors(prelude) {
	try { return parseSelectorList(prelude); }
	catch { return null; }
}
// Classify one author source's selectors into the gate accumulator. The whole-sheet text is
// split into flat rule preludes (classified by the sound AST gate, which yields tight
// relevance guards). When it cannot be split with certainty — an at-rule (scoping /
// container query / cascade layer), CSS nesting, or malformed text — the memo is disabled
// for this stylesheet, because those semantics are not captured by a per-element signature.
function foldAuthorSource(text, acc) {
	const preludes = splitStyleRules(text);
	if (preludes === null) { acc.bounded = false; return; }
	for (let index = 0; index < preludes.length; index++) {
		const parsed = tryParseSelectors(preludes[index]);
		if (parsed === null) acc.bounded = false;
		else scanSelectorList(parsed, acc);
	}
}
// Classify the selector features of a captured version (author sources + UA sheet). Any
// off-path feature anywhere leaves `bounded` false so the factory disables the per-element
// memo for this stylesheet. Pure; once per version. Soundness argument: css-element-signature.mjs.
function captureFeatures(sources, ua) {
	const features = newFeatures();
	const authored = sources.sources;
	for (let index = 0; index < authored.length; index++) foldAuthorSource(authored[index].text, features);
	foldRawText(asText(ua.text), features);
	if (ua.documentText) foldRawText(asText(ua.documentText), features);
	return features;
}
// UA source text may arrive as a UTF-16 code-unit array (the wire form) or a string.
function asText(value) {
	return typeof value === 'string' ? value : sharedText(value);
}
// The prepare-semantics fingerprint of a version: which sheets apply, their origin /
// disabled state / media / scope depth. Shared by every element of a version and prepended
// to each per-element signature, so disabling a sheet or changing its media forces a miss
// (neither is folded into compileKey). The scope ROOT node ids are deliberately NOT keyed:
// their record positions drift as the document grows across re-renders (which defeated every
// hit), and the only sub-document scoping — `@scope` (an at-rule, so the splitter bails and
// the memo is disabled) and shadow trees (bulk is never armed for them) — cannot reach an
// armed stylesheet, so an element's scope membership is already fixed by its path signature.
function usesFingerprint(rows) {
	let text = '';
	for (let index = 0; index < rows.length; index++) {
		const use = rows[index];
		text += '\u0004' + use.sourceId + ';' + use.origin + ';' + use.disabled + ';' +
			(use.media === null ? '' : sharedApply('arrayJoin', use.media, ',')) + ';' + use.scopeDepth;
	}
	return text;
}
function routedTarget(snapshot, record, facts, profile) {
  const id = record.id;
  return {
    id, subjectId: id, parentId: facts.parentId, path: facts.path,
    treeScope: facts.treeScope, scopeDepth: facts.scopeDepth,
    implicitScopeRoot: snapshot.documentId, pseudo: null, inline: record.inlineUnits,
    hostOf: facts.hostOf, assignedSlot: facts.assignedSlot,
    context: profile.targetContext(record, { root: record.parent === snapshot.documentId, pseudo: null, snapshot }),
  };
}

function compactCapture(active, profile, pseudo, metadata) {
  if (!profile.compactCascade || pseudo || !active.routing) return false;
  const {snapshot} = active;
  return snapshot.roots.length === 1 &&
    !sharedApply("arraySome", metadata.groups, group => group.kind === "Container");
}

// Routing has already checked every parent and rejected cycles. Matching keeps
// its document-wide domains even when only this inheritance chain is cascaded.
function inheritanceTargets(snapshot, resultId, routing, profile) {
  const chain = [], parentFirst = [];
  for (let id = resultId; id !== null;) {
    const facts = routing.targetFacts(id);
    sharedApply("arrayPush", chain, routedTarget(snapshot, snapshot.records[routing.recordIndex(id)], facts, profile));
    id = facts.parentId;
  }
  for (let i = chain.length - 1; i >= 0; i--) sharedApply("arrayPush", parentFirst, chain[i]);
  return parentFirst;
}

function capturedChainRequest(active, element, profile, limits, matching, requestWires, allowComplete = false) {
  const {snapshot, routing, context, backend} = active;
  const resultId = snapshot.nodeId(element);
  const targets = inheritanceTargets(snapshot, resultId, routing, profile);
  if (!allowComplete && targets.length === routing.targetOrder.length) return null;
  const {mechanical} = matching;
  function requestFor(rows) {
    const request = {
      abiVersion: 1, targets: rows, contextRoots: routing.contextRoots, ...mechanical,
      limits: limits.resolve({snapshot, targets: rows, mechanical}),
    };
    if (matching.wire !== undefined) sharedInvoke(wireSet, requestWires, [request, matching]);
    return request;
  }
  const request = requestFor(targets);
  if (profile.targetProjection) request.outputTargetId = resultId;
  const provider = {
    namespace: snapshot.records[routing.recordIndex(resultId)].namespaceUnits, pseudo: null,
    world: profile.world(context, snapshot), backendIdentity: profile.backendIdentity(backend),
  };
  return {
    resultId, request,
    get fullRequest() {
      return requestFor(defaultRoutedTargets(snapshot, element, profile, routing).targets);
    },
    materializeProvider: () => ({
      ...provider, snapshot: sharedProviderSnapshot(snapshot, limits.providerSnapshot(snapshot)),
    }),
  };
}
// The default capture already proved each element's composed inheritance route.
function defaultRoutedTargets(snapshot, element, profile, routing) {
  const rows = [], order = routing.targetOrder;
  const resultId = snapshot.nodeId(element);
  let ordered = true, subject;
  for (let index = 0; index < snapshot.records.length; index++) {
    const record = snapshot.records[index];
    if (record.kind !== "element") continue;
    const id = record.id, facts = routing.targetFacts(id);
    if (id === resultId) subject = record;
    if (id !== order[rows.length]) ordered = false;
    sharedApply("arrayPush", rows, routedTarget(snapshot, record, facts, profile));
  }
  const targets = ordered && order.length === rows.length ? rows : parentFirstTargets(rows, routing);
  return { targets, resultId, subject };
}
function targets(snapshot, pseudo, element, profile, routing, useCapturedRoutes) {
  if (useCapturedRoutes && routing && !pseudo) return defaultRoutedTargets(snapshot, element, profile, routing);
	const byId = new SharedMap(
		sharedApply("arrayMap", snapshot.records, (row) => [row.id, row]),
	);
	let targets = sharedApply(
		"arrayMap",
		sharedApply(
			"arrayFilter",
			snapshot.records,
			(row) => row.kind === "element",
		),
		(row) => {
			const parent = sharedApply("mapGet", byId, row.parent);
			return {
				id: row.id,
				subjectId: row.id,
				parentId: parent?.kind === "element" ? parent.id : null,
				path: row.physicalPath,
				treeScope: row.treeScope,
				scopeDepth: routing ? routing.scopeDepth(row.treeScope) : profile.scopeDepth(row.treeScope, snapshot),
				implicitScopeRoot: snapshot.documentId,
				pseudo: null,
				inline: row.inlineUnits,
				hostOf: null,
				assignedSlot: null,
                ...(routing ? routing.targetFacts(row.id) : {}),
				context: profile.targetContext(row, {
					root: row.parent === snapshot.documentId,
					pseudo: null,
					snapshot,
				}),
			};
		},
	);
	if (routing) targets = parentFirstTargets(targets, routing);
	let resultId = snapshot.nodeId(element);
	if (pseudo) {
		const subject = sharedApply(
			"arrayFind",
			targets,
			(row) => row.id === resultId,
		);
		if (!subject) throw new Error("CSS original pseudo subject missing");
		const id = nextPseudoId(snapshot.records);
		const name = sharedApply("stringStartsWith", pseudo, "::")
			? sharedApply("stringSlice", pseudo, 2)
			: pseudo;
		sharedApply("arrayPush", targets, {
			...subject,
			id,
			parentId: resultId,
			pseudo: name,
			inline: null,
			context: profile.targetContext(sharedApply("mapGet", byId, resultId), {
				root: false,
				pseudo: name,
				snapshot,
			}),
		});
		resultId = id;
	}
	return { targets, resultId };
}
/** Explicit caller environment, limits and trusted snapshot; no runtime defaults. */
const cacheOwn = Object.hasOwn;
const cacheFreeze = Object.freeze;
const cacheCreate = Object.create;
const RequestWires = WeakMap;
const wireGet = WeakMap.prototype.get, wireSet = WeakMap.prototype.set;
const maximumMatchingWire = 256 * 1024;

function freezeMatchData(value) {
 if (value === null || typeof value !== 'object') return value;
 const keys = sharedKeys(value);
 for (let index = 0; index < keys.length; index++) freezeMatchData(value[keys[index]]);
 return cacheFreeze(value);
}
function collectContextMatches(facts, active, trustedUnscoped = false) {
 const { snapshot, context, contextual, routing, navigator } = active;
 facts.contextual ??= compileSharedShadowFacts(facts.metadata, navigator !== undefined);
 return facts.contextual.collect(snapshot, context.document, contextual, routing, navigator, trustedUnscoped);
}
function canCacheMatching(active, enabled) {
 // In one document root, the exact navigator fixes node membership, order
 // and every scope ancestor.
 return enabled && active.navigator !== undefined && active.snapshot.roots.length === 1 && matchingIntrinsicsIntact();
}
function matchingEntry(facts, active, prepared, enabled, useCapturedRoutes) {
 if (!canCacheMatching(active, enabled)) {
  facts.cachedMatching = null;
  return { mechanical: collectContextMatches(facts, active), wire: undefined };
 }
 const previous = facts.cachedMatching;
 if (previous?.navigator === active.navigator && previous.limits === active.contextual &&
     previous.prepared === prepared) return previous;
 facts.cachedMatching = null;
 const mechanical = collectContextMatches(facts, active, useCapturedRoutes);
 const wire = sharedEncode(mechanical);
 if (wire.length > maximumMatchingWire) return { mechanical, wire: undefined };
 const entry = { navigator: active.navigator, limits: active.contextual, prepared, mechanical: freezeMatchData(mechanical), wire };
 facts.cachedMatching = entry;
 return entry;
}
function targetRequest(request, entry) {
 const remainder = cacheCreate(null);
 const keys = sharedKeys(request);
 for (let index = 0; index < keys.length; index++) {
  const key = keys[index];
  if (!cacheOwn(entry.mechanical, key))
   sharedDefine(remainder, key, sharedDescriptor(request, key));
 }
 return remainder;
}
function encodeTargetRequest(request, entry) { return sharedEncode(targetRequest(request, entry)); }
function encodeMatchingRequest(request, entry) {
 return sharedApply('stringSlice', encodeTargetRequest(request, entry), 0, -1) + ',' + sharedApply('stringSlice', entry.wire, 1);
}

export function createSharedCssAdapter(options) {
 return createAdapter(options, false);
}
// Only the public default adapter owns the native capture and JSON policy.
export function createDefaultSharedCssAdapter(options, cacheMatching, useCapturedRoutes = false, modelKeys, statePolicy, requestState = false, assemblyMode = false) {
 // The public default (npm) adapter certifies its renderToken, so it opts into the
 // factory's warm short-circuit. The generic shared adapter never does.
 return createAdapter(options, cacheMatching, useCapturedRoutes, modelKeys, statePolicy, requestState, assemblyMode, true);
}
function capturedSources(capture, document, snapshot, context) {
  if (capture !== undefined) return sharedInvoke(capture, undefined, [snapshot, context]);
  return captureCssSources(document, {nodeId: snapshot.nodeId, scopeId: snapshot.nodeId});
}

function assemblySession(mode, context, retained, state) {
 if(!mode || !context)return undefined;
 return createNativeAssemblyRequests(context,
    prepared => sharedInvoke(wireGet,retained,[prepared]),
    (prepared,slot) => sharedInvoke(wireSet,retained,[prepared,slot]),state);
}
function validateAdapterInputs({ selectBackend, readContext, captureSnapshot, captureSelectorFacts, captureSourceFacts, profile, limits, measureScene }) {
	if (captureSelectorFacts !== undefined) required(captureSelectorFacts, 'captureSelectorFacts');
	if (captureSourceFacts !== undefined) required(captureSourceFacts, 'captureSourceFacts');
	const callbacks = { selectBackend, readContext, captureSnapshot, measureScene };
	const names = sharedKeys(callbacks);
	for (let index = 0; index < names.length; index++)
		required(callbacks[names[index]], names[index]);
	requireMethods(
		limits,
		["compile", "prepare", "matching", "resolve", "serialize", "property", "providerSnapshot"],
		"limits",
	);
	requireMethods(
		profile,
		["environment", "targetContext", "scopeDepth", "world", "backendIdentity"],
		"profile",
	);
}

function createAdapter({
	selectBackend,
	readContext,
	captureSnapshot,
	captureSelectorFacts,
	captureSourceFacts,
	profile,
	limits,
	measureScene,
    assemblyContext,
    resetContext,
}, cacheMatching, useCapturedRoutes = false, modelKeys, statePolicy, requestState = false, assemblyMode, trustRenderToken = false) {
	validateAdapterInputs({ selectBackend, readContext, captureSnapshot, captureSelectorFacts, captureSourceFacts, profile, limits, measureScene });
	let active = null;
	let captureMemo = null;
	// A freshly built document capture is held here, NOT in captureMemo, until the
	// read that produced it finishes the full codec (compile + prepare + resolve)
	// without throwing. A read whose codec rejects poisoned/foreign sources throws
	// before the pending capture is promoted, so captureMemo never retains a capture
	// built while a prototype/global/source alias was poisoned, and a later clean
	// read at the same certified context rebuilds instead of re-serving / re-throwing
	// on the tainted snapshot. Only a clean capture is ever committed or reused.
	let pendingCapture = null;
	// Batch memo (G1/B1/B2): the shared all-elements request + its decoded response
	// for the current (renderToken, prepared). Rebuilt when either changes; cleared on
	// reset/dispose. Only armed on the certified default path (see maybeBulkRequest).
	let bulkState = null;
	let selectedBackend = null;
	const requestWires = new RequestWires();
 const retainedMatching = new RequestWires();
 const retainedTemplates = new RequestWires();
 const stateSession = statePolicy === undefined ? null : createStyleStateSession(statePolicy);
 const assembly = assemblySession(assemblyMode, assemblyContext, retainedMatching, stateSession);
 const templateRequests = new RequestWires();
 const projectionRequest = result => {
  if(requestState)sharedInvoke(wireSet,templateRequests,[result.request,true]);
  return stateSession ? stateSession.request(result) : result;
 };
	function fullStyleRequest(element, pseudo, context, metadata, prepared, snapshot, matching) {
		const {mechanical} = matching;
		const selected = targets(snapshot, pseudo, element, profile, active.routing, useCapturedRoutes);
		const request = {
			abiVersion: 1,
			targets: selected.targets,
			contextRoots: active.routing?.contextRoots ?? sharedApply("arrayMap", snapshot.roots, (root) => ({
				treeScope: root.id,
				root: root.id,
				host: root.host,
				parentTreeScope: root.parentScope,
			})),
			...mechanical,
			limits: limits.resolve({
				snapshot,
				targets: selected.targets,
				mechanical,
			}),
		};
		if (matching.wire !== undefined) sharedInvoke(wireSet, requestWires, [request, matching]);
		const world = profile.world(context, snapshot);
		const provider = sharedProviderSnapshot(
			snapshot,
			limits.providerSnapshot(snapshot),
		);
		const resolved = resolveSharedContainers({
			prepared,
			request,
			metadata,
			snapshot: provider,
			measureScene,
			world,
			environment: profile.environment(context),
			limits,
		});
		const subject = selected.subject ?? sharedApply(
			"arrayFind",
			snapshot.records,
			(row) => row.id === snapshot.nodeId(element),
		);
		if (!subject) throw new Error("CSS original subject missing");
		return {
			resultId: selected.resultId,
			request: resolved.request,
			providerContext: {
				snapshot: provider,
				namespace: subject.namespaceUnits,
				pseudo: pseudo || null,
				world,
				backendIdentity: profile.backendIdentity(active.backend),
			},
		};
	}
 function requestStateEntry(encoded, token, matching) {
  if (token === null) return undefined;
  let units = 0;
  for (let index = 0; index < encoded.contexts.length; index++) units += encoded.contexts[index].length;
  if (units > 32768) return undefined;
  const full = encoded.full, compact = encoded.compact;
  const keep = units + full.length + compact.length <= 32768;
  return {matching, token, contexts:encoded.contexts, full:keep ? full : undefined, compact:keep ? compact : undefined};
 }
 function identicalContexts(previous, current) {
  if (previous.length !== current.length) return false;
  for (let index = 0; index < previous.length; index++) if (previous[index] !== current[index]) return false;
  return true;
 }
 function reuseRequestState(prepared, encoded, owned, slot) {
  if (owned.full !== undefined && owned.compact === encoded.compact && identicalContexts(owned.contexts, encoded.contexts))
   return prepared.resolveMatchingV1(owned.full, slot.token);
  return prepared.resolveTemplateV1(encoded.compact, slot.token, owned.token);
 }
 function resolveRequestState(prepared, request, entry, slot) {
  if (typeof prepared.resolveRequestTemplateV1 !== 'function' || typeof prepared.resolveTemplateV1 !== 'function')
   throw new TypeError('turbo-dom: context-template-v1 capability unavailable');
  const previous = sharedInvoke(wireGet, retainedTemplates, [prepared]);
  const owned = previous?.matching === slot.token ? previous : undefined;
  const encoded = encodeCssRequestState(targetRequest(request, entry), owned?.contexts);
  if (owned && encoded.reusable) return reuseRequestState(prepared, encoded, owned, slot);
  const result = decode(prepared.resolveRequestTemplateV1(encoded.full, slot.token));
  const next = requestStateEntry(encoded, result.templateToken, slot.token);
  sharedInvoke(wireSet, retainedTemplates, [prepared, next]);
  return result.response;
 }
  function resolveCompleteRequest(prepared, request, entry) {
    if(requestState && sharedInvoke(wireGet,templateRequests,[request]))throw new TypeError('turbo-dom: context-template-v1 requires retained matching capability');
    stateSession?.requireMatching(request);
    return prepared.resolveBatch(entry ? encodeMatchingRequest(request, entry) : sharedEncode(request));
  }
 function resolveRetainedResult(prepared,request,entry,slot) {
      if(requestState && sharedInvoke(wireGet,templateRequests,[request]))return resolveRequestState(prepared, request, entry, slot);
      const wire = encodeTargetRequest(request, entry);
      const projected = stateSession?.resolve(prepared, wire, slot.token, request);
      return projected === undefined ? prepared.resolveMatchingV1(wire, slot.token) : projected;
 }

    function resolveBatchRaw(prepared, request) {
      const assembled = assembly?.resolve(prepared, request, resolveBatch);
      if(assembled !== undefined)return assembled;
      const entry = sharedInvoke(wireGet, requestWires, [request]);
      if (!entry) return resolveCompleteRequest(prepared, request, entry);
      // Older native and WASM artifacts use the complete wire. A new prepared
      // model or a fresh exact matching entry must install its own answer set.
      if (!cacheOwn(entry.mechanical, 'contextRoots') ||
          typeof prepared.storeMatchingV1 !== 'function' || typeof prepared.resolveMatchingV1 !== 'function') {
        return resolveCompleteRequest(prepared, request, entry);
      }
      let slot = sharedInvoke(wireGet, retainedMatching, [prepared]);
      if (!slot || slot.entry !== entry) {
        const token = prepared.storeMatchingV1(entry.wire, sharedEncode(request.limits));
        slot = { entry, token };
        sharedInvoke(wireSet, retainedMatching, [prepared, slot]);
      }
      return resolveRetainedResult(prepared,request,entry,slot);
    }
    // Batch (G1/B1/B2): under the certified default path a cold read of a distinct
    // element issues its own backend crossing (one per element = N crossings per
    // version). When bulk is armed, resolveRequest hands every element the SAME
    // all-elements request object; the first crossing resolves every element's row,
    // and later elements reuse the decoded output with no crossing (N -> 1). The
    // decoded object flows back through decodeResponse (passthrough for non-strings).
    function resolveBatch(prepared, request) {
      if (bulkState !== null && bulkState.request === request) {
        if (bulkState.prepared === prepared && bulkState.output !== undefined) return bulkState.output;
        const output = decode(resolveBatchRaw(prepared, request));
        bulkState.prepared = prepared;
        bulkState.output = output;
        return output;
      }
      return resolveBatchRaw(prepared, request);
    }
    // Selector-matching context for a freshly captured snapshot: the facts
    // navigator, the contextual matching domains and the shared routing. Extracted
    // from captureSources to keep it within the complexity budget.
    function matchingContext(snapshot, context) {
      const navigator = captureSelectorFacts === undefined ? undefined : sharedInvoke(captureSelectorFacts, undefined, [snapshot, context]);
      if (captureSelectorFacts !== undefined) readCssFactsNavigator(navigator);
      if (snapshot.roots.length > 1 && navigator === undefined) throw new TypeError('turbo-dom: shared adapter shadow matching context unsupported');
      const contextual = navigator !== undefined
        ? sharedInvoke(required(limits.contextualMatching, 'limits.contextualMatching'), limits, [{snapshot}])
        : null;
      const routing = contextual ? createSharedRouting(snapshot, contextual.routing) : null;
      return { navigator, contextual, routing };
    }
    // Per-element wrapper that reuses the shared all-elements request `inner`, so
    // one backend crossing answers every element (see resolveBatch). Shape mirrors
    // capturedChainRequest's return (resultId / request / fullRequest / provider).
    function bulkTarget(element, context, inner) {
      const snapshot = active.snapshot, routing = active.routing, backend = active.backend;
      const resultId = snapshot.nodeId(element);
      const provider = {
        namespace: snapshot.records[routing.recordIndex(resultId)].namespaceUnits,
        pseudo: null, world: profile.world(context, snapshot), backendIdentity: profile.backendIdentity(backend),
      };
      return {
        resultId, request: inner,
        get fullRequest() { return inner; },
        materializeProvider: () => ({ ...provider, snapshot: sharedProviderSnapshot(snapshot, limits.providerSnapshot(snapshot)) }),
      };
    }
    // Arm the batch only on the certified default path with no projection/assembly/
    // state session (the generic shared adapter and the template/native-state/assembly
    // protocols keep their per-element resolve untouched).
    function bulkArmed(context, pseudo, metadata) {
      return trustRenderToken && context.renderToken != null && useCapturedRoutes && !pseudo
        && !assembly && !requestState && !stateSession
        && compactCapture(active, profile, pseudo, metadata);
    }
    // Builds the shared all-elements request once per (renderToken, prepared); returns
    // null to fall through to the per-element path.
    function maybeBulkRequest(element, pseudo, context, metadata, prepared, snapshot, matching) {
      if (!bulkArmed(context, pseudo, metadata)) return null;
      if (bulkState === null || bulkState.renderToken !== context.renderToken || bulkState.prepared !== prepared) {
        const built = fullStyleRequest(element, null, context, metadata, prepared, snapshot, matching);
        bulkState = { renderToken: context.renderToken, prepared, request: built.request, output: undefined };
      }
      return projectionRequest(bulkTarget(element, context, bulkState.request));
    }
    // E7 per-element memo entry: on the certified default bulk path, this element's
    // content signature (prepare fingerprint + its ancestor-or-self path contributions)
    // so the factory can reuse an already-built proxy from a structurally-identical read
    // of this SAME element across versions. Returns undefined whenever bulk is not armed,
    // the capture carries no signature source / routing, or the stylesheet uses an
    // off-path selector feature (features.bounded false) — all of which keep the generic
    // and uncertified paths byte-identical.
    function structuralEntry({ element, pseudo, context, metadata }) {
      if (!bulkArmed(context, pseudo, metadata)) return undefined;
      const snapshot = active.snapshot, routing = active.routing, features = active.features;
      if (routing === null || features === undefined || !features.bounded) return undefined;
      if (snapshot.signatureSource === undefined) return undefined;
      const source = snapshot.signatureSource();
      const signature = usesFingerprint(active.uses) + '\u0006' + buildElementSignature({
        rowsById: source.rowsById,
        documentElementId: source.documentElementId,
        focusTargetId: source.focusTargetId,
        nodeId: snapshot.nodeId(element),
        features,
      });
      return { signature };
    }
	const factory = createSharedComputedStyle({
    trustRenderToken,
    structuralEntry,
    resolveBatch,
		encodeRequest: sharedEncode,
    encodeCompileKey: modelKeys?.compile,
    encodePrepareKey: modelKeys?.prepare,
		encodeResultKey: sharedEncode,
		decodeResponse: response => typeof response === 'string' ? decode(response) : response,
		selectBackend() {
			selectedBackend = selectBackend();
			return selectedBackend;
		},
		readContext,
		captureSources(document, context) {
			// Reuse the whole document capture (snapshot + selector facts + routing +
			// sources + UA) across distinct-element reads at one version. The capture
			// is document-level, and the certified default profile returns a shared
			// context OBJECT per (document, token, pseudo, env), so key on context
			// identity — only the per-element resolveRequest/backend resolve then runs
			// per element, turning N document-walks into one. Gated to the certified
			// default adapter (trustRenderToken); the generic shared adapter never
			// caches and re-scans every read.
			if (trustRenderToken && captureMemo !== null && captureMemo.context === context) {
				active = captureMemo.active;
				return captureMemo.sources;
			}
			const snapshot = captureSnapshot(document, context);
            const { navigator, contextual, routing } = matchingContext(snapshot, context);
			const sources = capturedSources(captureSourceFacts, document, snapshot, context);
			const backend = selectedBackend;
			const userAgentSource = profile.userAgentSource;
			const ua =
				userAgentSource === undefined
					? decode(
							sharedInvoke(
								required(backend.cssUserAgentSourceV1, "cssUserAgentSourceV1"),
								backend,
								[],
							),
						)
					: sharedInvoke(
							required(userAgentSource, "profile.userAgentSource"),
							profile,
							[backend],
						);
			if (ua.abiVersion !== 1) throw new Error("CSS user agent ABI");
			active = { snapshot, ua, backend, context, contextual, routing, navigator };
			// Hold the capture as pending; it is promoted to captureMemo only once the
			// read completes the codec cleanly (see the get() wrapper). Never cache it
			// here, where the sources have not yet survived compile/prepare/resolve.
			if (trustRenderToken) pendingCapture = { context, active, sources };
			return sources;
		},
		compileRequest(sources) {
			const ua = active.ua;
			const uaSources = ua.documentText
				? [
						{ id: 0, text: ua.text },
						{ id: 1, text: ua.documentText },
					]
				: [{ id: 0, text: ua.text }];
			const all = sharedAppend(
				uaSources,
				sharedApply("arrayMap", sources.sources, (source) => ({
					id: source.id + 2,
					text: units(source.text),
				})),
			);
			return { abiVersion: 1, sources: all, limits: limits.compile(all) };
		},
		prepareRequest(sources, context) {
			const rows = uses(sources, active.snapshot, active.ua, profile, active.routing);
			// Stash for the E7 per-element memo: the matched uses (prepare fingerprint) and
			// the version's classified selector features (which gate and shape every
			// per-element signature). ONLY on the certified path — the untrusted shared
			// adapter never arms the memo, so it must not pay the classification cost.
			if (trustRenderToken) {
				active.uses = rows;
				active.features = captureFeatures(sources, active.ua);
			}
			return {
				abiVersion: 1,
				uses: rows,
				environment: profile.environment(context),
				limits: limits.prepare({ sources, uses: rows, ua: active.ua }),
			};
		},
		createFacts(metadata) { return { metadata, ordinary: captureSelectorFacts === undefined ? compileSharedPrograms(metadata) : null, contextual: null, cachedMatching: null }; },
		resolveRequest({ element, pseudo, context, metadata, prepared, facts }) {
			const snapshot = active.snapshot;
            const matching = active.contextual
                ? matchingEntry(facts, active, prepared, cacheMatching, useCapturedRoutes)
                : { mechanical: collectSharedAnswers(facts.ordinary, snapshot, context.document, limits.matching), wire: undefined };
			const bulk = maybeBulkRequest(element, pseudo, context, metadata, prepared, snapshot, matching);
			if (bulk) return bulk;
			if (useCapturedRoutes && compactCapture(active, profile, pseudo, metadata)) {
                if(assembly){
                    const captured=active;
                    const fallback=()=>projectionRequest(capturedChainRequest(captured,element,profile,limits,matching,requestWires,true));
                    const provider=()=>({
                        namespace:snapshot.records[captured.routing.recordIndex(snapshot.nodeId(element))].namespaceUnits,
                        pseudo:null,world:profile.world(context,snapshot),backendIdentity:profile.backendIdentity(captured.backend),
                        snapshot:sharedProviderSnapshot(snapshot,limits.providerSnapshot(snapshot)),
                    });
                    const assembled=assembly.request(captured,element,limits,matching,provider,fallback);
                    if(assembled)return projectionRequest(assembled);
                }
				const compact = capturedChainRequest(active, element, profile, limits, matching, requestWires);
				if (compact) return projectionRequest(compact);
			}
			return projectionRequest(fullStyleRequest(element, pseudo, context, metadata, prepared, snapshot, matching));
		},
		finalizeResult(row, { backend }) {
			return stateSession?.finalize(row) ?? publicRow(row, backend, profile, limits);
		},
		resolveProperty(name, base, { row, batch, providerContext, context }) {
			const backend = selectBackend();
			if (profile.backendIdentity(backend) !== providerContext.backendIdentity)
				throw new Error("CSS property backend changed");
			const target = {
				id: row.id,
				world: units(providerContext.world),
				namespace: providerContext.namespace,
				pseudo: providerContext.pseudo,
				ordinary: sharedEntries(row.rendererValues),
				publicKeys: row.publicKeys,
			};
			const probe = (measurement) => {
				const request = {
					abiVersion: 1,
					target,
					property: name,
					measurement,
					limits: limits.property({
						target,
						property: name,
						measurement,
						context,
					}),
				};
				return identities(
					call(backend, "projectCssomPropertyV1", request),
					row.id,
					name,
				);
			};
			let result = probe(null);
			if (result.status === "needsMeasurement") {
				const dimension = axisDimension(result.axis);
				const rows = measureScene({
					snapshot: providerContext.snapshot,
					rows: batch.targets,
					requested: [row.id],
					world: providerContext.world,
				});
				const measured = sharedApply(
					"arrayFind",
					rows,
					(value) => value.id === row.id,
				)?.result;
				const measurement = {
					target: row.id,
					world: target.world,
					horizontal: { status: "unknown" },
					vertical: { status: "unknown" },
				};
				measurement[result.axis] = metric(measured, dimension);
				result = probe(measurement);
			}
			if (result.status === "unchanged") return base;
			if (result.status !== "value")
				throw new Error(
					"MissingCanonicalUsedMeasurement:" + sharedEncode(result),
				);
			return sharedText(result.value);
		},
	});
	return {
		get(element, pseudo) {
			try {
				const result = factory.get(element, pseudo ?? null);
				// The read finished the codec without throwing, so a capture built this
				// read is proven clean and may now be committed for distinct-element reuse.
				// A memo hit (or the generic path) leaves pendingCapture null and keeps the
				// already-committed captureMemo as is.
				if (pendingCapture !== null) captureMemo = pendingCapture;
				return result;
			} finally {
				active = null;
				selectedBackend = null;
				// Drop any capture built this read. On success it is already promoted
				// above; on a throw it is dropped so no poisoned capture is retained.
				pendingCapture = null;
			}
		},
		reset(document) {
      modelKeys?.reset();
			active = null;
			selectedBackend = null;
			captureMemo = null;
			pendingCapture = null;
			bulkState = null;
			resetContext?.();
			factory.reset(document);
		},
		dispose() {
      modelKeys?.reset();
			active = null;
			selectedBackend = null;
			captureMemo = null;
			pendingCapture = null;
			bulkState = null;
			resetContext?.();
			factory.dispose();
		},
	};
}

function requireMethods(owner, names, label) {
	for (let index = 0; index < names.length; index++)
		required(owner[names[index]], `${label}.${names[index]}`);
}
function nextPseudoId(records) {
	let maximum = 0;
	for (let index = 0; index < records.length; index++)
		if (records[index].id > maximum) maximum = records[index].id;
	return maximum + 1;
}

function shadowUserAgentUses(snapshot, routing) {
    const rows = [];
    for (let index=0; index<snapshot.roots.length; index++) {
        const root=snapshot.roots[index];
        if(root.host===null)continue;
        sharedApply('arrayPush', rows, {sourceId:0,origin:'userAgent',treeScope:root.id,scopeDepth:routing.scopeDepth(root.id),disabled:false,media:null,implicitScopeRoot:root.id});
    }
    return rows;
}

function parentFirstTargets(targets, routing) {
    const rows = new SharedMap(sharedApply('arrayMap', targets, (row)=>[row.id,row]));
    return sharedApply('arrayMap', routing.targetOrder, (id)=>sharedApply('mapGet',rows,id));
}
