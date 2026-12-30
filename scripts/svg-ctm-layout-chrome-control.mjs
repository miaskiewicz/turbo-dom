// Capture Chrome 158's `SVGGraphicsElement.getCTM()` for the bounded chains
// turbo-dom-layout admits (turbo-dom#667). Each case renames every node to a
// bare `id="nN"` so the probe can walk the chain by index, overrides the outer
// `<svg>`'s used layout box through CSS (`width`/`height`) so Chrome's layout
// matches the fixture's `outer_used_box`, and reads the target element's live
// `SVGMatrix`.
import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";

const { values } = parseArgs({
	options: {
		chrome: { type: "string" },
		out: { type: "string" },
		fixture: { type: "string" },
	},
});
if (!values.chrome || !values.out || !values.fixture || !process.env.PLAYWRIGHT_CORE)
	throw new Error("--chrome, --out, --fixture and PLAYWRIGHT_CORE are required");

const require = createRequire(import.meta.url);
const { chromium } = require(process.env.PLAYWRIGHT_CORE);
const fixturePath = fileURLToPath(new URL(`../${values.fixture}`, import.meta.url));
const fixture = JSON.parse(readFileSync(fixturePath, "utf8"));
const probe = JSON.stringify(fixture.cases);
const probeSha256 = createHash("sha256").update(probe).digest("hex");

const browser = await chromium.launch({
	executablePath: values.chrome,
	headless: true,
	args: ["--use-mock-keychain", "--password-store=basic"],
});
try {
	const page = await browser.newPage();
	await page.setContent("<!doctype html><body></body>");
	const captured = await page.evaluate(async (cases) => {
		const SVG_NS = "http://www.w3.org/2000/svg";
		const out = [];
		for (const spec of cases) {
			const [ox, oy, owidth, oheight] = spec.outer_used_box;
			document.body.innerHTML = "";
			let parent = document.body;
			const nodes = [];
			for (let index = 0; index < spec.chain.length; index++) {
				const step = spec.chain[index];
				const element = document.createElementNS(SVG_NS, step.local);
				element.setAttribute("id", `n${index}`);
				for (const [name, value] of Object.entries(step.attrs || {})) {
					element.setAttribute(name, value);
				}
				for (const [property, value] of Object.entries(step.style || {})) {
					element.style.setProperty(property, value);
				}
				parent.appendChild(element);
				nodes.push(element);
				parent = element;
			}
			const root = nodes[0];
			if (root && root.localName === "svg") {
				root.style.position = "absolute";
				root.style.left = `${ox}px`;
				root.style.top = `${oy}px`;
				root.style.width = `${owidth}px`;
				root.style.height = `${oheight}px`;
			}
			const target = nodes[spec.target_index];
			const matrix = target.getCTM();
			out.push({
				name: spec.name,
				matrix: matrix ? [matrix.a, matrix.b, matrix.c, matrix.d, matrix.e, matrix.f] : null,
			});
		}
		return out;
	}, fixture.cases);
	writeFileSync(
		values.out,
		`${JSON.stringify(
			{
				browser: browser.version(),
				fixture: values.fixture,
				probeSha256,
				capturedAt: new Date().toISOString().slice(0, 10),
				result: captured,
			},
			null,
			2,
		)}\n`,
	);
} finally {
	await browser.close();
}
