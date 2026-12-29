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
			viewport: { width: 400, height: 300 },
			deviceScaleFactor: dpr,
		});
		for (const transform of ["none", "rotate(30deg)"])
			for (const kind of ["clip", "inset", "polygon", "circle"])
				for (const right of [9.75, 10, 10.25]) {
					const clip = {
						clip: `clip:rect(0,${right}px,30px,0)`,
						inset: `clip-path:inset(0 ${30 - right}px 0 0)`,
						polygon: `clip-path:polygon(0 0,${right}px 0,${right}px 30px,0 30px)`,
						circle: `clip-path:circle(${right / 2}px at ${right / 2}px 15px)`,
					}[kind];
					const html = `<!doctype html><body style="margin:0"><div id=owner style="position:absolute;left:100px;top:80px;width:10px;height:30px;overflow:hidden;transform:${transform};transform-origin:0 0"><div id=inner style="position:absolute;left:-10px;top:0;width:30px;height:30px;${clip}"><div id=target style="position:absolute;left:-30px;top:-30px;width:90px;height:90px;background:red"></div></div></div>`;
					await page.setContent(html);
					const points = await page.evaluate(() => {
						const style = getComputedStyle(document.getElementById("owner"));
						const m = new DOMMatrix(
							style.transform === "none" ? undefined : style.transform,
						);
						return [-1, -0.75, -0.5, -0.25, 0, 0.25, 0.5, 0.75, 1].map(
							(delta) => {
								const p = m.transformPoint({ x: delta, y: 15 });
								const point = [p.x + 100, p.y + 80];
								return {
									delta,
									point,
									hit: document
										.elementsFromPoint(...point)
										.some((e) => e.id === "target"),
								};
							},
						);
					});
					cases.push({ dpr, transform, kind, right, html, points });
				}
		await page.close();
	}
	writeFileSync(
		values.out,
		`${JSON.stringify({ browser: browser.version(), executableSha256: sha(readFileSync(values.chrome)), probeSha256: sha(readFileSync(new URL(import.meta.url))), viewport: [400, 300], args, cases }, null, 2)}\n`,
		{ flag: "wx" },
	);
} finally {
	await browser.close();
}
