// Instrument browser-env scripts or check changed Rust/JS branches. Test code is excluded.
import { createRequire } from "node:module";
import { rustSourceBranches } from "./parity-rust-branches.mjs";
import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync, mkdirSync, readdirSync } from "node:fs";
import { resolve, join, relative } from "node:path";
const root = resolve(import.meta.dirname, "..");
const require = createRequire(join(root, "package.json"));
const [mode, directoryArg, base] = process.argv.slice(2);
if (!mode || !directoryArg)
	throw Error(
		"Usage: parity-branch-coverage.mjs prepare|check DIRECTORY [BASE]",
	);
const directory = resolve(directoryArg);
const js = [
	"element_tokens.js",
	"cssom_view_fallback.js",
	"visual_viewport.js",
	"screen.js",
	"html_media.js",
	"offscreen_canvas.js",
	"image_bitmap.js",
	"video_frame.js",
	"svg_geometry.js",
	"svg_lengths.js",
	"svg_smil.js",
	"svg_matrix.js",
	"dom_traversal.js",
	"html_reflections.js",
	"html_tables.js",
	"browser_env.js",
	"document_basics.js",
	"chrome158_surface.js",
	"platform_globals.js",
	"observers.js",
	"sanitizer.js",
];
mkdirSync(directory, { recursive: true });
if (mode === "prepare") {
	const { createInstrumenter } = require("istanbul-lib-instrument");
	for (const name of js) {
		const file = join(root, "crates/turbo-dom-browser-env/src", name);
		const instrumenter = createInstrumenter({
			esModules: false,
			compact: false,
		});
		writeFileSync(
			join(directory, name),
			instrumenter.instrumentSync(readFileSync(file, "utf8"), file),
		);
	}
} else if (mode === "check") {
	if (!base) throw Error("check requires the base commit");
	execFileSync("git", ["rev-parse", "--verify", `${base}^{commit}`], {
		cwd: root,
		stdio: "ignore",
	});
	const { createCoverageMap } = require("istanbul-lib-coverage");
	const coverage = createCoverageMap({});
	for (const name of readdirSync(directory).filter((name) =>
		/^coverage-.*\.json$/.test(name),
	)) {
		coverage.merge(JSON.parse(readFileSync(join(directory, name), "utf8")));
	}
	for (const name of js) {
		if (!coverage.files().some((file) => file.endsWith("/" + name)))
			throw Error(`Missing JS coverage: ${name}`);
	}
	const changed = (file) => {
		const name = relative(root, file);
		let tracked = true;
		try {
			execFileSync("git", ["cat-file", "-e", `${base}:${name}`], {
				cwd: root,
				stdio: "ignore",
			});
		} catch {
			tracked = false;
		}
		if (!tracked) return () => true;
		const patch = execFileSync(
			"git",
			["diff", "--no-ext-diff", "-U0", base, "--", name],
			{ cwd: root, encoding: "utf8" },
		);
		const lines = new Set();
		for (const match of patch.matchAll(/^@@ .* \+(\d+)(?:,(\d+))? @@/gm)) {
			const start = Number(match[1]),
				count = match[2] === undefined ? 1 : Number(match[2]);
			for (let i = 0; i < count; i++) lines.add(start + i);
		}
		return (start, end = start) => {
			for (let i = start; i <= end; i++) if (lines.has(i)) return true;
			return false;
		};
	};
	const misses = [];
	let covered = 0,
		total = 0;
	for (const file of coverage.files()) {
		const data = coverage.fileCoverageFor(file).toJSON();
		const touches = changed(file);
		for (const [id, branch] of Object.entries(data.branchMap)) {
			if (!touches(branch.loc.start.line, branch.loc.end.line)) continue;
			data.b[id].forEach((count, arm) => {
				total++;
				if (count) covered++;
				else
					misses.push({
						file: relative(root, file),
						line: branch.loc.start.line,
						branch: branch.type,
						arm,
					});
			});
		}
	}
	const rust = JSON.parse(readFileSync(join(directory, "rust.json"), "utf8"));
	for (const name of [
		"fragment_stream.rs",
		"fragment_projection.rs",
		"sanitizer.rs",
		"document_stream.rs",
	]) {
		if (
			!rust.data.some((unit) =>
				unit.files.some(
					(file) => file.filename.endsWith("/" + name) && file.branches.length,
				),
			)
		)
			throw Error(`Missing Rust branch coverage: ${name}`);
	}
	for (const file of rustSourceBranches(
		rust.data.flatMap((unit) => unit.files),
	)) {
		const name = relative(root, file.filename);
		if (
			name.startsWith("..") ||
			!name.endsWith(".rs") ||
			/(?:^|\/)(?:tests|examples)\//.test(name) ||
			/(?:_tests|branch_coverage)\.rs$/.test(name)
		)
			continue;
		const touches = changed(file.filename);
		// These core files keep their test module at EOF, rather than in *_tests.rs.
		const source = readFileSync(file.filename, "utf8");
		const inlineTests =
			name.endsWith("/document_stream.rs") ||
			name.endsWith("/mutations.rs") ||
			name === "src/core.rs" ||
			name === "crates/turbo-dom/src/core.rs"
				? source.indexOf("\n#[cfg(test)]\nmod tests {")
				: -1;
		const testLine =
			inlineTests < 0
				? Infinity
				: source.slice(0, inlineTests).split("\n").length;
		for (const branch of file.branches) {
			if (branch[0] >= testLine || !touches(branch[0], branch[2])) continue;
			for (let arm = 0; arm < 2; arm++) {
				total++;
				if (branch[4 + arm]) covered++;
				else misses.push({ file: name, line: branch[0], branch: "rust", arm });
			}
		}
	}
	const report = {
		base,
		covered,
		total,
		percent: total ? (covered * 100) / total : 0,
		misses,
	};
	writeFileSync(
		join(directory, "changed-branches.json"),
		JSON.stringify(report, null, 2) + "\n",
	);
	console.log(JSON.stringify(report, null, 2));
	if (!total || misses.length) process.exitCode = 1;
} else throw Error(`Unknown mode: ${mode}`);
