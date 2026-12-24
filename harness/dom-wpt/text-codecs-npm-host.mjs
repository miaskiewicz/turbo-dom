// Run each WPT file in a fresh real Node realm. Keep its TypeError intact.
import { setTimeout as tick } from "node:timers/promises";
import { codecSource } from "./text-codecs-source.mjs";
import { readFileSync } from "node:fs";
import { installGlobals } from "../../src/environment/install.mjs";
import { setParserMode } from "../../src/runtime/parser.mjs";
const [harness, file, mode, parser] = process.argv.slice(2);
setParserMode(parser);
const hostSetTimeout = globalThis.setTimeout,
	hostClearTimeout = globalThis.clearTimeout,
	ownedTimers = new Set();
const installed = installGlobals(globalThis, { domConformance: mode });
try {
	globalThis.setTimeout = (fn, delay, ...args) => {
		const id = hostSetTimeout(fn, delay, ...args);
		ownedTimers.add(id);
		return id;
	};
	globalThis.clearTimeout = (id) => {
		ownedTimers.delete(id);
		hostClearTimeout(id);
	};
	const control = installed.env.document.createProcessingInstruction.bind(
		installed.env.document,
	);
	let standard = false;
	try {
		standard = control("\ufffd", "").target === "\ufffd";
	} catch (error) {
		if (error.name !== "InvalidCharacterError") throw error;
	}
	if (standard !== (mode === "spec")) throw Error("Wrong conformance mode");
	(0, eval)(readFileSync(harness, "utf8"));
	setup({ explicit_done: true, output: false });
	const results = [];
	let complete = null;
	add_result_callback((t) =>
		results.push({ name: t.name, status: t.status, message: t.message }),
	);
	add_completion_callback((_, status) => {
		complete = { status: status.status, message: status.message };
	});
	(0, eval)(codecSource(file, readFileSync(file, "utf8")));
	done();
	dispatchEvent(new Event("load"));
	for (let i = 0; i < 20 && !complete; i++) await tick(0);
	if (!complete) throw Error("WPT did not complete");
	process.stdout.write(
		JSON.stringify({
			results,
			complete,
			host: { profile: installed.env.conformance.id, parser, standard },
		}),
	);
} finally {
	for (const id of ownedTimers) hostClearTimeout(id);
	installed.teardown();
}
