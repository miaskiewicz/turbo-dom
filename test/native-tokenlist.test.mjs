import { test } from "node:test";
import assert from "node:assert/strict";
import { createNativeTokenList } from "../src/runtime/native-tokenlist.mjs";
import {
	createEnvironment,
	getCollectionHostSupport,
} from "../src/runtime/index.mjs";
import { readFileSync } from "node:fs";
import { createHash } from "node:crypto";
import {
	DOMTokenList,
	Document,
	createWindowTextRealm,
} from "../src/runtime/dom.mjs";

test("native token-list dispatcher covers live indexed reads and profile mutations", () => {
	let dispatch,
		strict = false;
	const source = { tokens: ["a", "b"] },
		prototype = {};
	const host = {
		create(proto, callback) {
			assert.equal(proto, prototype);
			dispatch = callback;
			return source;
		},
		isNative(value) {
			return value === source;
		},
	};
	const index = (key) =>
		typeof key === "string" && /^(0|[1-9][0-9]*)$/.test(key) ? Number(key) : -1;
	assert.equal(
		createNativeTokenList(
			host,
			prototype,
			source,
			(value) => value.tokens,
			index,
			() => strict,
		),
		source,
	);
	assert.deepEqual(dispatch("indices"), [0, 1]);
	assert.deepEqual(dispatch("names"), []);
	assert.equal(dispatch("get", "0"), "a");
	assert.equal(dispatch("get", "3"), undefined);
	assert.equal(dispatch("get", "word"), undefined);
	assert.deepEqual(dispatch("descriptor", "1"), {
		__proto__: null,
		value: "b",
		writable: false,
		enumerable: true,
		configurable: true,
	});
	assert.equal(dispatch("query", "0").writable, true);
	for (const operation of ["set", "define"])
		assert.equal(dispatch(operation, "0"), true);
	assert.equal(dispatch("delete", "0"), false);
	assert.equal(dispatch("delete", "2"), true);
	assert.equal(dispatch("set", "extra"), undefined);
	assert.equal(dispatch("unknown", "0"), undefined);
	strict = true;
	assert.equal(dispatch("query", "0").writable, false);
	for (const operation of ["set", "define"])
		assert.equal(dispatch(operation, "0"), false);
	source.tokens = ["next"];
	assert.equal(dispatch("get", "0"), "next");
	assert.deepEqual(dispatch("indices"), [0]);
	assert.throws(
		() =>
			createNativeTokenList(
				{
					...host,
					isNative() {
						return false;
					},
				},
				prototype,
				source,
				(value) => value.tokens,
				index,
				() => strict,
			),
		/Expected native token-list wrapper/,
	);
});

test(
	"qualified native token-list index operations match all pinned Chrome controls",
	{ skip: !getCollectionHostSupport().available },
	() => {
		const source = readFileSync(
			new URL(
				"../crates/turbo-dom-browser-env/src/tokenlist_index_0812_probe.js",
				import.meta.url,
			),
			"utf8",
		);
		const control = JSON.parse(
			readFileSync(
				new URL(
					"../harness/dom-wpt/oracles/tokenlist-index-0812-chrome158-v3.json",
					import.meta.url,
				),
			),
		);
		assert.equal(control.chromeVersion, "158.0.8127.88");
		assert.equal(
			createHash("sha256").update(source).digest("hex"),
			control.results[0].sha256,
		);
		const env = createEnvironment("<!doctype html><body>", {
			collectionBackend: "native",
		});
		assert.deepEqual(
			JSON.parse(
				new Function("document", "DOMTokenList", `return (${source})`)(
					env.document,
					env.window.DOMTokenList,
				),
			),
			control.results[0].result,
		);
	},
);

test("token lists retain per-window identity and borrowed method brands", () => {
	const a = createEnvironment('<!doctype html><div class="a b">'),
		b = createEnvironment("<!doctype html><div class=c>");
	const left = a.document.querySelector("div").classList,
		right = b.document.querySelector("div").classList;
	assert.notEqual(a.window.DOMTokenList, b.window.DOMTokenList);
	assert.equal(Object.getPrototypeOf(left), a.window.DOMTokenList.prototype);
	assert.equal(Object.getPrototypeOf(right), b.window.DOMTokenList.prototype);
	assert.equal(
		Object.getPrototypeOf(a.window.DOMTokenList.prototype),
		Object.prototype,
	);
	assert.equal(left instanceof a.window.DOMTokenList, true);
	assert.equal(right instanceof a.window.DOMTokenList, false);
	assert.equal(left instanceof DOMTokenList, true);
	assert.equal(right instanceof DOMTokenList, true);
	assert.equal(
		Object.create(DOMTokenList.prototype) instanceof DOMTokenList,
		false,
	);
	class ModuleSubclass extends DOMTokenList {}
	assert.equal(left instanceof ModuleSubclass, false);
	assert.equal(a.window.DOMTokenList.prototype.contains.call(right, "c"), true);
	assert.throws(
		() =>
			a.window.DOMTokenList.prototype.contains.call(
				Object.create(a.window.DOMTokenList.prototype),
				"c",
			),
		TypeError,
	);
	assert.equal(left[Symbol.iterator], Array.prototype.values);
	assert.throws(() => new a.window.DOMTokenList(), TypeError);
	const rel = a.document.createElement("link").relList;
	assert.equal(rel.supports("stylesheet"), true);
	assert.equal(rel.supports("not-a-supported-relation"), false);
});

test("strict token-list fallback rejects indexed writes without proxy invariant lies", () => {
	const env = createEnvironment("<!doctype html><div class=a>", {
			domConformance: "spec",
			collectionBackend: "js",
		}),
		list = env.document.querySelector("div").classList;
	assert.equal(Reflect.set(list, "0", "x"), false);
	assert.equal(
		Reflect.defineProperty(list, "0", { value: "x", configurable: false }),
		false,
	);
	assert.equal(list[0], "a");
	assert.equal((list.extra = 1), 1);
	assert.equal(list.extra, 1);
});

test("token-list brands and missing arguments use captured TypeError", () => {
	const env = createEnvironment("<!doctype html><div class=a>"),
		list = env.document.querySelector("div").classList,
		proto = env.window.DOMTokenList.prototype,
		OriginalTypeError = TypeError;
	const saved = Object.getOwnPropertyDescriptor(globalThis, "TypeError"),
		failures = [];
	let calls = 0;
	try {
		Object.defineProperty(globalThis, "TypeError", {
			configurable: true,
			value: function () {
				calls++;
				throw Error("guest constructor");
			},
		});
		for (const call of [
			() => new DOMTokenList(),
			() => list.contains.call({}, "a"),
			() => Object.getOwnPropertyDescriptor(proto, "value").get.call({}),
			() => list.contains(),
			() => list.supports("a"),
		]) {
			try {
				call();
			} catch (error) {
				failures.push(error);
			}
		}
	} finally {
		Object.defineProperty(globalThis, "TypeError", saved);
	}
	assert.equal(calls, 0);
	assert.equal(failures.length, 5);
	for (const error of failures)
		assert.equal(error instanceof OriginalTypeError, true);
});

test("standalone document realms expose their own token-list constructor", () => {
	const document = new Document(),
		realm = createWindowTextRealm(document),
		Type = realm.DOMTokenList;
	assert.equal(Type, realm.DOMTokenList);
	assert.equal(realm.constructorFor(class Unknown {}), null);
	const list = document.createElement("div").classList;
	assert.equal(Object.getPrototypeOf(list), Type.prototype);
	assert.equal(list instanceof Type, true);
});

test("cached token lists keep detached owners through reset and adoption", () => {
	const a = createEnvironment('<!doctype html><div class="a b">'),
		b = createEnvironment("<!doctype html><body>", { domConformance: "spec" }),
		element = a.document.querySelector("div"),
		list = element.classList,
		Type = a.window.DOMTokenList;
	a.reset("<!doctype html><div class=new>");
	assert.equal(a.window.DOMTokenList, Type);
	assert.equal(list.value, "a b");
	assert.equal(list, element.classList);
	list.add("before");
	assert.equal(a.document.querySelector("div").classList.value, "new");
	b.document.adoptNode(element);
	b.document.body.appendChild(element);
	list.add("c");
	assert.equal(element.getAttribute("class"), "a b before c");
	assert.equal(Reflect.set(list, "0", "x"), false);
	assert.equal(list.value, "a b before c");
	assert.equal(Object.getPrototypeOf(list), a.window.DOMTokenList.prototype);
	assert.equal(a.document.querySelector("div").classList.value, "new");
});

test("lazy token-list realm creation ignores replaced Object and Function globals", () => {
	const env = createEnvironment("<!doctype html><div class=a>", {
			observable: false,
			collectionBackend: "js",
		}),
		element = env.document.querySelector("div");
	const define = Object.defineProperty,
		object = Object.getOwnPropertyDescriptor(globalThis, "Object"),
		fn = Object.getOwnPropertyDescriptor(globalThis, "Function");
	let calls = 0,
		list,
		error;
	try {
		for (const name of ["Object", "Function"])
			define(globalThis, name, {
				configurable: true,
				get() {
					calls++;
					throw Error("guest global");
				},
			});
		try {
			list = element.classList;
		} catch (caught) {
			error = caught;
		}
	} finally {
		define(globalThis, "Object", object);
		define(globalThis, "Function", fn);
	}
	assert.equal(error, undefined);
	assert.equal(calls, 0);
	assert.equal(list.value, "a");
	assert.equal(Object.getPrototypeOf(list), env.window.DOMTokenList.prototype);
});

test("unsupported indices preserve genuine inherited getters on both backends", () => {
	const source = readFileSync(
		new URL(
			"../crates/turbo-dom-browser-env/src/tokenlist_prototype_0812_probe.js",
			import.meta.url,
		),
		"utf8",
	);
	const control = JSON.parse(
		readFileSync(
			new URL(
				"../harness/dom-wpt/oracles/tokenlist-prototype-0812-chrome158.json",
				import.meta.url,
			),
		),
	);
	assert.equal(
		createHash("sha256").update(source).digest("hex"),
		control.results[0].sha256,
	);
	for (const collectionBackend of ["js", "auto"]) {
		const env = createEnvironment("<!doctype html><body>", {
			collectionBackend,
		});
		const actual = JSON.parse(
			new Function("document", `return (${source})`)(env.document),
		);
		assert.deepEqual(actual.slice(0, 3), control.results[0].result.slice(0, 3));
		if (collectionBackend === "auto" && getCollectionHostSupport().available)
			assert.deepEqual(actual, control.results[0].result);
	}
});
