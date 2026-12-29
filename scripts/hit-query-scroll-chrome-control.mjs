import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { parseArgs } from "node:util";
const { values } = parseArgs({
	options: { chrome: { type: "string" }, out: { type: "string" } },
});
if (!values.chrome || !values.out) throw Error("Pass --chrome and --out");
const sha = (bytes) => createHash("sha256").update(bytes).digest("hex");
const { chromium } = createRequire(import.meta.url)(
	process.env.PLAYWRIGHT_CORE,
);
const args = ["--use-mock-keychain", "--password-store=basic"];
const browser = await chromium.launch({
	executablePath: values.chrome,
	headless: true,
	args,
});
try {
	const cases = [];
	for (const dpr of [1, 2]) {
		const page = await browser.newPage({
			viewport: { width: 500, height: 400 },
			deviceScaleFactor: dpr,
		});
		for (const [name, owner, scroll] of [
			["overflow-unit-boundary", "overflow:hidden", 0],
			["paint-containment", "contain:paint", 0],
			["empty-width", "overflow:hidden;width:0", 0],
			["empty-height", "overflow:hidden;height:0", 0],
			["collapsed-scale", "overflow:hidden;transform:scale(0)", 0],
			[
				"scroll-translate",
				"overflow:hidden;transform:translate(3.25px,5.75px)",
				13,
			],
			["scroll-rotate", "overflow:hidden;transform:rotate(30deg)", 13],
			["scroll-reflect", "overflow:hidden;transform:scale(-1,1)", 13],
		]) {
			const html = `<!doctype html><style>body{margin:0}#scroller{position:absolute;left:60px;top:40px;width:300px;height:250px;overflow:hidden}#space{width:600px;height:600px}#owner{position:absolute;left:100px;top:80px;width:90px;height:70px;transform-origin:0 0;${owner}}#target{position:absolute;left:-200px;top:-200px;width:500px;height:500px;background:red}</style><div id=scroller><div id=space></div><div id=owner><div id=target></div></div></div>`;
			await page.setContent(html);
			const result = await page.evaluate((scroll) => {
				const scroller = document.getElementById("scroller");
				scroller.scrollTop = scroll;
				scroller.scrollLeft = scroll;
				const owner = document.getElementById("owner"),
					r = owner.getBoundingClientRect();
				const points = [];
				for (const delta of [
					-1.015625, -1, -0.999, -0.984376, -0.984375, -0.984374, -0.5,
					-0.015625, 0, 0.015625, 0.5, 0.984375, 1,
				])
					for (const [edge, x, y] of [
						["left", r.left + delta, r.top + r.height / 2],
						["right", r.right + delta, r.top + r.height / 2],
						["top", r.left + r.width / 2, r.top + delta],
						["bottom", r.left + r.width / 2, r.bottom + delta],
						["corner", r.left + delta, r.top + delta],
					])
						points.push({
							edge,
							delta,
							point: [x, y],
							hit: document
								.elementsFromPoint(x, y)
								.some((e) => e.id === "target"),
						});
				return {
					rect: [r.x, r.y, r.width, r.height],
					scroll: [scroller.scrollLeft, scroller.scrollTop],
					points,
				};
			}, scroll);
			cases.push({ name, dpr, html, ...result });
		}
		await page.close();
	}
	writeFileSync(
		values.out,
		`${JSON.stringify({ browser: browser.version(), executableSha256: sha(readFileSync(values.chrome)), probeSha256: sha(readFileSync(new URL(import.meta.url))), args, viewport: [500, 400], cases }, null, 2)}\n`,
		{ flag: "wx" },
	);
} finally {
	await browser.close();
}
