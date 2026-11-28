// Independent Chrome Stable control for native Date/Intl timezone overrides (#501).
// Usage: PLAYWRIGHT_CORE=/path/to/playwright-core node scripts/timezone-chrome-control.mjs
//   --chrome /path/to/reviewed/Chrome --out /path/to/new-versioned-control.json
import { writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { join, resolve } from "node:path";
import { parseArgs } from "node:util";

const { values } = parseArgs({ options: { chrome: { type: "string" }, out: { type: "string" } } });
if (!values.chrome || !values.out) throw Error("Pass reviewed --chrome and new --out paths");
const playwrightCore = process.env.PLAYWRIGHT_CORE;
if (!playwrightCore) throw Error("Set PLAYWRIGHT_CORE to a pinned installed package");
const require = createRequire(import.meta.url);
const { chromium } = require(playwrightCore);
const playwrightVersion = require(join(playwrightCore, "package.json")).version;
const hostOffsetBefore = new Date("2026-01-01T00:00:00Z").getTimezoneOffset();
const browser = await chromium.launch({
  executablePath: values.chrome,
  headless: true,
  args: ["--use-mock-keychain", "--password-store=basic"],
});
try {
  const version = browser.version();
  if (!version.startsWith("158.0.8127.")) throw Error(`Expected reviewed Chrome 158, got ${version}`);
  const zones = ["Pacific/Auckland", "America/Los_Angeles"];
  const instants = ["2026-01-01T00:00:00Z", "2026-07-01T00:00:00Z"];
  const contexts = await Promise.all(zones.map((timezoneId) => browser.newContext({ timezoneId })));
  try {
    const pages = await Promise.all(contexts.map((context) => context.newPage()));
    const results = await Promise.all(pages.map((page, index) => page.evaluate(({ zone, instants }) => ({
      zone,
      resolved: new Intl.DateTimeFormat().resolvedOptions().timeZone,
      instants: instants.map((instant) => {
        const date = new Date(instant);
        const changed = new Date(instant);
        changed.setHours(0);
        return {
          instant,
          hours: date.getHours(),
          offset: date.getTimezoneOffset(),
          string: date.toString(),
          parsedLocalIso: new Date(Date.parse(instant.slice(0, 19))).toISOString(),
          setHoursZeroIso: changed.toISOString(),
          defaultFormat: new Intl.DateTimeFormat("en-US", { hour: "numeric", timeZoneName: "short" }).format(date),
          explicitUtc: new Intl.DateTimeFormat("en-US", { hour: "numeric", timeZone: "UTC" }).format(date),
        };
      }),
    }), { zone: zones[index], instants })));
    let invalidZoneRejected = false;
    try {
      const invalid = await browser.newContext({ timezoneId: "Invalid/DefinitelyNotAZone" });
      try {
        const page = await invalid.newPage();
        await page.evaluate(() => new Intl.DateTimeFormat().resolvedOptions().timeZone);
      } finally {
        await invalid.close();
      }
    } catch (error) {
      if (!String(error.message).includes("Invalid timezone ID: Invalid/DefinitelyNotAZone")) throw error;
      invalidZoneRejected = true;
    }
    const hostOffsetAfter = new Date("2026-01-01T00:00:00Z").getTimezoneOffset();
    if (hostOffsetBefore !== hostOffsetAfter) throw Error("Oracle changed host timezone");
    writeFileSync(resolve(values.out), `${JSON.stringify({
      generator: "scripts/timezone-chrome-control.mjs", chrome: version,
      playwright_core: playwrightVersion, zones: results, invalidZoneRejected,
      hostOffsetBefore, hostOffsetAfter,
    }, null, 2)}\n`);
    console.log(`Chrome ${version}: ${zones.length} concurrent zones -> ${values.out}`);
  } finally {
    await Promise.all(contexts.map((context) => context.close()));
  }
} finally {
  await browser.close();
}
