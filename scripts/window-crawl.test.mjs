import assert from "node:assert/strict";
import { test } from "node:test";
import {
	crawlWindow,
	diffCrawls,
	constructWindowSpecimens,
} from "./window-crawl.mjs";

const options = {
	maxDepth: 6,
	maxObjects: 4000,
	maxProperties: 30000,
	readAccessors: "none",
};
const snapshot = (root) => crawlWindow(root, options);
const differences = (a, b) => diffCrawls(snapshot(a), snapshot(b));

test("cycles and aliases share one record and survive JSON roundtrip", () => {
	const child = Object.create(null),
		root = Object.assign(Object.create(null), { child, alias: child });
	root.self = root;
	child.parent = root;
	const result = JSON.parse(JSON.stringify(snapshot(root)));
	assert.equal(result.nodes.length, 2);
	assert.equal(
		result.nodes[0].properties.find((p) => p.key === "self").value.ref,
		result.root,
	);
	assert.equal(
		result.nodes[0].properties.find((p) => p.key === "alias").value.ref,
		result.nodes[0].properties.find((p) => p.key === "child").value.ref,
	);
});
test("nested function shape is compared without calling the function", () => {
	let calls = 0;
	const method = {
		parse(value) {
			calls++;
			return value;
		},
	}.parse;
	const a = { nested: { method } },
		b = {
			nested: {
				method: function parse(a, b) {
					return a + b;
				},
			},
		};
	const result = differences(a, b);
	assert.equal(calls, 0);
	assert.ok(
		result.differences.some((d) => d.path.endsWith(".function.length")),
	);
	assert.ok(
		result.differences.some((d) => d.path.endsWith(".function.constructible")),
	);
});
test("property flags, symbols and immutable constants are checked", () => {
	const a = Object.create(null),
		b = Object.create(null);
	Object.defineProperty(a, "value", { value: 1 });
	Object.defineProperty(b, "value", { value: 2, enumerable: true });
	a[Symbol.iterator] = 3;
	const result = differences(a, b);
	assert.ok(
		result.differences.some(
			(d) =>
				d.kind === "missing-property" && d.path.includes("Symbol.iterator"),
		),
	);
	assert.ok(result.differences.some((d) => d.path.endsWith(".enumerable")));
	assert.ok(result.differences.some((d) => d.kind === "constant"));
});
test("default accessor policy records getter shape without invoking it", () => {
	let count = 0;
	const root = {
		get service() {
			count++;
			return { nested: 1 };
		},
	};
	const result = snapshot(root);
	assert.equal(count, 0);
	const property = result.nodes[0].properties.find((p) => p.key === "service");
	assert.equal(property.kind, "accessor");
	assert.equal(result.policy.readAccessors, "none");
});
test("root reads use inherited getters with the instance receiver", () => {
	let count = 0;
	const child = Object.create(null);
	const proto = Object.create(null, {
		service: {
			get() {
				count++;
				assert.equal(this, root);
				return child;
			},
		},
	});
	const root = Object.create(proto);
	const result = crawlWindow(root, { ...options, readAccessors: "root" });
	assert.equal(count, 1);
	assert.equal(
		result.nodes[0].reads.find((p) => p.key === "service").value.kind,
		"reference",
	);
});
test("failed getter reads retain the exception name and do not stop the crawl", () => {
	const root = Object.create(null, {
		denied: {
			get() {
				throw new DOMException("blocked", "SecurityError");
			},
		},
		good: { value: Object.create(null) },
	});
	const result = crawlWindow(root, { ...options, readAccessors: "root" });
	assert.equal(result.nodes[0].reads[0].error, "SecurityError");
	assert.equal(result.nodes.length >= 2, true);
});
test("depth and object limits are explicit and never classified as missing APIs", () => {
	const root = Object.assign(Object.create(null), {
		a: Object.assign(Object.create(null), { b: Object.create(null) }),
	});
	const full = snapshot(root);
	for (const limit of [
		{ maxDepth: 0 },
		{ maxObjects: 1 },
		{ maxProperties: 1 },
	]) {
		const partial = crawlWindow(root, { ...options, ...limit });
		assert.equal(partial.complete, false);
		assert.ok(partial.truncations.length);
		const diff = diffCrawls(full, partial);
		assert.ok(diff.unmeasured.length);
		assert.equal(
			diff.differences.filter((d) => d.kind === "missing-property").length,
			0,
		);
	}
});
test("diff follows references rather than comparing realm-local node IDs", () => {
	const a = Object.create(null),
		b = Object.create(null);
	a.z = { x: 1 };
	a.a = a.z;
	b.a = { x: 1 };
	b.z = b.a;
	const result = differences(a, b);
	assert.equal(
		result.differences.filter((d) => d.kind !== "key-order").length,
		0,
	);
});
test("ordinary writable scalar values are saved but are not shape differences", () => {
	assert.equal(
		differences({ href: "about:blank" }, { href: "http://localhost/" })
			.differences.length,
		0,
	);
});
test("local symbols sharing one description remain distinct properties", () => {
	const root = Object.create(null);
	root[Symbol("same")] = 1;
	root[Symbol("same")] = 2;
	const result = snapshot(root);
	assert.equal(new Set(result.nodes[0].properties.map((p) => p.key)).size, 2);
});

test("string keys cannot collide with encoded symbol keys", () => {
	const root = Object.create(null);
	root["@@Symbol.iterator"] = 1;
	root[Symbol.iterator] = 2;
	const result = snapshot(root);
	assert.equal(new Set(result.nodes[0].properties.map((p) => p.key)).size, 2);
});

test("getter/data descriptor mismatch still compares the nested returned object", () => {
	const a = {
		get service() {
			return {
				parse(value) {
					return value;
				},
			};
		},
	};
	const b = {
		service: {
			parse(a, b) {
				return a + b;
			},
		},
	};
	const result = diffCrawls(
		crawlWindow(a, { ...options, readAccessors: "root" }),
		crawlWindow(b, { ...options, readAccessors: "root" }),
	);
	assert.ok(
		result.differences.some(
			(d) => d.path.includes("service") && d.path.endsWith(".function.length"),
		),
	);
});

test("denied enumeration is explicitly incomplete rather than an empty interface", () => {
	const root = new Proxy(Object.create(null), {
		ownKeys() {
			throw new DOMException("denied", "SecurityError");
		},
	});
	const result = snapshot(root);
	assert.equal(result.complete, false);
	assert.ok(result.counts.inspectionErrors > 0);
	assert.equal(result.nodes[0].error, "SecurityError");
});
test("descriptor traps are recorded without aborting the whole graph", () => {
	const root = new Proxy(Object.create(null), {
		ownKeys() {
			return ["value"];
		},
		getOwnPropertyDescriptor() {
			throw new TypeError("trap");
		},
	});
	const result = crawlWindow(root, { ...options, readAccessors: "all" });
	assert.equal(result.complete, false);
	assert.ok(result.nodes[0].properties.some((p) => p.error === "TypeError"));
});

test("generated standalone probe can select one frame/window expression", async () => {
	const { mkdtemp, readFile, rm } = await import("node:fs/promises");
	const { tmpdir } = await import("node:os");
	const { join } = await import("node:path");
	const { spawnSync } = await import("node:child_process");
	const { runInNewContext } = await import("node:vm");
	const dir = await mkdtemp(join(tmpdir(), "window-crawl-"));
	try {
		const path = join(dir, "probe.js");
		const command = spawnSync(
			process.execPath,
			[
				"scripts/window-crawl.mjs",
				"probe",
				"--out",
				path,
				"--root-expression",
				"fixture",
				"--read-accessors",
				"none",
			],
			{ encoding: "utf8" },
		);
		assert.equal(command.status, 0, command.stderr);
		const fixture = Object.assign(Object.create(null), {
			child: Object.create(null),
		});
		const result = JSON.parse(
			await runInNewContext(await readFile(path, "utf8"), { fixture }),
		);
		assert.deepEqual(result.nodes[0].keys, ["child"]);
		assert.equal(result.nodes.length, 2);
		assert.equal(result.selection.rootExpression, "fixture");
	} finally {
		await rm(dir, { recursive: true, force: true });
	}
});
test("CLI diff writes a reusable report for saved snapshots", async () => {
	const { mkdtemp, readFile, writeFile, rm } = await import("node:fs/promises");
	const { tmpdir } = await import("node:os");
	const { join } = await import("node:path");
	const { spawnSync } = await import("node:child_process");
	const dir = await mkdtemp(join(tmpdir(), "window-crawl-"));
	try {
		const chrome = join(dir, "chrome.json"),
			native = join(dir, "native.json"),
			out = join(dir, "diff.json");
		const a = Object.create(null),
			b = Object.create(null);
		Object.defineProperty(a, "CONST", { value: 1 });
		Object.defineProperty(b, "CONST", { value: 2 });
		await writeFile(chrome, JSON.stringify({ result: snapshot(a) }));
		await writeFile(native, JSON.stringify(snapshot(b)));
		const command = spawnSync(
			process.execPath,
			[
				"scripts/window-crawl.mjs",
				"diff",
				"--chrome",
				chrome,
				"--native",
				native,
				"--out",
				out,
			],
			{ encoding: "utf8" },
		);
		assert.equal(command.status, 0, command.stderr);
		const report = JSON.parse(await readFile(out, "utf8"));
		assert.equal(report.differenceCount, 1);
		assert.equal(report.differences[0].kind, "constant");
	} finally {
		await rm(dir, { recursive: true, force: true });
	}
});

test("undetectable HTMLDDA-like objects keep properties, aliases and type distinction", async () => {
	const { spawnSync } = await import("node:child_process");
	const moduleURL = new URL("./window-crawl.mjs", import.meta.url).href;
	const script = `
		import assert from "node:assert/strict";
		import { crawlWindow, diffCrawls, constructWindowSpecimens } from ${JSON.stringify(moduleURL)};
		const all = %GetUndetectable();
		assert.equal(typeof all, "undefined");
		assert.notEqual(all, undefined);
		all.child = Object.create(null);
		all.self = all;
		const options = { readAccessors: "none" };
		const graph = crawlWindow({ all, alias: all, missing: undefined }, options);
		const property = key => graph.nodes[graph.root].properties.find(p => p.key === key).value;
		assert.equal(property("all").kind, "reference");
		assert.equal(property("all").ref, property("alias").ref);
		assert.equal(property("missing").type, "undefined");
		const node = graph.nodes[property("all").ref];
		assert.equal(node.undetectable, true);
		assert.equal(node.properties.find(p => p.key === "self").value.ref, node.id);
		assert.equal(node.properties.find(p => p.key === "child").value.kind, "reference");
		const direct = crawlWindow(all, options);
		const ordinary = Object.assign(Object.create(Object.getPrototypeOf(all)), all);
		ordinary.self = ordinary;
		const diff = diffCrawls(direct, crawlWindow(ordinary, options));
		assert.ok(diff.differences.some(d => d.kind === "undetectable"));
		JSON.stringify(graph);
	`;
	const result = spawnSync(
		process.execPath,
		["--allow-natives-syntax", "--input-type=module", "-e", script],
		{ encoding: "utf8" },
	);
	assert.equal(result.status, 0, result.stderr);
});

test("none policy does not invoke metadata or constructor getters", () => {
	let calls = 0;
	function Example() {
		calls++;
	}
	Object.defineProperty(Example, "name", {
		configurable: true,
		get() {
			calls++;
			return "Example";
		},
	});
	Object.defineProperty(Example, "length", {
		configurable: true,
		get() {
			calls++;
			return 0;
		},
	});
	const wrapped = new Proxy(Example, {
		get(target, key, receiver) {
			calls++;
			if (key === "prototype") throw Error("prototype getter must not run");
			return Reflect.get(target, key, receiver);
		},
	});
	const root = {
		wrapped,
		get constructor() {
			calls++;
			return Object;
		},
	};
	const graph = snapshot(root);
	assert.equal(calls, 0);
	const fn = graph.nodes.find((node) => node.path === 'Window["wrapped"]');
	assert.equal(fn.function.constructible, true);
	assert.equal(fn.function.name, undefined);
	assert.equal(fn.function.length, undefined);
	assert.equal(fn.properties.find((p) => p.key === "name").kind, "accessor");
});

test("nonstandard function metadata stays in the reference graph", () => {
	const make = () => {
		function example() {}
		const name = Object.create(null);
		name.self = name;
		Object.defineProperty(example, "name", { value: name, configurable: true });
		return example;
	};
	const a = snapshot(make()),
		b = snapshot(make());
	assert.doesNotThrow(() => JSON.stringify(a));
	assert.equal(
		a.nodes[a.root].properties.find((p) => p.key === "name").value.kind,
		"reference",
	);
	assert.equal(diffCrawls(a, b).differenceCount, 0);
});

test("constructed specimen errors and behavior remain explicit", () => {
	class CompositionEvent {
		constructor(_type, init) {
			this.data = init.data;
			this.detail = init.detail;
		}
	}
	class ClipboardEvent {
		constructor() {
			throw new TypeError("unavailable");
		}
	}
	class ImageData {
		constructor(width, height) {
			this.width = width;
			this.height = height;
			this.data = [];
		}
	}
	const specimens = constructWindowSpecimens({
		CompositionEvent,
		ClipboardEvent,
		ImageData,
	});
	assert.deepEqual(specimens.compositionEvent.behavior, {
		status: "ok",
		value: { data: "sample", detail: 3 },
	});
	assert.deepEqual(specimens.clipboardEvent, {
		status: "error",
		name: "TypeError",
	});
	assert.equal(specimens.imageData.behavior.value.ownsData, true);
	const result = snapshot(specimens);
	assert.equal(result.nodes[0].keys.includes("clipboardEvent"), true);
});

test("constructed specimens retain uninspectable thrown values", () => {
	const hostile = Object.defineProperty({}, "name", { get() { throw null; } });
	const specimens = constructWindowSpecimens({
		CompositionEvent: class { constructor() { throw null; } },
		ClipboardEvent: class { constructor() { throw hostile; } },
		ImageData: class { get width() { throw undefined; } },
	});
	assert.deepEqual(specimens.compositionEvent, { status: "error", name: "UnknownError" });
	assert.deepEqual(specimens.clipboardEvent, { status: "error", name: "UnknownError" });
	assert.deepEqual(specimens.imageData.behavior, { status: "error", name: "UnknownError" });
	assert.doesNotThrow(() => JSON.stringify(snapshot(specimens)));
});

test("constructed behavior changes are compared", () => {
	const make = (detail) => ({
		CompositionEvent: class {
			constructor() {
				this.data = "sample";
				this.detail = detail;
			}
		},
		ClipboardEvent: class {
			constructor() {
				this.clipboardData = null;
			}
		},
		ImageData: class {
			constructor() {
				this.width = 2;
				this.height = 2;
				this.data = [];
			}
		},
	});
	const result = differences(
		constructWindowSpecimens(make(3)),
		constructWindowSpecimens(make(4)),
	);
	assert.ok(
		result.differences.some(
			(difference) =>
				difference.path.endsWith('["detail"]') &&
				difference.kind === "constant",
		),
	);
});

test("standalone specimen probe reports its selection", async () => {
	const { mkdtemp, readFile, rm } = await import("node:fs/promises");
	const { tmpdir } = await import("node:os");
	const { join } = await import("node:path");
	const { spawnSync } = await import("node:child_process");
	const { runInNewContext } = await import("node:vm");
	const dir = await mkdtemp(join(tmpdir(), "window-specimens-"));
	try {
		const path = join(dir, "probe.js");
		const command = spawnSync(
			process.execPath,
			[
				"scripts/window-crawl.mjs",
				"probe",
				"--out",
				path,
				"--specimens",
				"--depth",
				"4",
				"--read-accessors",
				"none",
			],
			{ encoding: "utf8" },
		);
		assert.equal(command.status, 0, command.stderr);
		const result = JSON.parse(
			await runInNewContext(await readFile(path, "utf8"), {}),
		);
		assert.equal(result.selection.rootExpression, "constructed specimens");
		assert.ok(result.nodes[0].keys.includes("compositionEvent"));
	} finally {
		await rm(dir, { recursive: true, force: true });
	}
});

test("host specimens measure state and geometry", () => {
	class StorageEvent {
		constructor(_type, init) {
			Object.assign(this, init);
		}
	}
	class DOMMatrix {
		constructor() {
			this.is2D = true;
		}
		transformPoint({ x, y }) {
			return { x: x + 7, y: y + 9 };
		}
	}
	class WritableStream {
		constructor() {
			this.locked = false;
		}
		getWriter() {}
	}
	const value = constructWindowSpecimens({
		StorageEvent,
		DOMMatrix,
		WritableStream,
	});
	assert.deepEqual(value.storageEvent.behavior.value, {
		key: "key",
		oldValue: "old",
		newValue: "new",
	});
	assert.deepEqual(value.domMatrix.behavior.value, { x: 9, y: 12, is2D: true });
	assert.deepEqual(value.writableStream.behavior.value, {
		locked: false,
		getWriter: "function",
	});
});
