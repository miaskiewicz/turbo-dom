// Independent Chrome control for JavaScript and WebAssembly parser acceptance.
// Keep HTML tree construction in rtdom-core-chrome-control.mjs.
import { createRequire } from "node:module";
import { writeFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";

const repo = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const { values } = parseArgs({
	options: { chrome: { type: "string" }, out: { type: "string" } },
});
if (!values.chrome || !values.out)
	throw Error("Pass --chrome and --out; never overwrite an old control");
const require = createRequire(import.meta.url);
const playwrightCore =
	process.env.PLAYWRIGHT_CORE || resolve(repo, "node_modules/playwright-core");
const { chromium } = require(playwrightCore);
const playwrightVersion = require(
	resolve(playwrightCore, "package.json"),
).version;

const scripts = [
	["ordinary_function", "return 1 + 2"],
	["optional_chain", "return ({a:{b:3}})?.a?.b"],
	[
		"private_field",
		"class C { #x=4; get(){return this.#x} }; return new C().get()",
	],
	["class_duplicate_private", "class C { #x; #x; }"],
	["invalid_assignment", "return (1 = 2)"],
	["await_in_function", "await 1"],
	["using_declaration", "using x = { [Symbol.dispose](){} }; return 1"],
	["regexp_v", "return /[a&&b]/v.test('a')"],
];
const modules = [
	["module_export", "export const value = 7"],
	["top_level_await", "await Promise.resolve(); export const value = 8"],
	["duplicate_export", "export const x = 1; export {x as x}"],
	["invalid_import", "import { from 'x'"],
];
const wasm = [
	["empty_module", [0, 97, 115, 109, 1, 0, 0, 0]],
	["bad_magic", [0, 97, 115, 110, 1, 0, 0, 0]],
	["bad_version", [0, 97, 115, 109, 2, 0, 0, 0]],
];

const browser = await chromium.launch({
	executablePath: values.chrome,
	headless: true,
	args: ["--use-mock-keychain", "--password-store=basic"],
});
try {
	const page = await browser.newPage();
	const result = await page.evaluate(
		async ({ scripts, modules, wasm }) => {
			const failure = (error) => ({
				ok: false,
				name: error.name,
				message: error.message,
			});
			const scriptResults = scripts.map(([id, source]) => {
				try {
					const value = new Function(source)();
					return { id, ok: true, value: value ?? null };
				} catch (error) {
					return { id, ...failure(error) };
				}
			});
			const moduleResults = [];
			for (const [id, source] of modules) {
				try {
					const url = `data:text/javascript,${encodeURIComponent(source)}`;
					const namespace = await import(url);
					moduleResults.push({
						id,
						ok: true,
						exports: Object.keys(namespace),
						value: namespace.value ?? null,
					});
				} catch (error) {
					moduleResults.push({ id, ...failure(error) });
				}
			}
			const wasmResults = wasm.map(([id, bytes]) => {
				try {
					const module = new WebAssembly.Module(new Uint8Array(bytes));
					return { id, ok: true, exports: WebAssembly.Module.exports(module) };
				} catch (error) {
					return { id, ...failure(error) };
				}
			});
			return {
				scripts: scriptResults,
				modules: moduleResults,
				wasm: wasmResults,
			};
		},
		{ scripts, modules, wasm },
	);
	writeFileSync(
		values.out,
		`${JSON.stringify(
			{
				generator: "scripts/v8-syntax-chrome-control.mjs",
				chrome: browser.version(),
				playwright_core: playwrightVersion,
				cases: { scripts, modules, wasm },
				results: result,
			},
			null,
			2,
		)}\n`,
	);
	console.log(
		`Chrome ${browser.version()}: ${scripts.length} scripts, ${modules.length} modules, ${wasm.length} Wasm cases -> ${values.out}`,
	);
} finally {
	await browser.close();
}
