import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import { nativeCssFilename, loadNativeCss } from "./opt-in-helpers/native.mjs";
import {
	createEnvironment,
	getParser,
	setParser,
} from "../src/runtime/index.mjs";
import { setParserMode } from "../src/runtime/parser.mjs";
const probe = readFileSync(
	new URL(
		"../crates/turbo-dom-browser-env/src/pi_large_utf16_0812_probe.js",
		import.meta.url,
	),
	"utf8",
);

test("innerHTML null clears elements, templates and shadow roots without changing undefined", () => {
	const { document } = createEnvironment("<!doctype html><body>");
	const host = document.createElement("div"),
		template = document.createElement("template"),
		shadow = host.attachShadow({ mode: "open" });
	for (const target of [host, template, shadow]) {
		target.innerHTML = "<b>keep</b>";
		const container = target === template ? template.content : target,
			old = container.firstChild;
		target.innerHTML = null;
		assert.equal(container.childNodes.length, 0);
		assert.equal(old.textContent, "keep");
		target.innerHTML = undefined;
		assert.equal(container.textContent, "undefined");
	}
});
const oracle = JSON.parse(
	readFileSync(
		new URL(
			"../harness/dom-wpt/oracles/pi-large-utf16-0812-chrome158.json",
			import.meta.url,
		),
	),
);
assert.equal(oracle.chromeVersion, "158.0.8127.88");
assert.equal(
	createHash("sha256").update(probe).digest("hex"),
	oracle.results[0].sha256,
);

test("fresh exact WASM loading rejects codec getters before bootstrap", () => {
	for (const key of [
		"TextDecoder",
		"TextEncoder",
		"Uint16Array",
		"Uint32Array",
	]) {
		const source = `
      import assert from 'node:assert/strict';
      import {createEnvironment,setParserMode} from './src/runtime/index.mjs';
      const field=Object.getOwnPropertyDescriptor(globalThis,${JSON.stringify(key)});
      let calls=0;
      setParserMode('wasm');
      Object.defineProperty(globalThis,${JSON.stringify(key)},{configurable:true,get(){calls++;throw Error('guest');}});
      let caught;
      try{createEnvironment('<?p \\ud800?>');}catch(error){caught=error;}
      finally{Object.defineProperty(globalThis,${JSON.stringify(key)},field);}
      assert.equal(caught?.message,'Unsafe UTF-16 parser intrinsics');
      assert.equal(calls,0);
      const env=createEnvironment('<?p \\ud800?>');
      assert.equal(env.document.childNodes[0].data,'\\ud800');
    `;
		execFileSync(process.execPath, ["--input-type=module", "-e", source], {
			cwd: new URL("..", import.meta.url),
			timeout: 30000,
		});
	}
});

test("exact parsing rechecks intrinsics after provider selection reentry", () => {
	const original = getParser(),
		env = createEnvironment("<!doctype html><body>keep</body>"),
		body = env.document.body;
	const field = Object.getOwnPropertyDescriptor(
			globalThis,
			"__TURBO_DOM_PARSER__",
		),
		method = Object.getOwnPropertyDescriptor(Uint16Array.prototype, "set");
	let providerReads = 0,
		unitCalls = 0,
		caught;
	const provider = {
		...original,
		parseHtmlPiDocumentUnits() {
			unitCalls++;
			throw Error("unsafe provider called");
		},
	};
	try {
		setParser(null);
		Object.defineProperty(globalThis, "__TURBO_DOM_PARSER__", {
			configurable: true,
			get() {
				providerReads++;
				Object.defineProperty(Uint16Array.prototype, "set", {
					configurable: true,
					value() {
						throw Error("guest method");
					},
				});
				return provider;
			},
		});
		try {
			env.reset("<?p \ud800?>");
		} catch (error) {
			caught = error;
		}
	} finally {
		if (method) Object.defineProperty(Uint16Array.prototype, "set", method);
		else delete Uint16Array.prototype.set;
		if (field) Object.defineProperty(globalThis, "__TURBO_DOM_PARSER__", field);
		else delete globalThis.__TURBO_DOM_PARSER__;
		setParser(original);
	}
	assert.equal(caught?.message, "Unsafe UTF-16 parser intrinsics");
	assert.ok(providerReads > 0);
	assert.equal(unitCalls, 0);
	assert.equal(env.document.body, body);
	assert.equal(body.textContent, "keep");
});

for (const parser of ["native", "wasm", "combined-native"])
	for (const domConformance of ["chrome-158", "spec"]) {
		test(`${parser}/${domConformance}: large malformed documents and fragment contexts match Chrome`, () => {
			if (parser === "combined-native") setParser(loadNativeCss());
			else setParserMode(parser);
			const env = createEnvironment("<!doctype html><body>", {
				domConformance,
			});
			try {
				const actual = JSON.parse(
					new Function("document", "DOMParser", `return (${probe})`)(
						env.document,
						env.window.DOMParser,
					),
				);
				assert.deepEqual(actual, oracle.results[0].result);
			} finally {
				env.reset();
				setParserMode(null);
			}
		});
	}

const edgesProbe = readFileSync(
	new URL(
		"../crates/turbo-dom-browser-env/src/pi_large_utf16_edges_0812_probe.js",
		import.meta.url,
	),
	"utf8",
);
const edgesOracle = JSON.parse(
	readFileSync(
		new URL(
			"../harness/dom-wpt/oracles/pi-large-utf16-edges-0812-chrome158.json",
			import.meta.url,
		),
	),
).results[1];
assert.equal(
	createHash("sha256").update(edgesProbe).digest("hex"),
	edgesOracle.sha256,
);
for (const parser of ["native", "wasm", "combined-native"]) {
	test(`${parser}: paired units and lone units at the source cap match Chrome`, () => {
		if (parser === "combined-native") setParser(loadNativeCss());
		else setParserMode(parser);
		const env = createEnvironment("<!doctype html><body>old</body>", {
			cssBackend: "js",
		});
		try {
			assert.deepEqual(
				JSON.parse(
					new Function("document", "DOMParser", `return (${edgesProbe})`)(
						env.document,
						env.window.DOMParser,
					),
				),
				edgesOracle.result,
			);
			const data = "\ud83d\ude00\ud800",
				source =
					"<!--" +
					"a".repeat(1048577) +
					"--><?p " +
					data +
					'?><body><template><b a="\udc00">' +
					data +
					"</b></template>";
			env.reset(source);
			const pi = env.document.childNodes[1],
				template = env.document.querySelector("template");
			assert.equal(pi.data, data);
			assert.equal(template.content.firstChild.getAttribute("a"), "\udc00");
			assert.equal(template.content.textContent, data);
			env.reset();
			assert.equal(env.document.childNodes[1].data, data);
			assert.equal(pi.data, data);
			const body = env.document.body;
			assert.throws(
				() => env.reset("<?p \ud800?>" + "x".repeat(8 * 1024 * 1024)),
				RangeError,
			);
			assert.equal(env.document.body, body);
			assert.equal(env.document.childNodes[1].data, data);
			env.reset("<body>clean</body>");
			assert.equal(env.document.body.textContent, "clean");
		} finally {
			setParserMode(null);
		}
	});
}

test("malformed initial HTML keeps the genuine combined-parser selection", () => {
	execFileSync(
		process.execPath,
		[
			"--input-type=module",
			"-e",
			`
    import assert from 'node:assert/strict';import {createRequire} from 'node:module';
    import {createEnvironment,getParser} from './src/runtime/index.mjs';
    const require=createRequire(import.meta.url);
    const env=createEnvironment('<?p \\ud800?><body>ok</body>',{parser:'native',cssBackend:'rust'});
    assert.equal(env.document.childNodes[0].data,'\\ud800');
    assert.equal(typeof getParser().TextDecoderState,'function');
    const modules=Object.keys(require.cache).filter(path=>path.endsWith('.node'));
    assert.ok(modules.some(path=>path.endsWith(${JSON.stringify(nativeCssFilename)})));
    assert.equal(modules.some(path=>path.includes('turbo-dom-parser.')),false);
  `,
		],
		{ cwd: new URL("..", import.meta.url), timeout: 30000 },
	);
});

test("typed bridge rejects replaced word-array methods without guest calls", () => {
	const original = getParser();
	let calls = 0,
		providerCalls = 0;
	const replacements = [
		[Uint16Array.prototype, "set"],
		[Uint32Array.prototype, "slice"],
		[Uint16Array, Symbol.species],
		[Uint32Array, Symbol.species],
	];
	try {
		setParser({
			...original,
			parseHtmlPiFragmentUnits() {
				providerCalls++;
				throw Error("provider called");
			},
		});
		const { document } = createEnvironment("<!doctype html><body>");
		const el = document.createElement("div");
		el.innerHTML = "<b>keep</b>";
		const child = el.firstChild;
		for (const [object, key] of replacements) {
			const saved = Object.getOwnPropertyDescriptor(object, key);
			try {
				Object.defineProperty(object, key, {
					configurable: true,
					get() {
						calls++;
						throw Error("guest");
					},
				});
				assert.throws(() => {
					el.innerHTML = "<?p \ud800?>";
				}, /Unsafe UTF-16 parser intrinsics/);
			} finally {
				if (saved) Object.defineProperty(object, key, saved);
				else delete object[key];
			}
			assert.equal(el.firstChild, child);
		}
		assert.equal(calls, 0);
		assert.equal(providerCalls, 0);
	} finally {
		setParser(original);
	}
});

test("typed bridge rejects changed word-array prototype chains", () => {
	const original = getParser();
	let calls = 0;
	try {
		setParser({
			...original,
			parseHtmlPiFragmentUnits() {
				calls++;
				throw Error("provider called");
			},
		});
		const { document } = createEnvironment("<!doctype html><body>");
		const el = document.createElement("div");
		for (const object of [
			Uint16Array.prototype,
			Uint32Array.prototype,
			Uint16Array,
			Uint32Array,
		]) {
			const saved = Object.getPrototypeOf(object);
			try {
				Object.setPrototypeOf(object, null);
				assert.throws(() => {
					el.innerHTML = "<?p \ud800?>";
				}, /Unsafe UTF-16 parser intrinsics/);
			} finally {
				Object.setPrototypeOf(object, saved);
			}
		}
		assert.equal(calls, 0);
	} finally {
		setParser(original);
	}
});
