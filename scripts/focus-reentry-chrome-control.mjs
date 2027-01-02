import { createHash } from "node:crypto";
import { readFileSync, writeFileSync, existsSync } from "node:fs";
import { createRequire } from "node:module";
import { resolve, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";
const { values } = parseArgs({
	options: { chrome: { type: "string" }, out: { type: "string" } },
});
if (
	!values.chrome ||
	!values.out ||
	existsSync(values.out) ||
	!process.env.PLAYWRIGHT_CORE
)
	throw Error("Pass --chrome, fresh --out and PLAYWRIGHT_CORE");
const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const pin = JSON.parse(
	readFileSync(resolve(root, "scripts/agent/chrome-oracle-pin.json")),
);
const sha = (bytes) => createHash("sha256").update(bytes).digest("hex");
if (sha(readFileSync(values.chrome)) !== pin.executable_sha256)
	throw Error("Unreviewed Chrome executable");
const require = createRequire(import.meta.url);
const { chromium } = require(process.env.PLAYWRIGHT_CORE);
const browser = await chromium.launch({
	executablePath: resolve(values.chrome),
	headless: true,
});
try {
	if ((await browser.version()) !== pin.version)
		throw Error("Chrome version mismatch");
	const results = [];
	for (const handler of ["blur", "focusout"])
		for (const clear of [false, true]) {
			const page = await browser.newPage();
			try {
				await page.setContent(
					"<!doctype html><body><input id=a><input id=b><input id=c>",
				);
				results.push(
					await page.evaluate(
						({ handler, clear }) => {
							const [a, b, c] = document.querySelectorAll("input");
							b.focus();
							const rows = [];
							for (const type of ["blur", "focus", "focusin", "focusout"])
								document.addEventListener(
									type,
									(e) =>
										rows.push([
											e.type,
											e.target.id,
											e.relatedTarget?.id ?? null,
											e.isTrusted,
										]),
									true,
								);
							b.addEventListener(
								handler,
								() => {
									c.focus();
									if (clear) c.blur();
								},
								{ once: true },
							);
							a.focus();
							return { active: document.activeElement.id, rows };
						},
						{ handler, clear },
					),
				);
			} finally {
				await page.close();
			}
		}
	writeFileSync(
		resolve(values.out),
		JSON.stringify(
			{
				schema: 1,
				chromeVersion: pin.version,
				chromeExecutableSha256: pin.executable_sha256,
				collector: {
					path: "scripts/focus-reentry-chrome-control.mjs",
					sha256: sha(readFileSync(fileURLToPath(import.meta.url))),
				},
				caseOrder: [
					"blur-retained",
					"blur-cleared",
					"focusout-retained",
					"focusout-cleared",
				],
				results,
			},
			null,
			2,
		) + "\n",
	);
} finally {
	await browser.close();
}
