import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { parseArgs } from "node:util";

const { values } = parseArgs({
	options: { chrome: { type: "string" }, out: { type: "string" } },
});
if (!values.chrome || !values.out) throw new Error("Pass --chrome and --out");
const hash = (data) => createHash("sha256").update(data).digest("hex");
const executable = hash(readFileSync(values.chrome));
if (
	executable !==
	"61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
)
	throw new Error("Chrome pin mismatch");
const { chromium } = createRequire(import.meta.url)(
	process.env.PLAYWRIGHT_CORE,
);

// Chrome 158 `CanvasImageSource` parity for host-attested `blob:` URL images
// (miaskiewicz/turbo-dom#673). The host (turbo-surf) registers a blob under a
// UUID + origin + MIME; when an `<img src="blob:origin/UUID">` enters canvas
// via `drawImage`, Chrome 158 decodes it iff the MIME is a decodable image
// format AND the browsing context is same-origin. This probe records
// ground-truth for the admission predicate + the pixels every positive case
// paints, so the engine's `admits_blob_mime_bytes` + shared PNG/SVG decode
// agree with Chrome byte-for-byte.
//
// Each positive case has deterministic 1x1 pixels (solid fill) so the
// drawImage rasterization is byte-exact. Negative cases are recorded as
// `loaded: false`.

const b64 = (s) => Buffer.from(s, "utf8").toString("base64");
const ns = "http://www.w3.org/2000/svg";

// A 2x2 RGB PNG (one 8-bit scanline per row, filter-zero), hand-rolled so
// the probe does not depend on a fixture file. Row 0: red, blue. Row 1:
// green, white. Chrome 158's `drawImage` + `getImageData` reads back the
// same four opaque pixels.
const png2x2Rgb = Buffer.from(
	"iVBORw0KGgoAAAANSUhEUgAAAAIAAAACCAIAAAD91JpzAAAAEklEQVR42mP4zwAE/0Ho////AB/uBfuXrhxRAAAAAElFTkSuQmCC",
	"base64",
);

// A 1x1 bright-green RGB PNG (opaque), same hand-rolled pattern.
const pngGreen1x1 = Buffer.from(
	"iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR42mNg+M8AAAICAQBF9FLUAAAAAElFTkSuQmCC",
	"base64",
);

// A 4x4 solid-blue SVG (no `<script>`, no SMIL, no foreignObject).
const svgBlueRect = `<svg xmlns='${ns}' width='4' height='4'><rect width='4' height='4' fill='#0000ff'/></svg>`;

// A 4x4 SVG with a `<script>`: the static-SVG contract rejects it even when
// Chrome 158 happily draws it into canvas (where scripts do not run).
const svgWithScript = `<svg xmlns='${ns}' width='4' height='4'><script>void 0;</script><rect width='4' height='4' fill='#00ff00'/></svg>`;

const cases = [
	// Admitted: image/png blob, registered same-origin.
	{
		id: "png_rgb_2x2_same_origin",
		registeredAs: { mime: "image/png", bytes: png2x2Rgb },
		origin: "SAME",
		admitted: true,
	},
	{
		id: "png_green_1x1_same_origin",
		registeredAs: { mime: "image/png", bytes: pngGreen1x1 },
		origin: "SAME",
		admitted: true,
	},
	// Admitted: image/svg+xml blob, static-SVG contract, registered same-origin.
	{
		id: "svg_blue_4x4_same_origin",
		registeredAs: { mime: "image/svg+xml", bytes: Buffer.from(svgBlueRect) },
		origin: "SAME",
		admitted: true,
	},
	// Rejected: SVG with <script> — static-SVG contract rejects.
	{
		id: "svg_with_script_same_origin",
		registeredAs: { mime: "image/svg+xml", bytes: Buffer.from(svgWithScript) },
		origin: "SAME",
		admitted: false,
	},
	// Rejected: non-image MIME.
	{
		id: "text_plain_same_origin",
		registeredAs: { mime: "text/plain", bytes: Buffer.from("hello world") },
		origin: "SAME",
		admitted: false,
	},
	// Rejected: a MIME we don't admit in canvas even if Chrome might (e.g. gif).
	{
		id: "image_gif_same_origin",
		registeredAs: { mime: "image/gif", bytes: Buffer.from("GIF89a") },
		origin: "SAME",
		admitted: false,
	},
	// Rejected: revoked before load.
	{
		id: "png_revoked",
		registeredAs: { mime: "image/png", bytes: pngGreen1x1 },
		origin: "SAME",
		revoke: true,
		admitted: false,
	},
	// Rejected: unregistered UUID (fabricate a blob: URL Chrome never saw).
	{
		id: "unregistered_uuid",
		registeredAs: null,
		origin: "SAME",
		fabricateUrl:
			"blob:https://example.com/00000000-0000-0000-0000-000000000000",
		admitted: false,
	},
];

const browser = await chromium.launch({
	executablePath: values.chrome,
	headless: true,
});
try {
	const version = browser.version();
	if (version !== "158.0.8127.88") throw new Error("Chrome version mismatch");
	const context = await browser.newContext({
		viewport: { width: 400, height: 300 },
		deviceScaleFactor: 1,
	});
	const page = await context.newPage();
	// Serve content from a stable origin so blob: URLs embed it.
	await page.goto(
		"data:text/html,<!doctype html><canvas id=c width=16 height=16></canvas>",
	);
	const recorded = [];
	for (const c of cases) {
		const result = await page.evaluate(
			async ({ registeredAs, revoke, fabricateUrl }) => {
				let url = fabricateUrl;
				if (registeredAs) {
					const blob = new Blob([new Uint8Array(registeredAs.bytes)], {
						type: registeredAs.mime,
					});
					url = URL.createObjectURL(blob);
					if (revoke) URL.revokeObjectURL(url);
				}
				const img = new Image();
				img.src = url;
				const loaded = await img
					.decode()
					.then(() => true)
					.catch(() => false);
				if (!loaded) return { loaded: false, url };
				const canvas = document.getElementById("c");
				canvas.width = img.naturalWidth;
				canvas.height = img.naturalHeight;
				const ctx = canvas.getContext("2d", {
					willReadFrequently: true,
					colorSpace: "srgb",
				});
				ctx.clearRect(0, 0, canvas.width, canvas.height);
				ctx.drawImage(img, 0, 0);
				const data = ctx.getImageData(0, 0, canvas.width, canvas.height).data;
				return {
					loaded: true,
					url,
					width: img.naturalWidth,
					height: img.naturalHeight,
					rgba: Array.from(data),
				};
			},
			{
				registeredAs: c.registeredAs
					? {
							mime: c.registeredAs.mime,
							bytes: Array.from(c.registeredAs.bytes),
						}
					: null,
				revoke: !!c.revoke,
				fabricateUrl: c.fabricateUrl ?? null,
			},
		);
		recorded.push({
			id: c.id,
			admitted: c.admitted,
			mime: c.registeredAs?.mime ?? null,
			bytesBase64: c.registeredAs
				? c.registeredAs.bytes.toString("base64")
				: null,
			revoke: !!c.revoke,
			crossOrigin: false,
			loaded: result.loaded,
			width: result.width ?? null,
			height: result.height ?? null,
			rgba: result.rgba ?? null,
		});
	}
	writeFileSync(
		values.out,
		`${JSON.stringify(
			{
				browser: `Chrome/${version}`,
				executableSha256: executable,
				probeSha256: hash(readFileSync(new URL(import.meta.url))),
				specReference:
					"HTML spec 4.12.5 CanvasImageSource + Chrome 158 blob: URL admission",
				cases: recorded,
			},
			null,
			2,
		)}\n`,
		{ flag: "wx" },
	);
} finally {
	await browser.close();
}
