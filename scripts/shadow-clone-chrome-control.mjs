import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { parseArgs } from "node:util";
import { execFileSync } from "node:child_process";
const { values } = parseArgs({
	options: { chrome: { type: "string" }, out: { type: "string" } },
});
if (!values.chrome || !values.out) throw Error("--chrome and --out required");
const pin = JSON.parse(
	readFileSync(new URL("./agent/chrome-oracle-pin.json", import.meta.url)),
);
if (
	createHash("sha256").update(readFileSync(values.chrome)).digest("hex") !==
	pin.executable_sha256
)
	throw Error("Chrome executable hash mismatch");
if (
	execFileSync(values.chrome, ["--version"], { encoding: "utf8" }).trim() !==
	`Google Chrome for Testing ${pin.version}`
)
	throw Error("Chrome version mismatch");
const { chromium } = createRequire(import.meta.url)(
	process.env.PLAYWRIGHT_CORE ||
		"/Users/grzegorz/github-flux/turbo-surf/node_modules/playwright-core",
);
const browser = await chromium.launch({
	executablePath: values.chrome,
	headless: true,
	args: ["--use-mock-keychain", "--password-store=basic"],
});
try {
	const page = await browser.newPage();
	await page.route("**/*", (route) => route.abort());
	const result = await page.evaluate(() => {
		const rows = [];
		for (const mode of ["open", "closed"])
			for (const deep of [false, true]) {
				const host = document.createElement("div");
				host.innerHTML = "<i>light</i>";
				const root = host.attachShadow({
					mode,
					clonable: true,
					delegatesFocus: true,
				});
				root.innerHTML = "<span>shadow</span>";
				const imported = document.implementation
						.createHTMLDocument()
						.importNode(host, deep),
					copy = host.cloneNode(deep);
				// Closed roots stay hidden. A nested clone exposes its copied tree through layout-independent text only when open.
				const closedRootErrors = [];
				if (mode === "closed")
					for (const node of [copy, imported]) {
						try {
							node.attachShadow({ mode: "closed" });
							closedRootErrors.push(null);
						} catch (error) {
							closedRootErrors.push(error.name);
						}
					}
				rows.push({
					mode,
					deep,
					closedRootErrors,
					light: copy.innerHTML,
					root: copy.shadowRoot?.innerHTML ?? null,
					clonable: copy.shadowRoot?.clonable ?? null,
					focus: copy.shadowRoot?.delegatesFocus ?? null,
					importLight: imported.innerHTML,
					importRoot: imported.shadowRoot?.innerHTML ?? null,
				});
			}
		const order = [];
		const host = document.createElement("div");
		host.attachShadow({
			get clonable() {
				order.push("clonable");
				return true;
			},
			get delegatesFocus() {
				order.push("delegatesFocus");
				return true;
			},
			get mode() {
				order.push("mode");
				return "open";
			},
		});
		const reentry = document.createElement("div");
		let inner;
		let error = null;
		try {
			reentry.attachShadow({
				get clonable() {
					inner = reentry.attachShadow({ mode: "open" });
					return true;
				},
				mode: "open",
			});
		} catch (e) {
			error = e.name;
		}
		const seen = [];
		customElements.define(
			"shadow-clone-control",
			class extends HTMLElement {
				constructor() {
					super();
					seen.push(!!this.shadowRoot);
					if (!this.shadowRoot)
						this.attachShadow({ mode: "open", clonable: true }).innerHTML =
							"<b>custom</b>";
				}
			},
		);
		const custom = document.createElement("shadow-clone-control"),
			customCopy = custom.cloneNode(false);
		return {
			rows,
			order,
			reentry: { error, same: reentry.shadowRoot === inner },
			custom: {
				seen,
				root: customCopy.shadowRoot.innerHTML,
				clonable: customCopy.shadowRoot.clonable,
			},
		};
	});
	writeFileSync(
		values.out,
		JSON.stringify(
			{
				browser: await browser.version(),
				collectorSha256: createHash("sha256")
					.update(readFileSync(new URL(import.meta.url)))
					.digest("hex"),
				args: ["--use-mock-keychain", "--password-store=basic"],
				result,
			},
			null,
			2,
		) + "\n",
		{ flag: "wx" },
	);
} finally {
	await browser.close();
}
