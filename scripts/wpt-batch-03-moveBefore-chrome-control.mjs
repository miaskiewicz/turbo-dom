// Chrome 158 independent oracle for WPT v0.8.12 expansion wave 1, batch 3
// (`PLAN.json['batches'][2]`): the 8 `/dom/nodes/moveBefore/*.html` tests
// shipped by WPT pin `e4262470e942d456c363f674c6b5eec749845aca`.
//
// Each case is the unchanged original WPT testharness.js file. The fixture
// records, per test URL, every testharness subtest result (name, status,
// message) and the overall completion status. The Rust side never reads
// this fixture — it is the independent oracle the four-lane npm/WASM
// runner compares its own results to in
// `.evidence/release-0.8.12/wpt-expansion/batch-03/`.
//
// Usage: node scripts/wpt-batch-03-moveBefore-chrome-control.mjs \
//          --chrome /path/to/Google\ Chrome\ for\ Testing \
//          --out    .evidence/release-0.8.12/wpt-expansion/batch-03/oracle/chrome158.json
//
// Status values map the testharness.js constants:
//   0 = PASS, 1 = FAIL, 2 = TIMEOUT, 3 = NOTRUN, 4 = PRECONDITION_FAILED.
// The overall completion status is likewise 0 = OK, 1 = ERROR, 2 = TIMEOUT.
//
// PLAYWRIGHT_CORE picks a playwright-core install; defaults to the
// payroll-app sibling, matching other agent probes.
import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";

const here = dirname(fileURLToPath(import.meta.url));
const repo = resolve(here, "..");
const { values } = parseArgs({
	options: { chrome: { type: "string" }, out: { type: "string" } },
});
const chromePath = values.chrome || process.env.CHROME_EXECUTABLE;
if (!chromePath) {
	throw new Error(
		"pass --chrome /path/to/Chrome 158 (or set CHROME_EXECUTABLE)",
	);
}
const out = resolve(
	values.out ||
		join(
			repo,
			".evidence/release-0.8.12/wpt-expansion/batch-03/oracle/chrome158.json",
		),
);
const playwrightCore =
	process.env.PLAYWRIGHT_CORE ||
	resolve(repo, "../payroll-app/node_modules/playwright-core");
const require = createRequire(import.meta.url);
const { chromium } = require(playwrightCore);
const playwrightVersion = require(join(playwrightCore, "package.json")).version;

const hash = (bytes) => createHash("sha256").update(bytes).digest("hex");

// `.evidence/` is gitignored and lives only in the main checkout; any worktree
// resolves it against the published absolute path, as CLAUDE.md requires.
const evidenceRoot =
	process.env.TURBO_DOM_EVIDENCE_ROOT ||
	"/Users/grzegorz/github-flux/turbo-dom/.evidence";
const originalsRoot = resolve(
	evidenceRoot,
	"release-0.8.12/handoff-wpt-expansion-plan/originals",
);
const harnessRoot = resolve(
	evidenceRoot,
	"release-0.8.12/wpt-inputs/resources",
);

const urls = [
	"/dom/nodes/moveBefore/fieldset-child-blur-event.html",
	"/dom/nodes/moveBefore/fieldset-child-date-input-blur-event.html",
	"/dom/nodes/moveBefore/form-associated-custom-element-reset.html",
	"/dom/nodes/moveBefore/form-owner-after-move.html",
	"/dom/nodes/moveBefore/moveBefore-custom-element-registry.html",
	"/dom/nodes/moveBefore/moveBefore-id-map.html",
	"/dom/nodes/moveBefore/moveBefore-name-map.html",
	"/dom/nodes/moveBefore/nonce.html",
];

function loadBytes(absPath) {
	return readFileSync(absPath);
}

const harnessJs = loadBytes(join(harnessRoot, "testharness.js"));
const harnessReportJs = loadBytes(join(harnessRoot, "testharnessreport.js"));
const harnessHash = hash(harnessJs);
const harnessReportHash = hash(harnessReportJs);

async function run() {
	const browser = await chromium.launch({
		executablePath: chromePath,
		headless: true,
		args: ["--disable-web-security"],
	});
	const version = await browser.version();
	const context = await browser.newContext({
		viewport: { width: 800, height: 600 },
	});

	// Serve the two WPT harness resources via `wpt.local` so the test's
	// `<script src="/resources/testharness.js">` absolute references resolve.
	await context.route("**/*", (route, request) => {
		const url = new URL(request.url());
		if (url.hostname !== "wpt.local") {
			route.continue();
			return;
		}
		if (url.pathname === "/resources/testharness.js") {
			route.fulfill({
				status: 200,
				contentType: "application/javascript; charset=utf-8",
				body: harnessJs,
			});
			return;
		}
		if (url.pathname === "/resources/testharnessreport.js") {
			route.fulfill({
				status: 200,
				contentType: "application/javascript; charset=utf-8",
				body: harnessReportJs,
			});
			return;
		}
		// Each test HTML is served by its URL path.
		for (const u of urls) {
			if (url.pathname === u) {
				const absPath = join(originalsRoot, u.replace(/^\//, ""));
				route.fulfill({
					status: 200,
					contentType: "text/html; charset=utf-8",
					body: readFileSync(absPath),
				});
				return;
			}
		}
		route.fulfill({ status: 404, body: "not found" });
	});

	// Install the harness-result collector BEFORE testharness.js loads. We
	// cannot `page.evaluate()` after `page.goto(...)` on the same frame because
	// the document is navigated in. `addInitScript` queues a pre-script that
	// defines a setter on `window.add_completion_callback`; testharness.js
	// assigns its own implementation through that setter at `expose()` time,
	// after which we schedule a microtask that passes our own wrapper back.
	// The wrapper captures the full `tests[]` array the harness passes to the
	// completion callback, from which every subtest's name, status, message and
	// stack are read. This never races with harness internals because the
	// microtask runs after `expose()` and its surrounding `_init_tests()` have
	// completed; `window.tests.phase === 3` by then.
	await context.addInitScript(() => {
		window.__wptBatch3 = {
			subtests: [],
			overall: null,
			harnessLoaded: false,
		};
		let realCompletion = null;
		const extractSubtest = (t) => ({
			name: t.name,
			status: t.status,
			message: t.message || null,
			stack: t.stack || null,
		});
		const register = () => {
			if (!realCompletion) return;
			try {
				realCompletion((tests, status) => {
					window.__wptBatch3.subtests = (tests || []).map(extractSubtest);
					window.__wptBatch3.overall = {
						status: status.status,
						message: status.message || null,
					};
				});
			} catch (e) {
				window.__wptBatch3.overall = {
					status: 1,
					message: `callback registration failed: ${String(e)}`,
				};
			}
		};
		Object.defineProperty(window, "add_completion_callback", {
			configurable: true,
			get() {
				return realCompletion;
			},
			set(v) {
				window.__wptBatch3.harnessLoaded = true;
				realCompletion = v;
				Object.defineProperty(window, "add_completion_callback", {
					value: v,
					writable: true,
					configurable: true,
				});
				queueMicrotask(register);
			},
		});
	});
	const cases = [];
	for (const u of urls) {
		const absPath = join(originalsRoot, u.replace(/^\//, ""));
		const sourceBytes = readFileSync(absPath);
		const page = await context.newPage();
		const consoleErrors = [];
		page.on("pageerror", (err) => {
			consoleErrors.push(String(err.stack || err.message || err));
		});
		await page.goto(`http://wpt.local${u}`, { waitUntil: "load" });
		// After load, poll for the completion callback. `setup({explicit_done:true})`
		// is not used by any batch-3 test, so the harness fires completion once
		// every microtask-chained test() has resolved.
		const start = Date.now();
		let res = null;
		while (Date.now() - start < 30000) {
			const current = await page.evaluate(() => ({
				subtests: window.__wptBatch3.subtests,
				overall: window.__wptBatch3.overall,
				harnessLoaded: window.__wptBatch3.harnessLoaded,
			}));
			if (current.overall !== null) {
				res = current;
				break;
			}
			await new Promise((r) => setTimeout(r, 100));
		}
		if (res === null) {
			const current = await page.evaluate(() => ({
				subtests: window.__wptBatch3.subtests,
				harnessLoaded: window.__wptBatch3.harnessLoaded,
			}));
			res = {
				subtests: current.subtests,
				overall: {
					status: 2,
					message: current.harnessLoaded
						? "overall completion callback never fired"
						: "harness never installed callbacks",
				},
			};
		}
		cases.push({
			url: u,
			source: u.replace(/^\//, ""),
			sourceSha256: hash(sourceBytes),
			subtests: res.subtests,
			overall: res.overall,
			consoleErrors,
		});
		await page.close();
	}

	await context.close();
	await browser.close();

	const fixture = {
		pin: "e4262470e942d456c363f674c6b5eec749845aca",
		batch: 3,
		chromeBinary: chromePath,
		chromeVersion: version,
		playwrightVersion,
		harnessResources: {
			"resources/testharness.js": {
				sha256: harnessHash,
				gitBlob: "dd841a084662637b32b7f064b1816ab0b35f89d1",
			},
			"resources/testharnessreport.js": {
				sha256: harnessReportHash,
				gitBlob: "405a2d8b06f00fe8292e0e9d5b917e193cfd416c",
			},
		},
		cases,
	};
	writeFileSync(out, `${JSON.stringify(fixture, null, 2)}\n`);
}

await run();
