// Descriptor graph collector. The function is self-contained for raw CDP / V8 use.
export function crawlWindow(root, options = {}) {
	const policy = {
		maxDepth: options.maxDepth ?? 8,
		maxObjects: options.maxObjects ?? 12000,
		maxProperties: options.maxProperties ?? 120000,
		readAccessors: options.readAccessors ?? "root",
	};
	for (const name of ["maxDepth", "maxObjects", "maxProperties"]) {
		if (
			!Number.isSafeInteger(policy[name]) ||
			policy[name] < (name === "maxDepth" ? 0 : 1)
		)
			throw new TypeError(`Invalid ${name}`);
	}
	if (!["none", "root", "all"].includes(policy.readAccessors))
		throw new TypeError("Invalid readAccessors");
	const ownKeys = Reflect.ownKeys,
		descriptor = Object.getOwnPropertyDescriptor;
	const prototype = Object.getPrototypeOf,
		apply = Reflect.apply;
	const functionSource = Function.prototype.toString;
	const construct = Reflect.construct;
	// Ignore newTarget.prototype; only the internal constructor check is needed.
	const constructTarget = new Proxy(function () {}, { construct: () => ({}) });
	const seen = new WeakMap(),
		pending = [],
		nodes = [],
		truncations = [];
	const counts = {
		objects: 0,
		properties: 0,
		reads: 0,
		readErrors: 0,
		skippedAccessorObjects: 0,
		inspectionErrors: 0,
	};
	const errorName = (error) => {
		try {
			return String(error.name);
		} catch {
			return "UnknownError";
		}
	};
	const labels = (keys) => {
		const localCounts = new Map();
		return keys.map((key) => {
			if (typeof key === "string")
				return {
					raw: key,
					label: key.startsWith("@@") ? "@@string:" + JSON.stringify(key) : key,
				};
			for (const name of Object.getOwnPropertyNames(Symbol)) {
				if (typeof Symbol[name] === "symbol" && Symbol[name] === key)
					return { raw: key, label: `@@Symbol.${name}` };
			}
			const global = Symbol.keyFor(key);
			if (global !== undefined)
				return { raw: key, label: `@@global:${global}` };
			const text = key.description ?? "";
			const ordinal = (localCounts.get(text) ?? 0) + 1;
			localCounts.set(text, ordinal);
			return { raw: key, label: `@@local:${text}:${ordinal}` };
		});
	};
	const cut = (path, reason) => {
		truncations.push({ path, reason });
		return { kind: "unmeasured", reason };
	};
	const value = (input, depth, path) => {
		if (input === null) return { kind: "primitive", type: "null", value: null };
		const type = typeof input;
		const undetectable = type === "undefined" && input !== undefined;
		if (!undetectable && type !== "object" && type !== "function") {
			let scalar = input;
			if (type === "bigint" || type === "symbol") scalar = String(input);
			if (type === "undefined") scalar = null;
			if (
				type === "number" &&
				(!Number.isFinite(input) || Object.is(input, -0))
			)
				scalar = Object.is(input, -0) ? "-0" : String(input);
			return { kind: "primitive", type, value: scalar };
		}
		if (seen.has(input)) return { kind: "reference", ref: seen.get(input) };
		if (depth > policy.maxDepth) return cut(path, "depth");
		if (nodes.length >= policy.maxObjects) return cut(path, "objects");
		const id = nodes.length;
		seen.set(input, id);
		const node = {
			id,
			path,
			depth,
			kind: undetectable ? "object" : type,
			undetectable,
			keys: [],
			properties: [],
			reads: [],
			propertiesComplete: true,
		};
		nodes.push(node);
		pending.push({ object: input, node });
		return { kind: "reference", ref: id };
	};
	const rootValue = value(root, 0, "Window");
	if (rootValue.kind !== "reference")
		throw new TypeError("Root must be an object");
	for (let cursor = 0; cursor < pending.length; cursor++) {
		const { object, node } = pending[cursor];
		if (node.kind === "function") {
			node.function = {};
			try {
				node.function.source = apply(functionSource, object, []);
			} catch (error) {
				node.function.error = errorName(error);
				counts.inspectionErrors++;
			}
			try {
				construct(constructTarget, [], object);
				node.function.constructible = true;
			} catch {
				node.function.constructible = false;
			}
		}
		try {
			node.prototype = value(
				prototype(object),
				node.depth + 1,
				`${node.path}.[[Prototype]]`,
			);
		} catch (error) {
			node.prototype = { kind: "error", name: errorName(error) };
			counts.inspectionErrors++;
		}
		let keys;
		try {
			keys = labels(ownKeys(object));
			node.keys = keys.map((key) => key.label);
		} catch (error) {
			node.error = errorName(error);
			counts.inspectionErrors++;
			node.propertiesComplete = false;
			continue;
		}
		for (const { raw, label } of keys) {
			if (counts.properties >= policy.maxProperties) {
				node.propertiesComplete = false;
				cut(node.path, "properties");
				break;
			}
			counts.properties++;
			const path = `${node.path}[${JSON.stringify(label)}]`;
			try {
				const d = descriptor(object, raw);
				if (!d) {
					node.properties.push({ key: label, error: "disappeared" });
					counts.inspectionErrors++;
					continue;
				}
				const entry = {
					key: label,
					enumerable: d.enumerable,
					configurable: d.configurable,
					kind: "value" in d ? "data" : "accessor",
				};
				if (entry.kind === "data") {
					entry.writable = d.writable;
					entry.value = value(d.value, node.depth + 1, path);
				} else {
					entry.get = value(d.get, node.depth + 1, `${path}.[[Get]]`);
					entry.set = value(d.set, node.depth + 1, `${path}.[[Set]]`);
				}
				node.properties.push(entry);
			} catch (error) {
				node.properties.push({ key: label, error: errorName(error) });
				counts.inspectionErrors++;
			}
		}
		if (node.kind === "function") {
			for (const [field, type] of [
				["name", "string"],
				["length", "number"],
			]) {
				const property = node.properties.find((p) => p.key === field);
				if (
					property?.kind === "data" &&
					property.value.kind === "primitive" &&
					property.value.type === type
				)
					node.function[field] = property.value.value;
			}
		}
		// Read inherited singleton getters on the instance, never on a prototype as a fake instance.
		let isPrototype = false;
		try {
			const ctor = descriptor(object, "constructor")?.value;
			isPrototype =
				typeof ctor === "function" &&
				descriptor(ctor, "prototype")?.value === object;
		} catch (error) {
			node.prototypeTestError = errorName(error);
			counts.inspectionErrors++;
		}

		const read =
			policy.readAccessors === "all" ||
			(policy.readAccessors === "root" && node.id === rootValue.ref);
		if (!read || isPrototype || node.kind === "function") {
			counts.skippedAccessorObjects++;
			continue;
		}
		const shadowed = new Set(),
			owners = new Set();
		let owner = object;
		while (owner !== null && !owners.has(owner)) {
			owners.add(owner);
			let inherited;
			try {
				inherited = labels(ownKeys(owner));
			} catch {
				break;
			}
			for (const { raw, label } of inherited) {
				if (shadowed.has(raw)) continue;
				shadowed.add(raw);
				let d;
				try {
					d = descriptor(owner, raw);
				} catch (error) {
					node.reads.push({
						key: label,
						error: errorName(error),
						inspection: true,
					});
					counts.inspectionErrors++;
					continue;
				}
				if (!d?.get) continue;
				if (counts.reads >= policy.maxProperties) {
					cut(node.path, "reads");
					break;
				}
				counts.reads++;
				const entry = { key: label, inherited: owner !== object };
				try {
					entry.value = value(
						apply(d.get, object, []),
						node.depth + 1,
						`${node.path}[${JSON.stringify(label)}].[[Value]]`,
					);
				} catch (error) {
					entry.error = errorName(error);
					counts.readErrors++;
				}
				node.reads.push(entry);
			}
			try {
				owner = prototype(owner);
			} catch {
				break;
			}
		}
	}
	counts.objects = nodes.length;
	return {
		schemaVersion: 1,
		policy,
		root: rootValue.ref,
		counts,
		complete: truncations.length === 0 && counts.inspectionErrors === 0,
		truncations,
		nodes,
	};
}

// Resolve pairs of references. IDs and discovery order are local to each realm.
export function diffCrawls(chromeInput, nativeInput) {
	const unwrap = (input) =>
		input.result?.schemaVersion === 1 ? input.result : input;
	const chrome = unwrap(chromeInput),
		native = unwrap(nativeInput);
	if (chrome.schemaVersion !== 1 || native.schemaVersion !== 1)
		throw new TypeError("Expected Window crawl schemaVersion 1");
	const differences = [],
		unmeasured = [],
		pending = [{ a: chrome.root, b: native.root, path: "Window" }],
		visited = new Set();
	const aNodes = new Map(chrome.nodes.map((n) => [n.id, n])),
		bNodes = new Map(native.nodes.map((n) => [n.id, n]));
	const add = (path, kind, a, b) =>
		differences.push({ path, kind, chrome: a, native: b });
	const compareValue = (a, b, path, constant = false) => {
		if (a?.kind === "unmeasured" || b?.kind === "unmeasured") {
			unmeasured.push({ path, chrome: a, native: b });
			return;
		}
		if (a?.kind !== b?.kind) {
			add(path, "value-kind", a?.kind, b?.kind);
			return;
		}
		if (a?.kind === "reference") {
			pending.push({ a: a.ref, b: b.ref, path });
			return;
		}
		if (a?.type !== b?.type) add(path, "type", a?.type, b?.type);
		else if (constant && a?.value !== b?.value)
			add(path, "constant", a?.value, b?.value);
		else if (a?.kind === "error" && a.name !== b.name)
			add(path, "error", a.name, b.name);
	};
	for (let index = 0; index < pending.length; index++) {
		const pair = pending[index],
			key = `${pair.a}:${pair.b}`;
		if (visited.has(key)) continue;
		visited.add(key);
		const a = aNodes.get(pair.a),
			b = bNodes.get(pair.b),
			path = pair.path;
		if (!a || !b) {
			unmeasured.push({ path, reason: "missing-node-record" });
			continue;
		}
		if (a.kind !== b.kind) add(path, "object-kind", a.kind, b.kind);
		const aUndetectable = a.undetectable === true,
			bUndetectable = b.undetectable === true;
		if (aUndetectable !== bUndetectable)
			add(
				`${path}.[[IsHTMLDDA]]`,
				"undetectable",
				aUndetectable,
				bUndetectable,
			);
		for (const field of [
			"name",
			"length",
			"source",
			"constructible",
			"error",
		]) {
			if (a.function?.[field] !== b.function?.[field])
				add(
					`${path}.function.${field}`,
					"function",
					a.function?.[field],
					b.function?.[field],
				);
		}
		compareValue(a.prototype, b.prototype, `${path}.[[Prototype]]`);
		const aProperties = new Map(a.properties.map((p) => [p.key, p])),
			bProperties = new Map(b.properties.map((p) => [p.key, p]));
		for (const name of a.keys) {
			const propertyPath = `${path}[${JSON.stringify(name)}]`;
			if (!b.keys.includes(name)) {
				if (b.propertiesComplete && !b.error)
					add(propertyPath, "missing-property", true, false);
				else
					unmeasured.push({ path: propertyPath, reason: "native-enumeration" });
				continue;
			}
			const ap = aProperties.get(name),
				bp = bProperties.get(name);
			if (!ap || !bp || ap.error || bp.error) {
				unmeasured.push({
					path: propertyPath,
					reason: "property-record",
					chrome: ap?.error,
					native: bp?.error,
				});
				continue;
			}
			for (const field of ["kind", "enumerable", "configurable", "writable"])
				if (ap[field] !== bp[field])
					add(`${propertyPath}.${field}`, "descriptor", ap[field], bp[field]);
			if (ap.kind !== bp.kind) continue;
			if (ap.kind === "data")
				compareValue(
					ap.value,
					bp.value,
					propertyPath,
					ap.writable === false && bp.writable === false,
				);
			else {
				compareValue(ap.get, bp.get, `${propertyPath}.[[Get]]`);
				compareValue(ap.set, bp.set, `${propertyPath}.[[Set]]`);
			}
		}
		for (const name of b.keys)
			if (!a.keys.includes(name)) {
				if (a.propertiesComplete && !a.error)
					add(
						`${path}[${JSON.stringify(name)}]`,
						"extra-property",
						false,
						true,
					);
				else
					unmeasured.push({
						path: `${path}[${JSON.stringify(name)}]`,
						reason: "chrome-enumeration",
					});
			}
		const commonA = a.keys.filter((k) => b.keys.includes(k)),
			commonB = b.keys.filter((k) => a.keys.includes(k));
		if (JSON.stringify(commonA) !== JSON.stringify(commonB))
			add(`${path}.[[OwnKeyOrder]]`, "key-order", commonA, commonB);
		const aReads = new Map(a.reads.map((r) => [r.key, r]));
		const bReads = new Map(b.reads.map((r) => [r.key, r]));
		const dataRead = (start, name, records) => {
			const visited = new Set();
			let node = start;
			while (node && !visited.has(node.id)) {
				visited.add(node.id);
				const property = node.properties.find((p) => p.key === name);
				if (property)
					return property.kind === "data"
						? { value: property.value }
						: undefined;
				node =
					node.prototype?.kind === "reference"
						? records.get(node.prototype.ref)
						: undefined;
			}
		};
		for (const name of new Set([...aReads.keys(), ...bReads.keys()])) {
			const ar = aReads.get(name) ?? dataRead(a, name, aNodes);
			const br = bReads.get(name) ?? dataRead(b, name, bNodes);
			const readPath = `${path}[${JSON.stringify(name)}].[[Value]]`;
			if (!ar || !br) {
				unmeasured.push({ path: readPath, reason: "getter-not-read" });
				continue;
			}
			if (ar.error || br.error) {
				if (ar.error !== br.error)
					add(readPath, "getter-error", ar.error, br.error);
			} else compareValue(ar.value, br.value, readPath);
		}
	}
	return {
		schemaVersion: 1,
		chromeCounts: chrome.counts,
		nativeCounts: native.counts,
		policies: { chrome: chrome.policy, native: native.policy },
		comparedObjectPairs: visited.size,
		differenceCount: differences.length,
		unmeasuredCount: unmeasured.length,
		differences,
		unmeasured,
	};
}

// Construct a bounded set of explicit specimens. Failures are retained as evidence.
// This set is intentionally limited; callers can still select any other root expression.
export function constructWindowSpecimens(g = globalThis) {
	const attempt = (fn) => {
		try {
			return { status: "ok", value: fn() };
		} catch (error) {
			try {
				return { status: "error", name: String(error.name) };
			} catch {
				return { status: "error", name: "UnknownError" };
			}
		}
	};
	const cases = [
		[
			"compositionEvent",
			() =>
				new g.CompositionEvent("composition", { data: "sample", detail: 3 }),
			(event) => ({ data: event.data, detail: event.detail }),
		],
		[
			"inputCapabilities",
			() => new g.InputDeviceCapabilities({ firesTouchEvents: true }),
			(value) => ({
				firesTouchEvents: value.firesTouchEvents,
				compositionIdentity:
					new g.CompositionEvent("composition", { sourceCapabilities: value })
						.sourceCapabilities === value,
			}),
		],
		[
			"clipboardEvent",
			() => new g.ClipboardEvent("copy"),
			(event) => ({ clipboardDataIsNull: event.clipboardData === null }),
		],
		[
			"storageEvent",
			() =>
				new g.StorageEvent("storage", {
					key: "key",
					oldValue: "old",
					newValue: "new",
				}),
			(event) => ({
				key: event.key,
				oldValue: event.oldValue,
				newValue: event.newValue,
			}),
		],
		[
			"domMatrix",
			() => new g.DOMMatrix([1, 0, 0, 1, 7, 9]),
			(matrix) => {
				const point = matrix.transformPoint({ x: 2, y: 3 });
				return { x: point.x, y: point.y, is2D: matrix.is2D };
			},
		],
		[
			"writableStream",
			() => new g.WritableStream(),
			(stream) => ({
				locked: stream.locked,
				getWriter: typeof stream.getWriter,
			}),
		],
		[
			"imageData",
			() => new g.ImageData(2, 2),
			(image) => ({
				ownsData: Object.hasOwn(image, "data"),
				width: image.width,
				height: image.height,
			}),
		],
	];
	const specimens = Object.create(null);
	for (const [name, create, inspect] of cases) {
		const made = attempt(create);
		if (made.status === "ok") {
			const behavior = attempt(() => inspect(made.value));
			if (behavior.status === "ok") Object.freeze(behavior.value);
			specimens[name] = Object.freeze({
				status: "ok",
				instance: made.value,
				behavior: Object.freeze(behavior),
			});
		} else specimens[name] = Object.freeze(made);
	}
	return specimens;
}

import { readFileSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";
import { fileURLToPath } from "node:url";
if (
	process.argv[1] &&
	resolve(process.argv[1]) === fileURLToPath(import.meta.url)
) {
	const [command, ...args] = process.argv.slice(2);
	const arg = (name, fallback) => {
		const i = args.indexOf(name);
		return i < 0 ? fallback : args[i + 1];
	};
	const out = arg("--out");
	if (!out)
		throw new Error(
			"Pass --out FILE. Commands: probe | diff --chrome FILE --native FILE",
		);
	if (command === "probe") {
		const policy = {
			maxDepth: Number(arg("--depth", "8")),
			maxObjects: Number(arg("--max-objects", "12000")),
			maxProperties: Number(arg("--max-properties", "120000")),
			readAccessors: arg("--read-accessors", "all"),
		};
		const specimenMode = args.includes("--specimens");
		if (specimenMode && args.includes("--root-expression"))
			throw new Error("Choose --specimens or --root-expression");
		const rootExpression = specimenMode
			? `(${constructWindowSpecimens.toString()})(globalThis)`
			: arg("--root-expression", "globalThis");
		writeFileSync(
			out,
			`(async()=>{const result=(${crawlWindow.toString()})((${rootExpression}),${JSON.stringify(policy)});result.selection={rootExpression:${JSON.stringify(specimenMode ? "constructed specimens" : rootExpression)}};return JSON.stringify(result);})()\n`,
		);
	} else if (command === "diff") {
		const chrome = JSON.parse(readFileSync(arg("--chrome"), "utf8")),
			native = JSON.parse(readFileSync(arg("--native"), "utf8"));
		const report = diffCrawls(chrome, native);
		writeFileSync(out, JSON.stringify(report, null, 2) + "\n");
		console.log(
			JSON.stringify({
				comparedObjectPairs: report.comparedObjectPairs,
				differences: report.differenceCount,
				unmeasured: report.unmeasuredCount,
			}),
		);
	} else throw new Error("Expected probe or diff");
}
