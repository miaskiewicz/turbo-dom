// Guard: every per-URL baseline currently on disk must normalize to a
// canonical verdict. This is the backstop that catches schema drift the
// moment a new baseline lands with a non-canonical lane status, and it
// prevents the per-lane counter at release time from silently miscounting.

import test from "node:test";
import { strict as assert } from "node:assert";
import { readFileSync, readdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import {
  CANONICAL_VERDICTS,
  normalizeLaneVerdict,
} from "../harness/dom-wpt/verdict-schema.mjs";

const HERE = dirname(fileURLToPath(import.meta.url));
const BASELINES_DIR = join(HERE, "..", "harness", "dom-wpt");

function listBaselines() {
  return readdirSync(BASELINES_DIR)
    .filter((name) => name.endsWith(".baseline.json"))
    .map((name) => join(BASELINES_DIR, name));
}

// Every lane record that CARRIES a `status` field anywhere under
// `harness/dom-wpt/*.baseline.json` must normalize to a canonical verdict.
// Records that use the older `verdict` / `outcome` field naming are a
// different schema entirely (their own per-URL test owns their drift) and
// this sweep intentionally does not police them; ask normalizeLaneVerdict
// instead to decide what a canonical total is per lane for them.
test("verdict-schema-sweep :: every status-shaped lane normalizes to a canonical verdict", () => {
  const files = listBaselines();
  assert.ok(files.length > 0, "sweep found no baseline files");
  const failures = [];
  let checked = 0;
  for (const file of files) {
    const doc = JSON.parse(readFileSync(file, "utf8"));
    const lanes = doc.lanes ?? {};
    for (const [laneName, laneRecord] of Object.entries(lanes)) {
      if (!laneRecord || typeof laneRecord !== "object") continue;
      if (typeof laneRecord.status !== "string") continue;
      checked += 1;
      let normalized;
      try {
        normalized = normalizeLaneVerdict(laneRecord, {
          lane: laneName,
          slug: doc.slug ?? doc.url,
        });
      } catch (error) {
        failures.push(`${file.split("/").pop()} :: ${laneName} :: ${error.message}`);
        continue;
      }
      if (!CANONICAL_VERDICTS.has(normalized)) {
        failures.push(`${file.split("/").pop()} :: ${laneName} :: normalized to ${normalized}, not canonical`);
      }
    }
  }
  assert.ok(checked > 0, "sweep checked zero status-shaped records");
  assert.deepEqual(failures, [],
    `non-canonical lane statuses survived normalization:\n  ${failures.join("\n  ")}`);
});
