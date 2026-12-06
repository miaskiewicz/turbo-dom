import test from "node:test";
import assert from "node:assert/strict";
import {
	createEnvironment,
	setParser,
	setParserMode,
} from "./opt-in-helpers/runtime.mjs";
import { loadNativeCss } from "./opt-in-helpers/native.mjs";
const native = loadNativeCss();
let pendingBackend;
function observed(options = {}) {
	const count = {
		graphs: 0,
		assembled: 0,
		ordinary: 0,
		targets: 0,
		bytes: 0,
		installBytes: 0,
		contexts: 0,
		stateCalls: 0,
	};
	class Compiled {
		constructor(wire) {
			this.inner = new native.CompiledStylesV1(wire);
		}
		metadata() {
			return this.inner.metadata();
		}
		dispose() {
			return this.inner.dispose();
		}
		prepare(wire) {
			const inner = this.inner.prepare(wire);
			return {
				metadata: () => inner.metadata(),
				dispose: () => inner.dispose(),
				resolveBatch: (wire) => {
					count.ordinary++;
					return inner.resolveBatch(wire);
				},
				storeMatchingV1: (wire, limits) => {
					count.installBytes += wire.length + limits.length;
					return inner.storeMatchingV1(wire, limits);
				},
				resolveMatchingV1: (wire, token) => {
					count.ordinary++;
					count.targets += JSON.parse(wire).targets.length;
					count.contexts += JSON.parse(wire).targets.length;
					count.bytes += wire.length;
					return inner.resolveMatchingV1(wire, token);
				},
				resolveStyleStateV1: (wire, token, projection) => {
					count.ordinary++;
					count.stateCalls++;
					count.bytes += wire.length;
					count.targets += JSON.parse(wire).targets.length;
					count.contexts += JSON.parse(wire).targets.length;
					return inner.resolveStyleStateV1(wire, token, projection);
				},
				...(options.noAssembledState
					? {}
					: {
							resolveAssembledStyleStateV1: (wire, token, projection) => {
								count.assembled++;
								count.stateCalls++;
								count.contexts++;
								count.bytes += wire.length;
								assert.equal(Object.hasOwn(JSON.parse(wire), "targets"), false);
								return inner.resolveAssembledStyleStateV1(
									wire,
									token,
									projection,
								);
							},
						}),
				storeAssemblyMatchingV1: (wire, limits, graph) => {
					count.graphs++;
					count.installBytes += wire.length + limits.length + graph.length;
					options.onGraph?.();
					return options.decline
						? null
						: inner.storeAssemblyMatchingV1(wire, limits, graph);
				},
				resolveAssembledV1: (wire, token) => {
					count.assembled++;
					count.contexts++;
					count.bytes += wire.length;
					const input = JSON.parse(wire);
					assert.equal(Object.hasOwn(input, "targets"), false);
					return inner.resolveAssembledV1(wire, token);
				},
			};
		}
	}
	const overrides = options.objectPreferences
		? {
				cssComputedPreferencesV1: (wire) =>
					JSON.parse(native.cssComputedPreferencesV1(wire)),
			}
		: {};
	pendingBackend = {
		...native,
		...overrides,
		CompiledStylesV1: Compiled,
		cssBackendVersion: "0.8.10",
	};
	return count;
}
function restore() {
	pendingBackend = undefined;
	setParser(null);
	setParserMode("native");
}
function environment(
	html,
	protocol = "native-assembly-v1",
	resultProtocol = "wire-v1",
) {
	const result = createEnvironment(html, {
		cssBackend: "rust",
		cssRequestProtocol: protocol,
		cssResultProtocol: resultProtocol,
	});
	if (pendingBackend) setParser(pendingBackend);
	return result;
}
test("native assembly removes repeated JS target payloads while retaining fresh mutation proof", () => {
	const counts = observed();
	try {
		const { document, window } = environment(
			'<style>.a{color:red}.b{color:blue}</style><main><section><p class="a">text</p></section></main>',
		);
		const p = document.querySelector("p"),
			read = () => window.getComputedStyle(p).color;
		assert.equal(read(), "rgb(255, 0, 0)");
		assert.equal(read(), "rgb(255, 0, 0)");
		assert.equal(counts.graphs, 1);
		// Warm hit: the second read at an unchanged token reuses the resolved row and
		// issues no backend resolve, so only the first (cold) read assembled (was 2
		// under the old per-read re-resolve). The mutations below each advance the
		// token and force a fresh assembled read, so the graph counts are unchanged.
		assert.equal(counts.assembled, 1);
		assert.equal(counts.targets, 0);
		p.className = "b";
		assert.equal(read(), "rgb(0, 0, 255)");
		assert.equal(counts.graphs, 2);
		p.setAttribute("style", "color:green");
		assert.equal(read(), "rgb(0, 128, 0)");
		assert.equal(counts.graphs, 3);
		p.removeAttribute("style");
		document.querySelector("style").textContent = ".b{color:purple}";
		assert.equal(read(), "rgb(128, 0, 128)");
		assert.equal(counts.graphs, 4);
		document.body.appendChild(p);
		assert.equal(read(), "rgb(128, 0, 128)");
		assert.equal(counts.graphs, 5);
	} finally {
		restore();
	}
});
test("native assembly keeps inherited inline data and form-state selector changes live", () => {
	observed();
	try {
		const { document, window } = environment(
			'<style>main:has(input:not(:checked)) p{color:red}main:has(input:checked) p{color:blue}</style><main style="--tone:green"><input type="checkbox" checked><p>text</p></main>',
		);
		const p = document.querySelector("p"),
			input = document.querySelector("input"),
			read = () => window.getComputedStyle(p).color;
		assert.equal(read(), "rgb(0, 0, 255)");
		input.checked = false;
		assert.equal(read(), "rgb(255, 0, 0)");
		p.setAttribute("style", "color:var(--tone)");
		assert.equal(read(), "rgb(0, 128, 0)");
		document.querySelector("main").setAttribute("style", "--tone:purple");
		assert.equal(read(), "rgb(128, 0, 128)");
	} finally {
		restore();
	}
});
test("native assembly capability and private JSON provenance declines preserve original route", () => {
	for (const options of [{ objectPreferences: true }, { decline: true }]) {
		const counts = observed(options);
		try {
			const { document, window } = environment(
				"<style>p{color:red}</style><div><p>x</p></div>",
			);
			assert.equal(
				window.getComputedStyle(document.querySelector("p")).color,
				"rgb(255, 0, 0)",
			);
			assert.equal(counts.assembled, 0);
			assert.ok(counts.ordinary > 0);
		} finally {
			restore();
		}
	}
});
test("native assembly represents captured operation when native callback mutates the document", () => {
	let target,
		mutated = false;
	const counts = observed({
		onGraph() {
			if (!mutated) {
				target.className = "b";
				mutated = true;
			}
		},
	});
	try {
		const { document, window } = environment(
			'<style>.a{color:red}.b{color:blue}</style><p class="a">x</p>',
		);
		target = document.querySelector("p");
		assert.equal(window.getComputedStyle(target).color, "rgb(255, 0, 0)");
		assert.equal(window.getComputedStyle(target).color, "rgb(0, 0, 255)");
		assert.equal(counts.graphs, 2);
	} finally {
		restore();
	}
});
test("shadow capture stays on the complete existing matching route", () => {
	const counts = observed();
	try {
		const { document, window } = environment("<div></div>");
		const root = document.querySelector("div").attachShadow({ mode: "open" });
		root.innerHTML = "<style>p{color:blue}</style><p>x</p>";
		assert.equal(
			window.getComputedStyle(root.querySelector("p")).color,
			"rgb(0, 0, 255)",
		);
		assert.equal(counts.assembled, 0);
		assert.ok(counts.ordinary > 0);
	} finally {
		restore();
	}
});

test("graph publication uses admitted frozen selector rows despite late source aliases", async () => {
	const { createNativeAssemblyRequests } = await import(
		"../src/runtime/css-native-assembly.mjs"
	);
	const { createCssFactsNavigator } = await import(
		"../src/runtime/css-facts-navigator.mjs"
	);
	const limits = {
		maxNodes: 10,
		maxEdges: 20,
		maxAttributeUnits: 100,
		maxTextUnits: 100,
	};
	const row = {
		id: 2,
		nodeType: 1,
		parentId: 1,
		ownerDocumentId: 1,
		childIds: [],
		localName: "p",
		namespaceURI: "http://www.w3.org/1999/xhtml",
		attributes: [{ name: "style", value: "color:red", prefix: null }],
		state: {},
	};
	const source = {
		documentId: 1,
		documentElementId: 2,
		focusTarget: null,
		nodes: [
			{ id: 1, nodeType: 9, parentId: null, ownerDocumentId: 1, childIds: [2] },
			row,
		],
	};
	const navigator = createCssFactsNavigator(source, limits);
	let slot, graph;
	const requests = createNativeAssemblyRequests(
		() => ({ isRoot: false }),
		() => slot,
		(_prepared, next) => {
			slot = next;
		},
	);
	const matching = { navigator, wire: "{}" },
		active = {
			snapshot: { nodeId: () => 2, records: [{ id: 2, inlineUnits: [98] }] },
		};
	const prepared = {
		get storeAssemblyMatchingV1() {
			row.attributes[0].value = "color:blue";
			return (_wire, _limits, wire) => {
				graph = JSON.parse(wire);
				return "token";
			};
		},
		resolveAssembledV1() {
			return "ok";
		},
	};
	const request = requests.request(
		active,
		{},
		{ resolve: () => ({}) },
		matching,
		() => ({}),
		() => {
			throw Error("fallback");
		},
	);
	assert.equal(
		requests.resolve(prepared, request.request, () => {}),
		"ok",
	);
	assert.equal(graph.nodes.length, 1);
	assert.equal(String.fromCharCode(...graph.nodes[0].inline), "color:red");
	assert.equal(row.attributes[0].value, "color:blue");
	const next = {
		navigator: createCssFactsNavigator(source, limits),
		wire: "{}",
	};
	const updated = requests.request(
		active,
		{},
		{ resolve: () => ({}) },
		next,
		() => ({}),
		() => {
			throw Error("fallback");
		},
	);
	assert.equal(
		requests.resolve(prepared, updated.request, () => {}),
		"ok",
	);
	assert.equal(String.fromCharCode(...graph.nodes[0].inline), "color:blue");
});

test("wire and assembly modes return the same snapshots with distinct construction counts", () => {
	const results = [];
	for (const protocol of ["wire-v1", "native-assembly-v1"]) {
		const counts = observed();
		try {
			const { document, window } = environment(
				'<main style="color:red"><section><p>x</p></section></main>',
				protocol,
			);
			const p = document.querySelector("p");
			const values = [
				window.getComputedStyle(p).color,
				window.getComputedStyle(p).color,
			];
			p.setAttribute("style", "color:blue");
			values.push(window.getComputedStyle(p).color);
			results.push({ protocol, values, counts: { ...counts } });
		} finally {
			restore();
		}
	}
	assert.deepEqual(results[0].values, results[1].values);
	assert.ok(results[0].counts.targets >= 9);
	assert.equal(results[0].counts.assembled, 0);
	assert.equal(results[1].counts.targets, 0);
	// Three reads, but the middle one repeats the first at an unchanged token and is
	// served warm (no resolve); only the two cold reads assemble (was 3).
	assert.equal(results[1].counts.assembled, 2);
	console.log("NATIVE_ASSEMBLY_BOUNDARY", JSON.stringify(results));
});

test("used-value full-scene fallback preserves original percentage geometry", () => {
	const results = [];
	for (const protocol of ["wire-v1", "native-assembly-v1"]) {
		const { document, window } = environment(
			"<style>main{width:200px}p{width:50%;height:20px}</style><main><p>x</p><aside>other scene target</aside></main>",
			protocol,
		);
		const p = document.querySelector("p");
		const first = window.getComputedStyle(p);
		results.push([first.width, first.height]);
		document.querySelector("main").setAttribute("style", "width:400px");
		results.push([window.getComputedStyle(p).width, first.width]);
	}
	assert.deepEqual(results, [
		["100px", "20px"],
		["200px", "100px"],
		["100px", "20px"],
		["200px", "100px"],
	]);
});

test("native-state assembly matches accepted public projection and current state mutations", () => {
	const all = [];
	for (const protocol of ["wire-v1", "native-assembly-v1"]) {
		const counts = observed();
		try {
			const { document, window } = environment(
				'<style>p{text-decoration:underline}</style><main style="color:red;--tone:purple"><p>x</p></main>',
				protocol,
				"native-state-v1",
			);
			const p = document.querySelector("p"),
				read = () => {
					const css = window.getComputedStyle(p);
					return [
						css.color,
						css.textDecoration,
						css.getPropertyValue("--tone"),
					];
				};
			const values = [read(), read()];
			p.style.color = "blue";
			values.push(read());
			all.push({ values, counts: { ...counts } });
			// The repeated second read is a warm hit (unchanged token) and issues no
			// state resolve; only the first read and the post-mutation read do (was 3).
			assert.equal(counts.stateCalls, 2);
		} finally {
			restore();
		}
	}
	assert.deepEqual(all[0].values, all[1].values);
	assert.equal(all[0].counts.assembled, 0);
	// Warm hit on the repeated second read: only the two cold reads assemble (was 3).
	assert.equal(all[1].counts.assembled, 2);
	assert.equal(all[1].counts.targets, 0);
});
test("missing assembled native-state capability uses original typed projection", () => {
	const counts = observed({ noAssembledState: true });
	try {
		const { document, window } = environment(
			'<p style="color:red">x</p>',
			"native-assembly-v1",
			"native-state-v1",
		);
		assert.equal(
			window.getComputedStyle(document.querySelector("p")).color,
			"rgb(255, 0, 0)",
		);
		assert.equal(counts.graphs, 0);
		assert.equal(counts.assembled, 0);
		assert.equal(counts.stateCalls, 1);
		assert.equal(counts.ordinary, 1);
	} finally {
		restore();
	}
});
test("native-state assembly used properties keep full-scene and old declaration behavior", () => {
	const all = [];
	for (const protocol of ["wire-v1", "native-assembly-v1"]) {
		const { document, window } = environment(
			"<style>main{width:200px}p{width:50%;height:20px}</style><main><p>x</p><aside>other</aside></main>",
			protocol,
			"native-state-v1",
		);
		const p = document.querySelector("p"),
			old = window.getComputedStyle(p);
		all.push([old.width, old.height]);
		document.querySelector("main").style.width = "400px";
		all.push([window.getComputedStyle(p).width, old.width]);
	}
	assert.deepEqual(all, [
		["100px", "20px"],
		["200px", "100px"],
		["100px", "20px"],
		["200px", "100px"],
	]);
});
test("fallback publication getter failure clears old assembly token without retry", async () => {
	const { createNativeAssemblyRequests } = await import(
		"../src/runtime/css-native-assembly.mjs"
	);
	const { createCssFactsNavigator } = await import(
		"../src/runtime/css-facts-navigator.mjs"
	);
	const input = {
		documentId: 1,
		documentElementId: 2,
		nodes: [
			{ id: 1, nodeType: 9, parentId: null, ownerDocumentId: 1, childIds: [2] },
			{
				id: 2,
				nodeType: 1,
				parentId: 1,
				ownerDocumentId: 1,
				childIds: [],
				attributes: [],
				state: {},
			},
		],
	};
	const navigator = createCssFactsNavigator(input, {
		maxNodes: 8,
		maxEdges: 16,
		maxTextUnits: 64,
		maxAttributeUnits: 64,
	});
	const matching = { navigator, wire: "{}" };
	let slot = { entry: matching, token: "old", assembly: true },
		published = 0,
		installs = 0;
	const failure = Error("published then threw");
	const prepared = {
		storeAssemblyMatchingV1() {
			installs++;
			return "fresh";
		},
		get storeMatchingV1() {
			published++;
			throw failure;
		},
	};
	const state = {
		resolveAssembled(prepared, wire, token) {
			assert.equal(token, "fresh");
			return prepared.resolveAssembledStyleStateV1(wire, token);
		},
	};
	const requests = createNativeAssemblyRequests(
		() => ({ isRoot: false }),
		() => slot,
		(_p, next) => {
			slot = next;
		},
		state,
	);
	const result = requests.request(
		{ snapshot: { nodeId: () => 2 } },
		{},
		{ resolve: () => ({}) },
		matching,
		() => ({}),
		() => ({ request: { targets: [] } }),
	);
	assert.throws(
		() =>
			requests.resolve(prepared, result.request, () => {
				assert.equal(slot, undefined);
				return prepared.storeMatchingV1;
			}),
		(error) => error === failure,
	);
	assert.equal(published, 1);
	assert.equal(slot, undefined);
	assert.equal(installs, 0);
	prepared.resolveAssembledStyleStateV1 = () => "ok";
	assert.equal(
		requests.resolve(prepared, result.request, () => {
			throw Error("fallback");
		}),
		"ok",
	);
	assert.equal(installs, 1);
});
