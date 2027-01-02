import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { parseArgs } from "node:util";

const { values } = parseArgs({
	options: { chrome: { type: "string" }, out: { type: "string" } },
});
if (!values.chrome || !values.out || !process.env.PLAYWRIGHT_CORE)
	throw new Error("Pass --chrome, --out, and PLAYWRIGHT_CORE");
const hash = (data) => createHash("sha256").update(data).digest("hex");
const executableSha256 = hash(readFileSync(values.chrome));
if (
	executableSha256 !==
	"61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
)
	throw new Error("Chrome pin mismatch");
const { chromium } = createRequire(import.meta.url)(
	process.env.PLAYWRIGHT_CORE,
);
const browser = await chromium.launch({
	executablePath: values.chrome,
	headless: true,
});
// ImageBitmap postMessage transfer matrix. Covers same-realm MessageChannel
// transfer (the source is detached after transfer and reads width 0), transfer
// via a window.postMessage across a same-origin iframe (cross-realm), the
// DataCloneError paths (closed bitmap, duplicate in transfer list, bitmap
// without transfer list) and transfer of a cropped bitmap slice. Each case
// resolves to a compact JSON record the Rust integration test asserts.
try {
	if (browser.version() !== "158.0.8127.88")
		throw new Error("Chrome version mismatch");
	const page = await browser.newPage({
		viewport: { width: 240, height: 160 },
		deviceScaleFactor: 1,
	});
	const cases = await page.evaluate(async () => {
		const makeBitmap = async (w, h, r, g, b, a) => {
			const canvas = document.createElement("canvas");
			canvas.width = w;
			canvas.height = h;
			const ctx = canvas.getContext("2d");
			ctx.fillStyle = `rgba(${r}, ${g}, ${b}, ${a / 255})`;
			ctx.fillRect(0, 0, w, h);
			return await createImageBitmap(canvas);
		};
		const sameRealm = async () => {
			const bmp = await makeBitmap(4, 3, 10, 200, 30, 255);
			const channel = new MessageChannel();
			const received = new Promise((resolve) => {
				channel.port1.onmessage = (e) =>
					resolve({ w: e.data.w, h: e.data.h, data: e.data.b });
			});
			channel.port2.postMessage({ w: bmp.width, h: bmp.height, b: bmp }, [bmp]);
			const r = await received;
			return {
				receivedWidth: r.w,
				receivedHeight: r.h,
				destinationWidth: r.data.width,
				destinationHeight: r.data.height,
				sourceWidthAfter: bmp.width,
				sourceHeightAfter: bmp.height,
			};
		};
		const crossRealm = async () => {
			const bmp = await makeBitmap(3, 2, 70, 80, 90, 255);
			const frame = document.createElement("iframe");
			frame.srcdoc = `<script>window.addEventListener('message', (e) => parent.postMessage({ w: e.data.width, h: e.data.height, type: typeof e.data }, '*'));</script>`;
			document.body.appendChild(frame);
			await new Promise((resolve) => (frame.onload = resolve));
			const sent = new Promise((resolve) => {
				window.addEventListener(
					"message",
					(e) => {
						if (e.source === frame.contentWindow) resolve(e.data);
					},
					{ once: true },
				);
			});
			frame.contentWindow.postMessage(bmp, "*", [bmp]);
			const data = await sent;
			return {
				destinationWidth: data.w,
				destinationHeight: data.h,
				destinationType: data.type,
				sourceWidthAfter: bmp.width,
				sourceHeightAfter: bmp.height,
			};
		};
		const closedBitmap = async () => {
			const bmp = await makeBitmap(2, 2, 1, 2, 3, 255);
			bmp.close();
			const channel = new MessageChannel();
			let name;
			try {
				channel.port2.postMessage(bmp, [bmp]);
			} catch (e) {
				name = e.name;
			}
			return {
				error: name,
				sourceWidth: bmp.width,
				sourceHeight: bmp.height,
			};
		};
		const duplicateInList = async () => {
			const bmp = await makeBitmap(2, 2, 1, 2, 3, 255);
			const channel = new MessageChannel();
			let name;
			try {
				channel.port2.postMessage(bmp, [bmp, bmp]);
			} catch (e) {
				name = e.name;
			}
			return {
				error: name,
				sourceWidth: bmp.width,
				sourceHeight: bmp.height,
			};
		};
		const noTransferList = async () => {
			const bmp = await makeBitmap(2, 2, 1, 2, 3, 255);
			const channel = new MessageChannel();
			let name;
			try {
				channel.port2.postMessage(bmp);
			} catch (e) {
				name = e.name;
			}
			return {
				error: name,
				sourceWidth: bmp.width,
				sourceHeight: bmp.height,
			};
		};
		const transferSlice = async () => {
			const source = await makeBitmap(8, 8, 50, 60, 70, 255);
			const slice = await createImageBitmap(source, 2, 2, 4, 4);
			const channel = new MessageChannel();
			const received = new Promise((resolve) => {
				channel.port1.onmessage = (e) =>
					resolve({ w: e.data.width, h: e.data.height });
			});
			channel.port2.postMessage(slice, [slice]);
			const r = await received;
			return {
				destinationWidth: r.w,
				destinationHeight: r.h,
				sourceWidthAfter: slice.width,
				sourceHeightAfter: slice.height,
				originalWidth: source.width,
				originalHeight: source.height,
			};
		};
		const transferDetachesSource = async () => {
			const bmp = await makeBitmap(5, 4, 100, 110, 120, 255);
			const channel = new MessageChannel();
			const received = new Promise((resolve) => {
				channel.port1.onmessage = (e) =>
					resolve({ w: e.data.width, h: e.data.height });
			});
			channel.port2.postMessage(bmp, [bmp]);
			const r = await received;
			let reuseName;
			try {
				const second = new MessageChannel();
				second.port2.postMessage(bmp, [bmp]);
			} catch (e) {
				reuseName = e.name;
			}
			return {
				destinationWidth: r.w,
				destinationHeight: r.h,
				sourceWidthAfter: bmp.width,
				sourceHeightAfter: bmp.height,
				reuseError: reuseName,
			};
		};
		const transferThenDraw = async () => {
			const canvas = document.createElement("canvas");
			canvas.width = 2;
			canvas.height = 2;
			const ctx = canvas.getContext("2d");
			ctx.fillStyle = "rgba(10, 20, 30, 1)";
			ctx.fillRect(0, 0, 2, 2);
			const bmp = await createImageBitmap(canvas);
			const channel = new MessageChannel();
			const received = new Promise((resolve) => {
				channel.port1.onmessage = (e) => {
					const dest = document.createElement("canvas");
					dest.width = e.data.width;
					dest.height = e.data.height;
					const dctx = dest.getContext("2d");
					dctx.drawImage(e.data, 0, 0);
					resolve(Array.from(dctx.getImageData(0, 0, 2, 2).data));
				};
			});
			channel.port2.postMessage(bmp, [bmp]);
			const pixels = await received;
			return {
				destinationPixels: pixels,
				sourceWidthAfter: bmp.width,
			};
		};
		return {
			sameRealm: await sameRealm(),
			crossRealm: await crossRealm(),
			closedBitmap: await closedBitmap(),
			duplicateInList: await duplicateInList(),
			noTransferList: await noTransferList(),
			transferSlice: await transferSlice(),
			transferDetachesSource: await transferDetachesSource(),
			transferThenDraw: await transferThenDraw(),
		};
	});
	writeFileSync(
		values.out,
		`${JSON.stringify(
			{
				browser: browser.version(),
				executableSha256,
				probeSha256: hash(readFileSync(new URL(import.meta.url))),
				cases,
			},
			null,
			2,
		)}\n`,
		{ flag: "wx" },
	);
} finally {
	await browser.close();
}
