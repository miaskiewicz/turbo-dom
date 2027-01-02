import { test } from "node:test";
import { spawnSync } from "node:child_process";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { createEnvironment } from "../src/runtime/index.mjs";
const probe = readFileSync(
	new URL(
		"../crates/turbo-dom-browser-env/src/text_decoder_fatal_probe.js",
		import.meta.url,
	),
	"utf8",
);
const control = JSON.parse(
	readFileSync(
		new URL(
			"../harness/dom-wpt/oracles/text-decoder-fatal-reset-chrome-158.json",
			import.meta.url,
		),
	),
);
for (const domConformance of ["chrome-158", "spec"]) {
	test(`${domConformance}: fatal decoder recovery matches the reviewed 31-case profile`, () => {
		const { window } = createEnvironment("<!doctype html><body>", {
			domConformance,
		});
		const actual = JSON.parse(
			new Function("TextDecoder", `return ${probe}`)(window.TextDecoder),
		);
		assert.deepEqual(
			actual,
			control.controls[0][
				domConformance === "spec" ? "standardExpected" : "chromeObserved"
			],
		);
	});
}

const recoveryProbe = readFileSync(
	new URL(
		"../crates/turbo-dom-browser-env/src/text_decoder_recovery_0812_probe.js",
		import.meta.url,
	),
	"utf8",
);
const recoveryControl = JSON.parse(
	readFileSync(
		new URL(
			"../harness/dom-wpt/oracles/text-decoder-recovery-0812-chrome158.json",
			import.meta.url,
		),
	),
);
for (const domConformance of ["chrome-158", "spec"]) {
	test(`${domConformance}: all 74 split/error controls preserve other live streams`, () => {
		const { window } = createEnvironment("", { domConformance });
		const actual = JSON.parse(
			new Function("TextDecoder", `return ${recoveryProbe}`)(
				window.TextDecoder,
			),
		);
		assert.deepEqual(
			actual,
			recoveryControl[
				domConformance === "spec" ? "standardResetOracle" : "chromeObserved"
			],
		);
	});
}
test("canonical decoder brands, borrowed calls, and original host stay distinct", () => {
	const host = globalThis.TextDecoder,
		hostDecode = host.prototype.decode;
	const a = createEnvironment("").window,
		b = createEnvironment("", { domConformance: "spec" }).window;
	assert.notEqual(a.TextDecoder, host);
	assert.notEqual(a.TextDecoder, b.TextDecoder);
	const d = new a.TextDecoder();
	assert.equal(b.TextDecoder.prototype.decode.call(d, Uint8Array.of(65)), "A");
	assert.equal(d.encoding, "utf-8");
	assert.equal(d.fatal, false);
	assert.equal(d.ignoreBOM, false);
	assert.equal(Object.prototype.toString.call(d), "[object TextDecoder]");
	assert.equal(a.TextDecoder.length, 0);
	assert.equal(a.TextDecoder.prototype.decode.length, 0);
	assert.equal(
		Object.getOwnPropertyDescriptor(a.TextDecoder.prototype, "decode")
			.enumerable,
		true,
	);
	assert.throws(() => a.TextDecoder(), TypeError);
	assert.throws(
		() =>
			a.TextDecoder.prototype.decode.call(
				Object.create(a.TextDecoder.prototype),
			),
		TypeError,
	);
	assert.throws(
		() =>
			Object.getOwnPropertyDescriptor(
				a.TextDecoder.prototype,
				"encoding",
			).get.call({}),
		TypeError,
	);
	assert.equal(globalThis.TextDecoder, host);
	assert.equal(host.prototype.decode, hostDecode);
});
test("byte views, offsets, shared backing and option coercion", () => {
	const C = createEnvironment("", { domConformance: "spec" }).window
		.TextDecoder;
	for (const fatal of [true, false]) {
		const d = new C("utf-8", { fatal, ignoreBOM: true }),
			bytes = Uint8Array.of(0, 65, 66, 0);
		assert.equal(d.decode(bytes.subarray(1, 3)), "AB");
		assert.equal(d.decode(new DataView(bytes.buffer, 1, 2)), "AB");
		assert.equal(d.decode(Uint8Array.of(65).buffer), "A");
		const shared = new SharedArrayBuffer(2);
		new Uint8Array(shared).set([65, 66]);
		assert.equal(d.decode(shared), "AB");
		assert.equal(d.decode(new Uint8Array(shared)), "AB");
		assert.equal(d.decode(undefined, null), "");
		assert.equal(
			d.decode(Uint8Array.of(65), () => {}),
			"A",
		);
		for (const invalid of [null, {}, [], 42, "A", new Proxy(bytes, {})])
			assert.throws(() => d.decode(invalid), TypeError);
		for (const invalid of [1, true, "x", Symbol()])
			assert.throws(() => d.decode(bytes, invalid), TypeError);
		assert.throws(
			() =>
				d.decode(bytes, {
					get stream() {
						throw Error("stream");
					},
				}),
			/stream/,
		);
		const detached = new ArrayBuffer(1);
		structuredClone(detached, { transfer: [detached] });
		assert.equal(d.decode(detached), "");
	}
	assert.throws(() => new C("replacement"), RangeError);
	assert.throws(() => new C(Symbol()), TypeError);
});

test("CSS admission cert rejects fake or modified decoder families", async () => {
	const { isProfileTextDecoder } = await import(
		"../src/runtime/text-decoder-profile.mjs"
	);
	assert.equal(
		isProfileTextDecoder(function TextDecoder() {}),
		false,
	);
	const C = createEnvironment("").window.TextDecoder;
	assert.equal(isProfileTextDecoder(C), true);
	const field = Object.getOwnPropertyDescriptor(C.prototype, "decode");
	delete C.prototype.decode;
	assert.equal(isProfileTextDecoder(C), false);
	Object.defineProperty(C.prototype, "decode", {
		...field,
		value() {
			return "fake";
		},
	});
	assert.equal(isProfileTextDecoder(C), false);
	Object.defineProperty(C.prototype, "decode", field);
	const encoding = Object.getOwnPropertyDescriptor(C.prototype, "encoding");
	Object.defineProperty(C.prototype, "encoding", {
		...encoding,
		get() {
			return "fake";
		},
	});
	assert.equal(isProfileTextDecoder(C), false);
	Object.defineProperty(C.prototype, "encoding", { ...encoding, set() {} });
	assert.equal(isProfileTextDecoder(C), false);
	Object.defineProperty(C.prototype, "encoding", encoding);
	const parent = Object.getPrototypeOf(C.prototype);
	Object.setPrototypeOf(C.prototype, {});
	assert.equal(isProfileTextDecoder(C), false);
	Object.setPrototypeOf(C.prototype, parent);
	assert.equal(isProfileTextDecoder(C), true);
});

test("optional host codecs fail closed in fresh hosts", () => {
	const module = JSON.stringify(
		new URL("../src/runtime/text-decoder-profile.mjs", import.meta.url).href,
	);
	const scripts = [
		`globalThis.TextDecoder=undefined;const {createProfileTextDecoder}=await import(${module});if(createProfileTextDecoder(false)!==undefined)throw Error('missing host accepted');`,
		`globalThis.SharedArrayBuffer=undefined;const {createProfileTextDecoder}=await import(${module});const C=createProfileTextDecoder(false);let error;try{new C().decode({})}catch(e){error=e}if(error?.name!=='TypeError')throw Error('invalid buffer accepted');`,
	];
	for (const script of scripts) {
		const run = spawnSync(
			process.execPath,
			["--input-type=module", "-e", script],
			{ encoding: "utf8" },
		);
		assert.equal(run.status, 0, run.stderr);
	}
});
test("missing injected codec support gives a clear error", async () => {
	const { getParser, setParser } = await import("../src/runtime/parser.mjs");
	const original = getParser(),
		C = createEnvironment("").window.TextDecoder;
	try {
		setParser({ ...original, TextDecoderState: undefined });
		assert.throws(
			() => new C("utf-8", { fatal: true }).decode(Uint8Array.of(65)),
			/lacks streaming text codec support/,
		);
	} finally {
		setParser(null);
	}
});
test("decoder byte and BOM paths ignore guest iterators and string methods", () => {
	const C = createEnvironment("").window.TextDecoder;
	const bytes = Uint8Array.of(239, 187, 191, 65);
	bytes[Symbol.iterator] = () => {
		throw Error("guest iterator");
	};
	const code = String.prototype.charCodeAt,
		slice = String.prototype.slice;
	try {
		String.prototype.charCodeAt = () => {
			throw Error("guest charCodeAt");
		};
		String.prototype.slice = () => {
			throw Error("guest slice");
		};
		assert.equal(new C("utf-8", { fatal: true }).decode(bytes), "A");
	} finally {
		String.prototype.charCodeAt = code;
		String.prototype.slice = slice;
	}
});

test("private parser codec boundary rejects bad labels and survives repeated final calls", async () => {
	const { getParser } = await import("../src/runtime/parser.mjs");
	const State = getParser().TextDecoderState;
	assert.throws(() => new State(new TextEncoder().encode("replacement")));
	assert.throws(() => new State(Uint8Array.of(255)));
	const state = new State(new TextEncoder().encode("utf-8"));
	assert.equal(state.decode(Uint8Array.of(65), true, true), "A");
	assert.equal(state.decode(Uint8Array.of(66), true, true), "B");
	assert.equal(state.decode(Uint8Array.of(255), true, true) == null, true);
	assert.equal(state.decode(Uint8Array.of(255), true, false), "�");
	state.free?.();
});

const inputProbe = readFileSync(
	new URL(
		"../crates/turbo-dom-browser-env/src/text_decoder_input_0812_probe.js",
		import.meta.url,
	),
	"utf8",
);
const inputControl = JSON.parse(
	readFileSync(
		new URL(
			"../harness/dom-wpt/oracles/text-decoder-input-0812-shared-profile.json",
			import.meta.url,
		),
	),
);
for (const domConformance of ["chrome", "spec"])
	test(`${domConformance}: input conversion follows the isolated Chrome/IDL control`, () => {
		const { window } = createEnvironment("", { domConformance });
		const actual = JSON.parse(
			new Function("TextDecoder", `return ${inputProbe}`)(window.TextDecoder),
		);
		assert.deepEqual(
			actual,
			inputControl[
				domConformance === "spec" ? "standardExpected" : "chromeObserved"
			],
		);
	});
