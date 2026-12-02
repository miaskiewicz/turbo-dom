import {
	sharedEncode,
	sharedInvoke,
	sharedApply,
	sharedUnits,
} from "./css-shared-codec.mjs";
import { readCssFactsNavigator } from "./css-facts-navigator.mjs";
const NativeWeakMap = WeakMap,
	get = WeakMap.prototype.get,
	set = WeakMap.prototype.set;
function read(map, key) {
	return sharedInvoke(get, map, [key]);
}
function write(map, key, value) {
	sharedInvoke(set, map, [key, value]);
}
function inline(navigator, id) {
	const attributes = navigator.attrs(id);
	for (let index = 0; index < attributes.length; index++) {
		const attr = attributes[index];
		if (attr.name === "style") return sharedUnits(attr.value);
	}
	return null;
}
function graphFor(token) {
	const navigator = readCssFactsNavigator(token),
		nodes = [],
		pending = [navigator.documentId];
	for (let at = 0; at < pending.length; at++) {
		const id = pending[at],
			children = navigator.children(id);
		if (navigator.property(id, "nodeType") === 1)
			sharedApply("arrayPush", nodes, {
				id,
				parent: navigator.property(id, "parentNode"),
				inline: inline(navigator, id),
			});
		for (let index = 0; index < children.length; index++)
			sharedApply("arrayPush", pending, children[index]);
	}
	return sharedEncode({
		abiVersion: 1,
		documentId: navigator.documentId,
		nodes,
	});
}
// These requests are available only to documentAdapter's unexposed default
// profile. The fresh capture and complete selector-input comparison still run.
export function createNativeAssemblyRequests(
	contextFor,
	readSlot,
	writeSlot,
	stateSession,
) {
	const requests = new NativeWeakMap(),
		graphs = new NativeWeakMap();
	function request(active, element, limits, matching, provider, fallback) {
		if (matching.wire === undefined) return undefined;
		const context = contextFor(active.snapshot);
		if (context === undefined) return undefined;
		const resultId = active.snapshot.nodeId(element);
		const request = {
			abiVersion: 1,
			targetId: resultId,
			context,
			limits: limits.resolve(),
		};
		write(requests, request, { matching, fallback });
		return {
			resultId,
			request,
			get fullRequest() {
				return fallback().fullRequest;
			},
			materializeProvider: provider,
		};
	}
	function installed(prepared, request, owned) {
		const previous = readSlot(prepared);
		if (previous?.entry === owned.matching && previous.assembly)
			return previous;
		let graph = read(graphs, owned.matching);
		if (graph === undefined) {
			graph = graphFor(owned.matching.navigator);
			write(graphs, owned.matching, graph);
		}
		const token = prepared.storeAssemblyMatchingV1(
			owned.matching.wire,
			sharedEncode(request.limits),
			graph,
		);
		if (token === null || token === undefined) return undefined;
		const slot = { entry: owned.matching, token, assembly: true };
		writeSlot(prepared, slot);
		return slot;
	}
	function resolve(prepared, request, resolveFallback) {
		const owned = read(requests, request);
		if (owned === undefined) return undefined;
		try {
			return resolveOwned(prepared, request, owned, resolveFallback);
		} catch (error) {
			writeSlot(prepared, undefined);
			throw error;
		}
	}
	function resolveOwned(prepared, request, owned, resolveFallback) {
		const fallback = () => {
			// A fallback method getter may publish another native matching slot
			// and throw. Never leave our older token eligible for the next read.
			writeSlot(prepared, undefined);
			return resolveFallback(prepared, owned.fallback().request);
		};
		if (
			typeof prepared.storeAssemblyMatchingV1 !== "function" ||
			typeof prepared[
				stateSession ? "resolveAssembledStyleStateV1" : "resolveAssembledV1"
			] !== "function"
		)
			return fallback();
		const slot = installed(prepared, request, owned);
		if (slot === undefined) return fallback();
		const wire = sharedEncode(request);
		if (stateSession)
			return stateSession.resolveAssembled(prepared, wire, slot.token, request);
		return prepared.resolveAssembledV1(wire, slot.token);
	}
	return { request, resolve };
}
