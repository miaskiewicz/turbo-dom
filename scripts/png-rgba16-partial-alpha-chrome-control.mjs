// Chrome 158 CanvasImageSource parity probe for partial-alpha 16-bit PNGs:
// RGBA16 (colour type 6, bit depth 16) and GA16 (colour type 4, bit depth 16)
// with per-pixel alpha != 0 and != 65535 (turbo-dom#673, partial-alpha slice).
//
// Readback path (straight-alpha, no premul round-trip):
//   createImageBitmap(blob, { premultiplyAlpha: "none",
//                             colorSpaceConversion: "none" })
//   → WebGL2 `texImage2D` with `UNPACK_PREMULTIPLY_ALPHA_WEBGL = false`
//   → framebuffer `readPixels(RGBA, UNSIGNED_BYTE)`.
//
// Every other obvious readback path (canvas 2D `getImageData`, WebCodecs
// `ImageDecoder` with `premultiplyAlpha: "none"`) goes through Chrome's
// 8-bit premultiply/unpremultiply round-trip in storage and drifts off the
// raw PNG samples by up to ~8 bytes for low alpha. The WebGL path is the
// one Chrome 158 route that preserves the straight-alpha high byte that
// Blink's `SkPngCodec` produces via `png_set_strip_16`, matching
// `turbo_dom_browser_env::image_png::decode` (which goes
// `turbo-dom-layout::PngFrame` → `STRIP_16` → `to_rgba8`) byte for byte.
//
// PNG cases are generated inline (zero on-disk fixtures) and the oracle is
// written once with { id, pngBase64, width, height, chromeRgba } for each case.
import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { createRequire } from "node:module";
import { parseArgs } from "node:util";
import { deflateSync } from "node:zlib";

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

// --- PNG writers (ISO 15948, zlib IDAT, filter-0 rows) --------------------

function crc32(buf) {
	let c = 0xffffffff >>> 0;
	for (let i = 0; i < buf.length; i++) {
		c = c ^ buf[i];
		for (let k = 0; k < 8; k++)
			c = (c >>> 1) ^ (0xedb88320 & -(c & 1));
	}
	return (c ^ 0xffffffff) >>> 0;
}

function chunk(tag, body) {
	const length = Buffer.alloc(4);
	length.writeUInt32BE(body.length, 0);
	const tagBuf = Buffer.from(tag, "ascii");
	const crc = Buffer.alloc(4);
	crc.writeUInt32BE(crc32(Buffer.concat([tagBuf, body])), 0);
	return Buffer.concat([length, tagBuf, body, crc]);
}

function ihdr(width, height, colorType) {
	const buf = Buffer.alloc(13);
	buf.writeUInt32BE(width, 0);
	buf.writeUInt32BE(height, 4);
	buf.writeUInt8(16, 8); // bit depth
	buf.writeUInt8(colorType, 9);
	buf.writeUInt8(0, 10); // compression
	buf.writeUInt8(0, 11); // filter
	buf.writeUInt8(0, 12); // interlace
	return chunk("IHDR", buf);
}

function rawRows(width, height, channels, samples) {
	// samples: Uint16Array of width*height*channels samples, row-major
	const rowBytes = 1 + width * channels * 2;
	const raw = Buffer.alloc(rowBytes * height);
	let s = 0;
	for (let y = 0; y < height; y++) {
		const rowStart = y * rowBytes;
		raw[rowStart] = 0; // filter 0
		for (let x = 0; x < width; x++) {
			for (let c = 0; c < channels; c++) {
				const v = samples[s++] & 0xffff;
				raw.writeUInt16BE(v, rowStart + 1 + (x * channels + c) * 2);
			}
		}
	}
	return raw;
}

function buildPng(width, height, colorType, samples) {
	const channels = colorType === 6 ? 4 : colorType === 4 ? 2 : 0;
	if (!channels) throw new Error("only RGBA(6) and GA(4) supported");
	const sig = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);
	const raw = rawRows(width, height, channels, samples);
	const idat = chunk("IDAT", deflateSync(raw));
	return Buffer.concat([sig, ihdr(width, height, colorType), idat, chunk("IEND", Buffer.alloc(0))]);
}

// --- Cases ---------------------------------------------------------------

// Each case: id, width, height, colorType (6=RGBA, 4=GA), samples (Uint16Array).
// All cases are 4x4 (16 pixels) with partial alpha (alpha high byte in 1..254)
// covering the ramp Chrome's PNG decoder round-trips as STRIP_16 high-byte.
const cases = [];

function rgba16(id, pixels) {
	const w = 4, h = 4;
	const u = new Uint16Array(w * h * 4);
	for (let i = 0; i < 16; i++) {
		u[i * 4 + 0] = pixels[i][0];
		u[i * 4 + 1] = pixels[i][1];
		u[i * 4 + 2] = pixels[i][2];
		u[i * 4 + 3] = pixels[i][3];
	}
	cases.push({ id, width: w, height: h, colorType: 6, samples: u });
}

function ga16(id, pixels) {
	const w = 4, h = 4;
	const u = new Uint16Array(w * h * 2);
	for (let i = 0; i < 16; i++) {
		u[i * 2 + 0] = pixels[i][0];
		u[i * 2 + 1] = pixels[i][1];
	}
	cases.push({ id, width: w, height: h, colorType: 4, samples: u });
}

// 1. RGBA16 alpha ramp: alpha rises 0x1080, 0x2080, ..., 0xEE80 across 16 px
//    (high byte 16, 32, 48, 64, 80, 96, 112, 128, 144, 160, 176, 192, 208,
//    224, 236, 254 — all partial except none fully opaque / none zero).
rgba16(
	"rgba16_alpha_ramp",
	Array.from({ length: 16 }, (_, i) => [
		(i * 0x1111) & 0xffff,
		((15 - i) * 0x1111) & 0xffff,
		((i ^ 5) * 0x0808) & 0xffff,
		[
			0x1080, 0x2080, 0x3080, 0x4080, 0x5080, 0x6080, 0x7080, 0x8080,
			0x9080, 0xa080, 0xb080, 0xc080, 0xd080, 0xe080, 0xec80, 0xfe80,
		][i],
	]),
);

// 2. RGBA16 mid-alpha: all pixels at alpha 0x8000 (high byte 128), varied RGB.
rgba16(
	"rgba16_mid_alpha",
	Array.from({ length: 16 }, (_, i) => [
		(i * 0x1010) & 0xffff,
		((i * 0x0808) ^ 0x1234) & 0xffff,
		((i * 0x0404) ^ 0x5678) & 0xffff,
		0x8000,
	]),
);

// 3. RGBA16 near-transparent: alpha 0x0180 (high byte 1), nontrivial RGB.
//    Verifies the slice admits the smallest partial alpha without zeroing RGB.
rgba16(
	"rgba16_near_transparent",
	Array.from({ length: 16 }, (_, i) => [
		(0x1200 | i) & 0xffff,
		(0x5600 | ((i * 3) & 0xff)) & 0xffff,
		(0x9a00 | ((i * 5) & 0xff)) & 0xffff,
		0x0180,
	]),
);

// 4. RGBA16 opaque / partial mix: half the pixels at 0xFFFF (fully opaque,
//    already-admitted path), half at partial alpha. Chrome agrees STRIP_16
//    treats them the same way on the straight-alpha channel.
rgba16(
	"rgba16_opaque_partial_mix",
	Array.from({ length: 16 }, (_, i) => [
		(i * 0x0f0f) & 0xffff,
		((15 - i) * 0x0e0e) & 0xffff,
		((i ^ 0xa) * 0x0808) & 0xffff,
		i % 2 === 0 ? 0xffff : 0x4040 + i * 0x80,
	]),
);

// 5. RGBA16 "premul boundary": each pixel has alpha low enough that a stray
//    premultiply/unpremultiply round-trip would introduce >=1-byte drift in
//    at least one channel. Catches an accidental canvas detour.
rgba16(
	"rgba16_premul_boundary",
	[
		[0xff80, 0x4040, 0x2020, 0x4000],
		[0xffff, 0x8080, 0x1010, 0x2000],
		[0xc0c0, 0xff00, 0x1234, 0x1800],
		[0xffff, 0xffff, 0xffff, 0x0100],
		[0xff00, 0x00ff, 0x00ff, 0x3000],
		[0x8000, 0xff00, 0x8000, 0x6000],
		[0x4000, 0x2000, 0x8000, 0xa000],
		[0x2020, 0x4040, 0x8080, 0xc000],
		[0xff80, 0x8080, 0x4040, 0x5500],
		[0xff00, 0xff00, 0xff00, 0x7700],
		[0x1200, 0x3400, 0x5600, 0x9900],
		[0x7800, 0x9a00, 0xbc00, 0xdd00],
		[0xdef0, 0xbcde, 0x9abc, 0x3300],
		[0x5555, 0xaaaa, 0xcccc, 0x6600],
		[0x1111, 0x2222, 0x3333, 0x8800],
		[0xcafe, 0xbabe, 0xf00d, 0xaa00],
	],
);

// 6. GA16 alpha ramp: alpha rising, luma varying.
ga16(
	"ga16_alpha_ramp",
	Array.from({ length: 16 }, (_, i) => [
		(i * 0x1111) & 0xffff,
		[
			0x1000, 0x2000, 0x3000, 0x4000, 0x5000, 0x6000, 0x7000, 0x8000,
			0x9000, 0xa000, 0xb000, 0xc000, 0xd000, 0xe000, 0xec00, 0xfe00,
		][i],
	]),
);

// 7. GA16 mid alpha with mid luma: both channels at ~0x80 high byte.
ga16(
	"ga16_mid_alpha",
	Array.from({ length: 16 }, (_, i) => [
		(0x8000 + (i * 0x0404)) & 0xffff,
		(0x8000 + (((i * 7) & 0xff) * 0x100)) & 0xffff,
	]),
);

// 8. GA16 bright luma + partial alpha (common semi-transparent-on-white case).
ga16(
	"ga16_bright_partial",
	Array.from({ length: 16 }, (_, i) => [
		(0xe000 + (i * 0x0111)) & 0xffff,
		(0x4000 + (i * 0x0c00)) & 0xffff,
	]),
);

// 9. GA16 dark luma + partial alpha (semi-transparent-on-black).
ga16(
	"ga16_dark_partial",
	Array.from({ length: 16 }, (_, i) => [
		(0x0400 + (i * 0x0100)) & 0xffff,
		(0x2000 + (i * 0x0d00)) & 0xffff,
	]),
);

// --- Run through Chrome --------------------------------------------------

// ImageDecoder requires a secure context. 127.0.0.1 is a "potentially
// trustworthy origin" to Chromium (even over plain HTTP), so a tiny
// localhost server is enough — no cert plumbing.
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
	if (
		!(await page.evaluate(
			() =>
				window.isSecureContext &&
				typeof createImageBitmap === "function" &&
				typeof OffscreenCanvas === "function" &&
				new OffscreenCanvas(1, 1).getContext("webgl2") !== null,
		))
	) {
		throw new Error("WebGL2 straight-alpha readback unavailable");
	}

	const out = [];
	for (const c of cases) {
		const png = buildPng(c.width, c.height, c.colorType, c.samples);
		const pngBase64 = png.toString("base64");
		const chromeRgba = await page.evaluate(
			async ({ b64, w, h }) => {
				const bin = atob(b64);
				const bytes = new Uint8Array(bin.length);
				for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);
				const blob = new Blob([bytes], { type: "image/png" });
				const bitmap = await createImageBitmap(blob, {
					premultiplyAlpha: "none",
					colorSpaceConversion: "none",
				});
				if (bitmap.width !== w || bitmap.height !== h)
					throw new Error("bitmap size mismatch");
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
				return Array.from(buf);
			},
			{ b64: pngBase64, w: c.width, h: c.height },
		);
		out.push({
			id: c.id,
			colorType: c.colorType,
			width: c.width,
			height: c.height,
			pngBase64,
			pngSha256: hash(png),
			chromeRgba,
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
					"ISO 15948 \u00a712.5 + Chrome 158 ImageDecoder straight-alpha (STRIP_16; no canvas premul round-trip)",
				cases: out,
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
