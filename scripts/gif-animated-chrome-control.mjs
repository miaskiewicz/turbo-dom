// Chrome 158 CanvasImageSource parity probe for animated GIFs (turbo-dom#673
// animated-GIF slice). The slice admits multi-frame GIF89a with the NETSCAPE
// 2.0 loop count extension and the four spec disposal methods (0=unspecified,
// 1=do not dispose, 2=restore background, 3=restore previous) through the
// `turbo_dom_browser_env::image_gif_anim::decode` bridge.
//
// Readback path (straight-alpha, no premul round-trip):
//   const dec = new ImageDecoder({ data, type: 'image/gif',
//                                  premultiplyAlpha: 'none',
//                                  colorSpaceConversion: 'none' });
//   await dec.completed;
//   for (let i = 0; i < track.frameCount; i++) {
//     const { image } = await dec.decode({ frameIndex: i });
//     // image is a VideoFrame covering the FULL logical screen with the
//     // frame composited over the prior canvas per its disposal method;
//     // copy via copyTo to an ArrayBuffer at RGBA_UNORM.
//     const buf = new Uint8ClampedArray(image.allocationSize({format:'RGBA'}));
//     await image.copyTo(buf, { format: 'RGBA' });
//   }
//
// ImageDecoder for `image/gif` returns the COMPOSITED frame Chromium would
// paint at that frame index: disposal of the previous frame has been applied
// and the current frame has been drawn on top. This is the one Chrome 158
// route that surfaces every frame's final RGBA without the canvas 2D premul
// round-trip. Loop count is read back from `tracks.selectedTrack.repetitionCount`
// (0 = animate once, Infinity = infinite); frame delay is `image.duration`
// in microseconds and GIF stores it in centiseconds, so the stored value is
// `duration / 10000` (round to nearest, matching Blink's parse).
//
// GIF cases are generated inline (zero on-disk fixtures) and the oracle is
// written once with { id, gifBase64, width, height, loopCount, frames: [{
// delayCs, dispose, chromeRgba }] } for each case. loopCount is encoded as
// -1 for infinite (NETSCAPE loop_count = 0), 0 for "no NETSCAPE block /
// animate once", or the finite positive count.
import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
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

// --- GIF writers (GIF89a, ISO 23510 §23) ---------------------------------
//
// Encode a complete animated GIF89a with:
// - Logical screen descriptor (width, height, GCT flag, bg index = 0),
// - Global colour table of six RGB triplets (red, green, blue, white, black,
//   yellow) padded to eight entries so GCT size = 1 (2^(1+1) = 8). Blink
//   demands the GCT length be a power of two.
// - NETSCAPE 2.0 application extension with the loop count (unless loop=null,
//   the "no NETSCAPE block / play once" case).
// - Per frame: graphic control extension (delay_cs, disposal, no transparent
//   index), then image descriptor (left, top, width, height, no LCT, no
//   interlace), then the image data block compressed with LZW (minimum code
//   size = 3 because the palette holds <=8 entries).
// - Trailer (0x3B).

function u16le(v) {
	return Buffer.from([v & 0xff, (v >> 8) & 0xff]);
}

// LZW encode for GIF image data. Palette has at most 8 colours so minCodeSize=3,
// clear = 8, eoi = 9, first dict free slot = 10, max dict = 4096. Variable-width
// codes start at 4 bits and grow once the next unused code would overflow.
function lzwEncode(indices, minCodeSize) {
	const clear = 1 << minCodeSize;
	const eoi = clear + 1;
	let codeSize = minCodeSize + 1;
	let dict = new Map();
	for (let i = 0; i < clear; i++) dict.set(String.fromCharCode(i), i);
	let nextCode = eoi + 1;

	const bits = []; // array of { value, width }
	const emit = (value) => bits.push({ value, width: codeSize });
	emit(clear);

	let w = "";
	for (const k of indices) {
		const ch = String.fromCharCode(k);
		const wk = w + ch;
		if (dict.has(wk)) {
			w = wk;
		} else {
			emit(dict.get(w));
			if (nextCode < 4096) {
				dict.set(wk, nextCode);
				nextCode += 1;
				if (nextCode === (1 << codeSize) + 1 && codeSize < 12) codeSize += 1;
			} else {
				emit(clear);
				codeSize = minCodeSize + 1;
				dict = new Map();
				for (let i = 0; i < clear; i++) dict.set(String.fromCharCode(i), i);
				nextCode = eoi + 1;
			}
			w = ch;
		}
	}
	if (w.length > 0) emit(dict.get(w));
	emit(eoi);

	// Pack variable-width codes LSB-first into a byte stream.
	const bytes = [];
	let acc = 0;
	let accBits = 0;
	for (const { value, width } of bits) {
		acc |= (value & ((1 << width) - 1)) << accBits;
		accBits += width;
		while (accBits >= 8) {
			bytes.push(acc & 0xff);
			acc >>>= 8;
			accBits -= 8;
		}
	}
	if (accBits > 0) bytes.push(acc & 0xff);
	return Buffer.from(bytes);
}

function subBlocks(data) {
	const out = [];
	for (let i = 0; i < data.length; i += 255) {
		const chunk = data.subarray(i, Math.min(i + 255, data.length));
		out.push(Buffer.from([chunk.length]));
		out.push(chunk);
	}
	out.push(Buffer.from([0]));
	return Buffer.concat(out);
}

// --- Fixed palette (six distinct colours + two padding slots) ------------
// Indices used by the frames:
//   0 = red   (0xff, 0x00, 0x00)
//   1 = green (0x00, 0xcc, 0x00)
//   2 = blue  (0x00, 0x00, 0xff)
//   3 = white (0xff, 0xff, 0xff)
//   4 = black (0x00, 0x00, 0x00)
//   5 = yellow(0xff, 0xff, 0x00)
//   6/7 = unused padding (0, 0, 0)
const PALETTE = Buffer.from([
	0xff, 0x00, 0x00, 0x00, 0xcc, 0x00, 0x00, 0x00, 0xff, 0xff, 0xff, 0xff, 0x00,
	0x00, 0x00, 0xff, 0xff, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
]);
// RGBA for each index (alpha 0xff). Used only for sanity assertions; Chrome
// provides the authoritative composited pixels.
const PALETTE_RGBA = [
	[0xff, 0x00, 0x00, 0xff],
	[0x00, 0xcc, 0x00, 0xff],
	[0x00, 0x00, 0xff, 0xff],
	[0xff, 0xff, 0xff, 0xff],
	[0x00, 0x00, 0x00, 0xff],
	[0xff, 0xff, 0x00, 0xff],
	[0x00, 0x00, 0x00, 0xff],
	[0x00, 0x00, 0x00, 0xff],
];

function buildGif({ width, height, loopCount, frames }) {
	// loopCount:
	//   null => no NETSCAPE block (Blink: animate once, repetitionCount = 0)
	//   -1   => NETSCAPE loop 0 (infinite, repetitionCount = Infinity)
	//   n>=1 => NETSCAPE finite loop n (repetitionCount = n)
	const parts = [];
	parts.push(Buffer.from("GIF89a", "ascii"));

	// Logical screen descriptor. Packed byte:
	//   bit 7  : GCT flag = 1
	//   bits 6-4: colour resolution = 7 (ignored by decoders)
	//   bit 3  : sort flag = 0
	//   bits 2-0: GCT size exponent = 2 (2^(2+1) = 8 entries)
	const packed = 0x80 | (0x7 << 4) | 0x02;
	parts.push(u16le(width));
	parts.push(u16le(height));
	parts.push(Buffer.from([packed, 0, 0])); // bg colour index 0, no aspect
	parts.push(PALETTE); // 8-entry GCT

	// Optional NETSCAPE 2.0 application extension.
	if (loopCount !== null) {
		const netscapeLoop = loopCount === -1 ? 0 : loopCount;
		parts.push(Buffer.from([0x21, 0xff, 0x0b])); // extension, label, block size
		parts.push(Buffer.from("NETSCAPE2.0", "ascii"));
		parts.push(Buffer.from([0x03, 0x01])); // sub-block: 3 bytes, id = 1
		parts.push(u16le(netscapeLoop));
		parts.push(Buffer.from([0x00])); // sub-block terminator
	}

	// Frames.
	for (const frame of frames) {
		// Graphic control extension.
		const gcePacked = (frame.dispose & 0x7) << 2; // no user input, no transparent
		parts.push(
			Buffer.from([
				0x21,
				0xf9,
				0x04, // ext introducer, GCE label, block size
				gcePacked,
				frame.delayCs & 0xff,
				(frame.delayCs >> 8) & 0xff,
				0x00, // transparent index (unused)
				0x00, // terminator
			]),
		);
		// Image descriptor. Each frame may be a sub-rectangle inside the
		// logical screen: `frame.left` / `frame.top` default to 0 and
		// `frame.fw` / `frame.fh` default to the logical screen size.
		const fleft = frame.left ?? 0;
		const ftop = frame.top ?? 0;
		const fw = frame.fw ?? width;
		const fh = frame.fh ?? height;
		parts.push(Buffer.from([0x2c]));
		parts.push(u16le(fleft));
		parts.push(u16le(ftop));
		parts.push(u16le(fw));
		parts.push(u16le(fh));
		parts.push(Buffer.from([0x00])); // no LCT, no interlace, no sort
		// Image data: LZW min code size (3) then sub-blocks of the LZW stream.
		const lzw = lzwEncode(frame.indices, 3);
		parts.push(Buffer.from([0x03]));
		parts.push(subBlocks(lzw));
	}

	parts.push(Buffer.from([0x3b])); // trailer
	return Buffer.concat(parts);
}

// Generate an index buffer of width * height entries at the given fill index.
function solid(width, height, index) {
	return new Uint8Array(width * height).fill(index);
}

// Generate an index buffer with a solid border at `border` index and a solid
// centre at `centre` index, used by the disposal cases to make the difference
// between "restore to previous" and "restore to background" visible.
function framedCentre(width, height, border, centre, pad) {
	const buf = new Uint8Array(width * height).fill(border);
	for (let y = pad; y < height - pad; y++) {
		for (let x = pad; x < width - pad; x++) {
			buf[y * width + x] = centre;
		}
	}
	return buf;
}

// --- Eight Chrome 158 cases ----------------------------------------------
// Covers 2-frame, 5-frame, loop count 0/1/3, and each disposal method.

const cases = [];

// 1. 2-frame simple: no NETSCAPE block (Blink: play once), dispose=Any.
cases.push({
	id: "two_frame_play_once",
	width: 4,
	height: 4,
	loopCount: null,
	// Blink reports repetitionCount = 0 when no NETSCAPE block is present.
	expectedRepetitionCount: 0,
	frames: [
		{ delayCs: 10, dispose: 0, indices: solid(4, 4, 0) }, // red
		{ delayCs: 20, dispose: 0, indices: solid(4, 4, 1) }, // green
	],
});

// 2. 5-frame simple: NETSCAPE loop 0 (infinite), each frame a different colour.
cases.push({
	id: "five_frame_infinite",
	width: 4,
	height: 4,
	loopCount: -1,
	expectedRepetitionCount: "Infinity",
	frames: [
		{ delayCs: 5, dispose: 1, indices: solid(4, 4, 0) }, // red
		{ delayCs: 7, dispose: 1, indices: solid(4, 4, 1) }, // green
		{ delayCs: 9, dispose: 1, indices: solid(4, 4, 2) }, // blue
		{ delayCs: 11, dispose: 1, indices: solid(4, 4, 3) }, // white
		{ delayCs: 13, dispose: 1, indices: solid(4, 4, 5) }, // yellow
	],
});

// 3. Finite loop count 1 (play twice total — once + one repeat; Blink exposes
//    repetitionCount = 1 since repetitionCount counts repetitions past the
//    first pass).
cases.push({
	id: "loop_finite_one",
	width: 4,
	height: 4,
	loopCount: 1,
	expectedRepetitionCount: 1,
	frames: [
		{ delayCs: 10, dispose: 1, indices: solid(4, 4, 2) }, // blue
		{ delayCs: 10, dispose: 1, indices: solid(4, 4, 5) }, // yellow
	],
});

// 4. Finite loop count 3.
cases.push({
	id: "loop_finite_three",
	width: 4,
	height: 4,
	loopCount: 3,
	expectedRepetitionCount: 3,
	frames: [
		{ delayCs: 8, dispose: 1, indices: solid(4, 4, 0) }, // red
		{ delayCs: 8, dispose: 1, indices: solid(4, 4, 4) }, // black
	],
});

// 5-8 use an 8x8 logical screen with a 4x4 sub-frame image descriptor
// positioned at (2, 2), so pixels outside the sub-frame are determined by
// the prior canvas state and the disposal method. That is the one
// configuration in which the four disposal methods are observable in the
// composited Chrome output (a full-screen frame overwrites every pixel and
// hides the disposal rule).

// 5. Disposal 0 = unspecified. GIF89a §23 says "decoder is not required to
//    take any action"; Blink treats it as `Keep`, i.e. the prior frame's
//    pixels outside the sub-frame remain visible.
cases.push({
	id: "dispose_unspecified",
	width: 8,
	height: 8,
	loopCount: -1,
	expectedRepetitionCount: "Infinity",
	frames: [
		{
			delayCs: 10,
			dispose: 0,
			left: 0,
			top: 0,
			fw: 8,
			fh: 8,
			indices: solid(8, 8, 3), // full-screen white anchor
		},
		{
			delayCs: 10,
			dispose: 0,
			left: 2,
			top: 2,
			fw: 4,
			fh: 4,
			indices: solid(4, 4, 0), // red centre over white; dispose=unspecified
		},
	],
});

// 6. Disposal 1 = do not dispose. Prior sub-frame's pixels stay on the
//    canvas; the next sub-frame paints on top.
cases.push({
	id: "dispose_keep",
	width: 8,
	height: 8,
	loopCount: -1,
	expectedRepetitionCount: "Infinity",
	frames: [
		{
			delayCs: 10,
			dispose: 1,
			left: 0,
			top: 0,
			fw: 8,
			fh: 8,
			indices: solid(8, 8, 3), // full-screen white anchor
		},
		{
			delayCs: 10,
			dispose: 1,
			left: 2,
			top: 2,
			fw: 4,
			fh: 4,
			indices: solid(4, 4, 1), // green centre; dispose=keep
		},
		{
			delayCs: 10,
			dispose: 1,
			left: 0,
			top: 0,
			fw: 2,
			fh: 2,
			indices: solid(2, 2, 2), // blue corner; still see green centre from prior frame
		},
	],
});

// 7. Disposal 2 = restore to background. Blink treats GIF background as
//    transparent, so after a sub-frame with dispose=Background the pixels
//    inside that sub-frame's rectangle return to fully transparent before
//    the next frame is composited (pixels outside that rectangle are
//    unaffected).
cases.push({
	id: "dispose_background",
	width: 8,
	height: 8,
	loopCount: -1,
	expectedRepetitionCount: "Infinity",
	frames: [
		{
			delayCs: 10,
			dispose: 1,
			left: 0,
			top: 0,
			fw: 8,
			fh: 8,
			indices: solid(8, 8, 3), // full-screen white anchor (keep)
		},
		{
			delayCs: 10,
			dispose: 2,
			left: 2,
			top: 2,
			fw: 4,
			fh: 4,
			indices: solid(4, 4, 0), // red centre; dispose=background clears this patch
		},
		{
			delayCs: 10,
			dispose: 1,
			left: 0,
			top: 0,
			fw: 2,
			fh: 2,
			indices: solid(2, 2, 2), // blue corner; the centre is now transparent (bg)
		},
	],
});

// 8. Disposal 3 = restore to previous. The decoder keeps the canvas before
//    this frame was drawn and restores it after displaying the frame,
//    before drawing the next.
cases.push({
	id: "dispose_previous",
	width: 8,
	height: 8,
	loopCount: -1,
	expectedRepetitionCount: "Infinity",
	frames: [
		{
			delayCs: 10,
			dispose: 1,
			left: 0,
			top: 0,
			fw: 8,
			fh: 8,
			indices: solid(8, 8, 3), // full-screen white anchor (keep)
		},
		{
			delayCs: 10,
			dispose: 3,
			left: 2,
			top: 2,
			fw: 4,
			fh: 4,
			indices: solid(4, 4, 0), // red centre; dispose=previous restores canvas
		},
		{
			delayCs: 10,
			dispose: 1,
			left: 1,
			top: 1,
			fw: 2,
			fh: 2,
			indices: solid(2, 2, 1), // green patch; the centre was restored to white
		},
	],
});

// --- Run through Chrome ---------------------------------------------------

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
				typeof ImageDecoder === "function" &&
				typeof OffscreenCanvas === "function",
		))
	) {
		throw new Error("ImageDecoder unavailable (secure context required)");
	}

	const out = [];
	for (const c of cases) {
		const gif = buildGif(c);
		const gifBase64 = gif.toString("base64");
		const chromeFrames = await page.evaluate(
			async ({ b64, w, h, frameCount }) => {
				const bin = atob(b64);
				const bytes = new Uint8Array(bin.length);
				for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);
				const dec = new ImageDecoder({
					data: bytes,
					type: "image/gif",
					premultiplyAlpha: "none",
					colorSpaceConversion: "none",
				});
				await dec.tracks.ready;
				await dec.completed;
				const track = dec.tracks[dec.tracks.selectedIndex];
				const repCount = track.repetitionCount;
				if (track.frameCount !== frameCount)
					throw new Error(
						`frameCount mismatch: Chrome ${track.frameCount}, probe ${frameCount}`,
					);
				const frames = [];
				for (let i = 0; i < track.frameCount; i++) {
					const { image } = await dec.decode({ frameIndex: i });
					if (image.codedWidth !== w || image.codedHeight !== h)
						throw new Error(`frame ${i} size mismatch`);
					const size = image.allocationSize({ format: "RGBA" });
					const buf = new Uint8ClampedArray(size);
					await image.copyTo(buf, { format: "RGBA" });
					const durationUs = image.duration;
					image.close();
					frames.push({
						delayCs: Math.round(durationUs / 10000),
						chromeRgba: Array.from(buf.slice(0, w * h * 4)),
					});
				}
				return {
					repetitionCount:
						repCount === Number.POSITIVE_INFINITY ? "Infinity" : repCount,
					frames,
				};
			},
			{
				b64: gifBase64,
				w: c.width,
				h: c.height,
				frameCount: c.frames.length,
			},
		);
		if (chromeFrames.repetitionCount !== c.expectedRepetitionCount)
			throw new Error(
				`${c.id}: repetitionCount Chrome=${chromeFrames.repetitionCount}, expected ${c.expectedRepetitionCount}`,
			);
		const framesOut = [];
		for (let i = 0; i < c.frames.length; i++) {
			if (chromeFrames.frames[i].delayCs !== c.frames[i].delayCs)
				throw new Error(
					`${c.id} frame ${i}: delayCs Chrome=${chromeFrames.frames[i].delayCs}, encoded ${c.frames[i].delayCs}`,
				);
			framesOut.push({
				delayCs: c.frames[i].delayCs,
				dispose: c.frames[i].dispose,
				chromeRgba: chromeFrames.frames[i].chromeRgba,
			});
		}
		out.push({
			id: c.id,
			width: c.width,
			height: c.height,
			loopCount: c.loopCount, // -1 infinite / null none / finite >=1
			repetitionCount: c.expectedRepetitionCount,
			gifBase64,
			gifSha256: hash(gif),
			frames: framesOut,
			paletteRgba: PALETTE_RGBA,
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
					"GIF89a \u00a723 + NETSCAPE 2.0 application extension + Chrome 158 ImageDecoder (premultiplyAlpha=none)",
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
