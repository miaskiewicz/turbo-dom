import { test } from "node:test";
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync, statSync } from "node:fs";
import { createRequire } from "node:module";
import {
	createEnvironment,
	DOMParser,
	setParser,
} from "../../src/runtime/index.mjs";
import { serializeTree } from "../../harness/serialize.mjs";
import { pathToFileURL } from "node:url";

// Run from any directory. Required environment variables intentionally have no
// defaults: a stale addon, old WASM, or changed Chrome receipt must fail closed.
const required = (key) => {
	const value = process.env[key];
	assert.ok(value, `${key} must name the reviewed artifact or SHA-256`);
	return value;
};
const sha256 = (path) =>
	createHash("sha256").update(readFileSync(path)).digest("hex");
const checkedFile = (pathKey, shaKey) => {
	const path = required(pathKey);
	assert.ok(statSync(path).isFile(), `${pathKey} is not a file: ${path}`);
	const actual = sha256(path);
	assert.equal(actual, required(shaKey), `${pathKey} identity changed`);
	return path;
};
const controlPath = new URL(
	"../../crates/turbo-dom/tests/fixtures/rtdom_core_chrome158.json",
	import.meta.url,
);
const controlBytes = readFileSync(controlPath);
assert.equal(
	createHash("sha256").update(controlBytes).digest("hex"),
	"83b75c741fbe54a5e0af34aa824c133218c1d8d826d4c55b6ab16f4591eb11e3",
);
const control = JSON.parse(controlBytes);
assert.equal(control.chrome, "158.0.8127.88");
assert.equal(control.documents.length, 198);
assert.equal(control.documents.filter((row) => row.context).length, 83);
assert.equal(new Set(control.documents.map((row) => row.id)).size, 198);

const nativePath = checkedFile("PARSER_NAPI_ADDON", "PARSER_NAPI_SHA256");
assert.match(nativePath, /\.node$/);
const native = createRequire(import.meta.url)(nativePath);
const wasmGluePath = checkedFile("PARSER_WASM_GLUE", "PARSER_WASM_GLUE_SHA256");
const wasmPath = checkedFile("PARSER_WASM_BINARY", "PARSER_WASM_SHA256");
assert.deepEqual([...readFileSync(wasmPath).subarray(0, 4)], [0, 97, 115, 109]);
const wasm = await import(pathToFileURL(wasmGluePath).href);
wasm.initSync({ module: readFileSync(wasmPath) });

// The shared html5lib dump retains topology, namespaces, attributes, text,
// comments, doctype identifiers and template content, rather than HTML alone.
// No adapter exceptions: every recorded input runs on both fresh artifacts.
for (const [backend, parser] of [
	["napi", native],
	["wasm-web", wasm],
]) {
	assert.equal(typeof parser.parse, "function");
	assert.equal(typeof parser.parseFragment, "function");
	for (const row of control.documents) {
		test(`${backend}: ${row.id}`, () => {
			const tree = row.context
				? parser.parseFragment(row.html, row.context)
				: parser.parse(row.html);
			assert.equal(serializeTree(tree), row.dump);
			if (!row.context)
				assert.equal(parser.parseBuffer(row.html).compatMode, row.compatMode);
		});
	}
}

const matrixSource = readFileSync(
	new URL(
		"../../crates/turbo-dom-browser-env/tests/fixtures/html_parser_matrix.js",
		import.meta.url,
	),
	"utf8",
);
const runMatrix = new Function(
	"document",
	"DOMParser",
	`return ${matrixSource}`,
);
for (const [backend, parser] of [
	["napi", native],
	["wasm-web", wasm],
]) {
	test(`npm-runtime/${backend}: all 198 inert parser structures`, () => {
		setParser(parser);
		const { document } = createEnvironment(
			`<!doctype html><body data-parser="${backend}">`,
		);
		const inputs = control.documents.map(({ id, html, context }) => ({
			id,
			html,
			context,
		}));
		const actual = runMatrix(document, DOMParser)(inputs);
		assert.deepEqual(
			actual,
			control.documents.map(({ id, dump, compatMode }) => ({
				id,
				dump,
				compatMode: compatMode ?? null,
			})),
		);
	});
}
