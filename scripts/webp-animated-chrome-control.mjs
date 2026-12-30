// Chrome 158 parity probe for animated WebP container decode
// (turbo-dom#673, animated WebP slice).
//
// For every fixture under
// `crates/turbo-dom-browser-env/tests/fixtures/images/webp_animated/`
// this records:
//   - track metadata (canvas size, frame count, repetitionCount, decoded format),
//   - per-frame RGBA composited by Chrome (the same pixels a `<canvas>` ends up
//     holding after `drawImage(ImageBitmap.from(VideoFrame))` at the frame's
//     presentation time),
//   - per-frame `VideoFrame.duration` (microseconds in WebCodecs, divided by
//     1000 here so it compares to WebP ANMF.duration which is in ms).
//
// Readback path: WebCodecs `ImageDecoder` → per-frame `VideoFrame` →
// `createImageBitmap(frame, { premultiplyAlpha: 'none',
// colorSpaceConversion: 'none' })` → WebGL2 `texImage2D` with
// `UNPACK_PREMULTIPLY_ALPHA_WEBGL = false` → framebuffer `readPixels`.
// This is the one Chrome 158 route that returns the straight-alpha compositor
// bytes without premul/unpremul round-trip drift (the same route the
// partial-alpha 16-bit PNG probe settled on). Canvas 2D `getImageData` drifts
// by up to ~8 bytes on low-alpha pixels; WebGL with explicit no-premul does
// not.
//
// ImageDecoder requires a secure context. 127.0.0.1 is a "potentially
// trustworthy origin" to Chromium (even over plain HTTP), so a tiny
// localhost server is enough — no cert plumbing.
import { createHash } from "node:crypto";
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { createRequire } from "node:module";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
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

const here = dirname(fileURLToPath(import.meta.url));
const repo = resolve(here, "..");
const fixtureDir = join(
	repo,
	"crates/turbo-dom-browser-env/tests/fixtures/images/webp_animated",
);
const files = readdirSync(fixtureDir)
	.filter((f) => f.endsWith(".webp"))
	.sort();
if (files.length < 8) throw new Error("slice requires >=8 WebP fixtures");

const sources = files.map((f) => {
	const bytes = readFileSync(join(fixtureDir, f));
	return {
		id: f.replace(/\.webp$/, ""),
		file: `images/webp_animated/${f}`,
		bytes,
		sha256: hash(bytes),
	};
});

const server = createServer((_, res) => {
	res.writeHead(200, { "content-type": "text/html; charset=utf-8" });
	res.end("<!doctype html><body></body>");
});
await new Promise((ok) => server.listen(0, "127.0.0.1", ok));
const port = server.address().port;

const browser = await chromium.launch({
	executablePath: values.chrome,
	headless: true,
});
try {
	const version = browser.version();
	if (version !== "158.0.8127.88") throw new Error("Chrome version mismatch");
	const context = await browser.newContext({
		viewport: { width: 200, height: 200 },
		deviceScaleFactor: 1,
	});
	const page = await context.newPage();
	await page.goto(`http://127.0.0.1:${port}/`);
	const probeOk = await page.evaluate(
		() =>
			window.isSecureContext &&
			typeof ImageDecoder === "function" &&
			typeof createImageBitmap === "function" &&
			typeof OffscreenCanvas === "function" &&
			new OffscreenCanvas(1, 1).getContext("webgl2") !== null,
	);
	if (!probeOk) throw new Error("ImageDecoder + WebGL2 readback unavailable");

	const cases = [];
	for (const s of sources) {
		const b64 = s.bytes.toString("base64");
		const out = await page.evaluate(async (payload) => {
			const bin = atob(payload);
			const bytes = new Uint8Array(bin.length);
			for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);
			const dec = new ImageDecoder({ data: bytes, type: "image/webp" });
			await dec.tracks.ready;
			await dec.completed;
			const track = dec.tracks.selectedTrack;
			const frameCount = track.frameCount;
			const rawRepeat = track.repetitionCount;
			const repetitionCount =
				rawRepeat === Number.POSITIVE_INFINITY ? -1 : rawRepeat;
			const frames = [];
			let width = 0;
			let height = 0;
			for (let i = 0; i < frameCount; i++) {
				const result = await dec.decode({ frameIndex: i });
				const vf = result.image;
				const w = vf.displayWidth;
				const h = vf.displayHeight;
				if (i === 0) {
					width = w;
					height = h;
				}
				const bitmap = await createImageBitmap(vf, {
					premultiplyAlpha: "none",
					colorSpaceConversion: "none",
				});
				const canvas = new OffscreenCanvas(w, h);
				const gl = canvas.getContext("webgl2");
				gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, false);
				gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, false);
				gl.pixelStorei(gl.UNPACK_COLORSPACE_CONVERSION_WEBGL, gl.NONE);
				const tex = gl.createTexture();
				gl.bindTexture(gl.TEXTURE_2D, tex);
				gl.texImage2D(
					gl.TEXTURE_2D,
					0,
					gl.RGBA,
					gl.RGBA,
					gl.UNSIGNED_BYTE,
					bitmap,
				);
				const fb = gl.createFramebuffer();
				gl.bindFramebuffer(gl.FRAMEBUFFER, fb);
				gl.framebufferTexture2D(
					gl.FRAMEBUFFER,
					gl.COLOR_ATTACHMENT0,
					gl.TEXTURE_2D,
					tex,
					0,
				);
				if (
					gl.checkFramebufferStatus(gl.FRAMEBUFFER) !== gl.FRAMEBUFFER_COMPLETE
				)
					throw new Error("framebuffer incomplete");
				const buf = new Uint8Array(w * h * 4);
				gl.readPixels(0, 0, w, h, gl.RGBA, gl.UNSIGNED_BYTE, buf);
				bitmap.close();
				const durationUs = vf.duration;
				vf.close();
				frames.push({
					index: i,
					width: w,
					height: h,
					durationMs: durationUs === null ? null : durationUs / 1000,
					rgba: Array.from(buf),
				});
			}
			return {
				canvasWidth: width,
				canvasHeight: height,
				frameCount,
				repetitionCount,
				frames,
			};
		}, b64);
		cases.push({
			id: s.id,
			file: s.file,
			sha256: s.sha256,
			canvasWidth: out.canvasWidth,
			canvasHeight: out.canvasHeight,
			frameCount: out.frameCount,
			repetitionCount: out.repetitionCount,
			frames: out.frames,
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
					"WebP Container \u00a74.1 (VP8X/ANIM/ANMF) + WebCodecs ImageDecoder " +
					"composited frames, straight-alpha via WebGL2 no-premul readback.",
				cases,
			},
			null,
			2,
		)}\n`,
		{ flag: "wx" },
	);
} finally {
	await browser.close();
	server.close();
}
