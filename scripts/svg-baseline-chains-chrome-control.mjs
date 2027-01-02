// Capture Chrome 158's resolved `baseline-shift` and `dominant-baseline`
// chain for nested `<tspan>` elements (turbo-dom#667). Each case names an
// SVG markup fragment and the control reports, for every tspan element in
// its own DOM order:
//
//   1. the element's own `getComputedStyle(el).baselineShift` and
//      `dominantBaseline` (Chrome's parse of the authored or inherited
//      value — CSS itself does not walk tspan ancestors for these);
//   2. the element's computed `fontSize` (used to normalize percentages
//      and the `super`/`sub` keyword shifts into px);
//   3. the chain-resolved `dominantBaseline`: starting from the element,
//      walk its tspan ancestors until the first non-`auto` value and
//      default to `alphabetic` at the text root (SVG 2 §10.9.2);
//   4. the chain-resolved cumulative baseline shift, in px, summed over
//      the element and every tspan ancestor as:
//        `super`         →   +0.5 · fontSize(level)
//        `sub`           →   -0.5 · fontSize(level)
//        `<length>` (px) →    the px length verbatim
//        `<percentage>`  →    (ratio) · fontSize(level)
//        `baseline` / `0px` / `0` → 0
//
// Chrome exposes (1) and (2) directly; (3) and (4) are computed by this
// probe in-page from those primary readings. The Rust accessor
// `LayoutSnapshot::svg_baseline_shift` reproduces the same resolution on
// the live styled forest and the test checks all four fields byte-exact.
//
// Usage: CHROME_EXECUTABLE=… PLAYWRIGHT_CORE=… \
//   scripts/agent/record-chrome-control.sh svg-baseline-chains <out.json>
import { writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { parseArgs } from "node:util";

const { values } = parseArgs({
	options: { chrome: { type: "string" }, out: { type: "string" } },
});
if (!values.chrome || !values.out || !process.env.PLAYWRIGHT_CORE)
	throw new Error("--chrome, --out and PLAYWRIGHT_CORE are required");

const require = createRequire(import.meta.url);
const { chromium } = require(process.env.PLAYWRIGHT_CORE);

const CASES = [
	{
		name: "single-tspan-sub",
		svg: '<text data-id="t" font-size="20"><tspan data-id="a" baseline-shift="sub">hi</tspan></text>',
	},
	{
		name: "single-tspan-super",
		svg: '<text data-id="t" font-size="20"><tspan data-id="a" baseline-shift="super">hi</tspan></text>',
	},
	{
		name: "single-tspan-length-px",
		svg: '<text data-id="t" font-size="20"><tspan data-id="a" baseline-shift="5px">hi</tspan></text>',
	},
	{
		name: "single-tspan-percentage",
		svg: '<text data-id="t" font-size="20"><tspan data-id="a" baseline-shift="50%">hi</tspan></text>',
	},
	{
		name: "nested-tspan-super-then-sub",
		svg: '<text data-id="t" font-size="20"><tspan data-id="a" baseline-shift="super"><tspan data-id="b" baseline-shift="sub">hi</tspan></tspan></text>',
	},
	{
		name: "nested-tspan-sub-then-super",
		svg: '<text data-id="t" font-size="20"><tspan data-id="a" baseline-shift="sub"><tspan data-id="b" baseline-shift="super">hi</tspan></tspan></text>',
	},
	{
		name: "dominant-baseline-inherit-across-tspans",
		svg: '<text data-id="t" font-size="20"><tspan data-id="a" dominant-baseline="hanging"><tspan data-id="b">hi</tspan></tspan></text>',
	},
	{
		name: "dominant-baseline-middle-inherit",
		svg: '<text data-id="t" font-size="20" dominant-baseline="middle"><tspan data-id="a"><tspan data-id="b">hi</tspan></tspan></text>',
	},
	{
		name: "dominant-baseline-override-deepest",
		svg: '<text data-id="t" font-size="20"><tspan data-id="a" dominant-baseline="ideographic"><tspan data-id="b" dominant-baseline="mathematical">hi</tspan></tspan></text>',
	},
	{
		name: "mixed-length-and-keyword",
		svg: '<text data-id="t" font-size="24"><tspan data-id="a" baseline-shift="4px"><tspan data-id="b" baseline-shift="super">hi</tspan></tspan></text>',
	},
	{
		name: "three-level-chain",
		svg: '<text data-id="t" font-size="20"><tspan data-id="a" baseline-shift="2px" dominant-baseline="central"><tspan data-id="b" baseline-shift="25%"><tspan data-id="c" baseline-shift="super">x</tspan></tspan></tspan></text>',
	},
	{
		name: "text-top-and-bottom",
		svg: '<text data-id="t" font-size="20"><tspan data-id="a" dominant-baseline="text-top" baseline-shift="sub"><tspan data-id="b" dominant-baseline="text-bottom" baseline-shift="10px">hi</tspan></tspan></text>',
	},
];

const browser = await chromium.launch({
	executablePath: values.chrome,
	headless: true,
	args: ["--use-mock-keychain", "--password-store=basic"],
});
try {
	const page = await browser.newPage();
	await page.setContent(
		'<!doctype html><svg xmlns="http://www.w3.org/2000/svg" id="root" width="500" height="200"></svg>',
	);
	const results = await page.evaluate((cases) => {
		const root = document.getElementById("root");
		const parseShiftPx = (shift, fontSizePx) => {
			if (shift === "sub") return -0.5 * fontSizePx;
			if (shift === "super") return 0.5 * fontSizePx;
			if (shift === "baseline" || shift === "0" || shift === "0px") return 0;
			if (shift.endsWith("px")) return Number.parseFloat(shift);
			if (shift.endsWith("%"))
				return (Number.parseFloat(shift) / 100) * fontSizePx;
			return 0;
		};
		const resolveDominant = (el) => {
			let cur = el;
			while (cur && cur.tagName && cur.tagName.toLowerCase() === "tspan") {
				const value = getComputedStyle(cur).dominantBaseline;
				if (value && value !== "auto") return value;
				cur = cur.parentElement;
			}
			// Hit the <text> root (or a non-tspan ancestor); read its value too.
			if (cur) {
				const value = getComputedStyle(cur).dominantBaseline;
				if (value && value !== "auto") return value;
			}
			return "alphabetic";
		};
		const chainShiftPx = (el) => {
			let total = 0;
			let cur = el;
			while (cur && cur.tagName && cur.tagName.toLowerCase() === "tspan") {
				const cs = getComputedStyle(cur);
				const sz = Number.parseFloat(cs.fontSize);
				total += parseShiftPx(cs.baselineShift, sz);
				cur = cur.parentElement;
			}
			return total;
		};
		const out = [];
		for (const spec of cases) {
			while (root.firstChild) root.removeChild(root.firstChild);
			root.insertAdjacentHTML("beforeend", spec.svg);
			const tspans = root.querySelectorAll("tspan");
			const entries = [];
			for (const el of tspans) {
				const cs = getComputedStyle(el);
				entries.push({
					id: el.getAttribute("data-id"),
					baselineShift: cs.baselineShift,
					dominantBaseline: cs.dominantBaseline,
					fontSize: Number.parseFloat(cs.fontSize),
					resolvedDominantBaseline: resolveDominant(el),
					resolvedShiftPx: chainShiftPx(el),
				});
			}
			out.push({ name: spec.name, svg: spec.svg, entries });
		}
		return out;
	}, CASES);
	writeFileSync(
		values.out,
		`${JSON.stringify(
			{
				about:
					"Chrome 158 `baseline-shift` / `dominant-baseline` chain-resolution controls for turbo-dom#667. Each tspan entry carries Chrome's own computed values plus the JS-computed chain resolution turbo-dom-layout's `svg_baseline_shift` accessor must reproduce.",
				browser: browser.version(),
				generatedBy: "scripts/svg-baseline-chains-chrome-control.mjs",
				capturedAt: new Date().toISOString().slice(0, 10),
				cases: results,
			},
			null,
			2,
		)}\n`,
	);
} finally {
	await browser.close();
}
