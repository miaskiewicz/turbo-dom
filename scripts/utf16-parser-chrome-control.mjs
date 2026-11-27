// Run the browser-env's existing UTF-16/DOMParser probe in the selected Chrome.
import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";

const repo = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const { values } = parseArgs({ options: { chrome: { type: "string" }, out: { type: "string" } } });
if (!values.chrome || !values.out) throw Error("Pass --chrome and --out");
const probePath = resolve(repo, "crates/turbo-dom-browser-env/src/utf16_parser_probe.js");
const source = readFileSync(probePath, "utf8");
const require = createRequire(import.meta.url);
const playwrightCore = process.env.PLAYWRIGHT_CORE || resolve(repo, "node_modules/playwright-core");
const { chromium } = require(playwrightCore);
const browser = await chromium.launch({
  executablePath: values.chrome,
  headless: true,
  args: ["--use-mock-keychain", "--password-store=basic"],
});
try {
  const page = await browser.newPage();
  const result = await page.evaluate(source);
  const control = {
    generator: "scripts/utf16-parser-chrome-control.mjs",
    chrome: browser.version(),
    probe: "crates/turbo-dom-browser-env/src/utf16_parser_probe.js",
    probe_sha256: createHash("sha256").update(source).digest("hex"),
    playwright_core: require(resolve(playwrightCore, "package.json")).version,
    result,
  };
  writeFileSync(values.out, `${JSON.stringify(control, null, 2)}\n`);
  console.log(`Chrome ${browser.version()}: UTF-16 DOMParser probe -> ${values.out}`);
} finally {
  await browser.close();
}
