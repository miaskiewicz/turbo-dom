// TDD coverage for harness/dom-wpt/verdict-schema.mjs — the canonical
// WPT per-lane verdict enum + normalizer that every per-lane counter now
// routes through so a non-canonical string from a legacy adapter or a
// future schema drift fails loudly instead of being silently counted as
// something it isn't.

import test from "node:test";
import { strict as assert } from "node:assert";
import {
  CANONICAL_VERDICTS,
  assertCanonicalVerdict,
  deriveVerdictFromSummary,
  isCanonicalVerdict,
  normalizeLaneVerdict,
} from "../harness/dom-wpt/verdict-schema.mjs";

const CANONICAL = ["PASS", "FAIL", "PARTIAL", "UNSUPPORTED", "TIMEOUT", "HARNESS_ERROR"];

test("verdict-schema :: CANONICAL_VERDICTS is a frozen six-way set", () => {
  assert.equal(CANONICAL_VERDICTS.size, 6);
  for (const v of CANONICAL) assert.ok(CANONICAL_VERDICTS.has(v), `${v} is canonical`);
  assert.ok(Object.isFrozen(CANONICAL_VERDICTS), "set is frozen");
});

test("verdict-schema :: isCanonicalVerdict accepts every canonical verdict", () => {
  for (const v of CANONICAL) assert.equal(isCanonicalVerdict(v), true, v);
});

test("verdict-schema :: isCanonicalVerdict rejects non-canonical strings", () => {
  for (const v of ["OK", "NOT_MEASURED", "DEFERRED", "pass", "", "INCOMPLETE"]) {
    assert.equal(isCanonicalVerdict(v), false, JSON.stringify(v));
  }
});

test("verdict-schema :: isCanonicalVerdict rejects non-string input", () => {
  for (const v of [null, undefined, 0, 1, {}, [], true]) {
    assert.equal(isCanonicalVerdict(v), false, String(v));
  }
});

test("verdict-schema :: assertCanonicalVerdict returns the verdict on canonical input", () => {
  for (const v of CANONICAL) assert.equal(assertCanonicalVerdict(v), v);
});

test("verdict-schema :: assertCanonicalVerdict throws on an unknown string", () => {
  assert.throws(
    () => assertCanonicalVerdict("OK", { slug: "sample", lane: "npm/native/spec" }),
    /non-canonical verdict "OK".*slug=sample.*lane=npm\/native\/spec/,
  );
});

test("verdict-schema :: assertCanonicalVerdict throws on empty string", () => {
  assert.throws(() => assertCanonicalVerdict(""), /missing verdict/);
});

test("verdict-schema :: assertCanonicalVerdict throws on a non-string", () => {
  assert.throws(() => assertCanonicalVerdict(null), /missing verdict/);
  assert.throws(() => assertCanonicalVerdict(undefined), /missing verdict/);
  assert.throws(() => assertCanonicalVerdict(42), /missing verdict/);
});

test("verdict-schema :: assertCanonicalVerdict context is optional", () => {
  assert.throws(() => assertCanonicalVerdict("OK"), /non-canonical verdict "OK"; expected/);
  assert.throws(
    () => assertCanonicalVerdict("OK", { url: "/dom/x.html" }),
    /url=\/dom\/x\.html/,
  );
});

test("verdict-schema :: assertCanonicalVerdict handles null / non-object context without pretty-printing it", () => {
  // The internal formatContext helper tolerates a null or scalar context —
  // the message still names the schema, just without the lane/slug tail.
  assert.throws(() => assertCanonicalVerdict("OK", null), /non-canonical verdict "OK"; expected/);
  assert.throws(() => assertCanonicalVerdict("OK", "context-string"), /non-canonical verdict "OK"; expected/);
  assert.throws(() => assertCanonicalVerdict("", null), /missing verdict; expected/);
});

test("verdict-schema :: deriveVerdictFromSummary — zero counts => HARNESS_ERROR", () => {
  assert.equal(deriveVerdictFromSummary({ pass: 0, fail: 0, timeout: 0 }), "HARNESS_ERROR");
});

test("verdict-schema :: deriveVerdictFromSummary — fail with pass => PARTIAL", () => {
  assert.equal(deriveVerdictFromSummary({ pass: 5, fail: 1, timeout: 0 }), "PARTIAL");
});

test("verdict-schema :: deriveVerdictFromSummary — fail without pass => FAIL", () => {
  assert.equal(deriveVerdictFromSummary({ pass: 0, fail: 4, timeout: 0 }), "FAIL");
});

test("verdict-schema :: deriveVerdictFromSummary — timeout-only => TIMEOUT", () => {
  assert.equal(deriveVerdictFromSummary({ pass: 0, fail: 0, timeout: 2 }), "TIMEOUT");
});

test("verdict-schema :: deriveVerdictFromSummary — timeout with pass => PARTIAL", () => {
  assert.equal(deriveVerdictFromSummary({ pass: 3, fail: 0, timeout: 1 }), "PARTIAL");
});

test("verdict-schema :: deriveVerdictFromSummary — pass-only => PASS", () => {
  assert.equal(deriveVerdictFromSummary({ pass: 7, fail: 0, timeout: 0 }), "PASS");
});

test("verdict-schema :: deriveVerdictFromSummary — invalid counts collapse to 0", () => {
  // negative / NaN / non-number counts are treated as zero (defensive —
  // keeps the derivation honest when a schema:1 summary ships garbage).
  assert.equal(deriveVerdictFromSummary({ pass: -1, fail: Number.NaN, timeout: "x" }), "HARNESS_ERROR");
  assert.equal(deriveVerdictFromSummary({ pass: 2.9, fail: 0, timeout: 0 }), "PASS"); // floor
});

test("verdict-schema :: deriveVerdictFromSummary throws on null/non-object", () => {
  assert.throws(() => deriveVerdictFromSummary(null), /needs a summary object/);
  assert.throws(() => deriveVerdictFromSummary("summary"), /needs a summary object/);
  assert.throws(() => deriveVerdictFromSummary(undefined), /needs a summary object/);
});

test("verdict-schema :: normalizeLaneVerdict passes a canonical status through", () => {
  for (const v of CANONICAL) assert.equal(normalizeLaneVerdict({ status: v }), v);
});

test("verdict-schema :: normalizeLaneVerdict collapses NOT_MEASURED/DEFERRED/pending => UNSUPPORTED", () => {
  for (const alias of ["NOT_MEASURED", "DEFERRED", "UNSUPPORTED_PENDING_HOST_CONTROL"]) {
    assert.equal(normalizeLaneVerdict({ status: alias }), "UNSUPPORTED", alias);
  }
});

test("verdict-schema :: normalizeLaneVerdict derives schema:1 OK from summary", () => {
  assert.equal(
    normalizeLaneVerdict({
      status: "OK",
      summary: { pass: 5, fail: 1, timeout: 0 },
    }),
    "PARTIAL",
  );
  assert.equal(
    normalizeLaneVerdict({
      status: "OK",
      summary: { pass: 6, fail: 0, timeout: 0 },
    }),
    "PASS",
  );
  assert.equal(
    normalizeLaneVerdict({
      status: "OK",
      summary: { pass: 0, fail: 6, timeout: 0 },
    }),
    "FAIL",
  );
});

test("verdict-schema :: normalizeLaneVerdict throws when schema:1 OK has no summary", () => {
  assert.throws(
    () => normalizeLaneVerdict({ status: "OK" }, { lane: "npm-native-spec", slug: "x" }),
    /OK lane record has no summary.*slug=x, lane=npm-native-spec/,
  );
});

test("verdict-schema :: normalizeLaneVerdict throws on a null / non-object record", () => {
  assert.throws(() => normalizeLaneVerdict(null), /not an object/);
  assert.throws(() => normalizeLaneVerdict("FAIL"), /not an object/);
});

test("verdict-schema :: normalizeLaneVerdict throws on a missing status", () => {
  assert.throws(() => normalizeLaneVerdict({}), /no status/);
  assert.throws(() => normalizeLaneVerdict({ status: "" }), /no status/);
  assert.throws(() => normalizeLaneVerdict({ status: 42 }), /no status/);
});

test("verdict-schema :: normalizeLaneVerdict throws on an unknown status", () => {
  assert.throws(
    () => normalizeLaneVerdict({ status: "FUTURE_VERDICT" }, { lane: "x" }),
    /unknown lane status "FUTURE_VERDICT".*lane=x/,
  );
});
