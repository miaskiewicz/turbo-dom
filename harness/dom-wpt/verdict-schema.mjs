// Canonical WPT per-lane verdict schema shared by every runner + consumer
// (per-url-runner.mjs, pending-baselines aggregators, drift classifiers,
// release-time per-lane counters).
//
// The six canonical verdicts a lane can carry after an execution is:
//
//   PASS          every subtest passed
//   FAIL          one or more subtests failed, none passed
//   PARTIAL       at least one subtest passed and at least one failed
//   UNSUPPORTED   the lane cannot genuinely execute this URL (pre-flight
//                 bail; DEFERRED / NOT_MEASURED / UNSUPPORTED_PENDING_HOST_CONTROL
//                 all normalize here)
//   TIMEOUT       the lane never reached completion
//   HARNESS_ERROR a non-subtest failure (eval error, zero-subtest crash,
//                 testharness ERROR completion)
//
// Any other string the per-lane counter sees is a schema violation.
// This module is the one place that decides whether a lane record is
// canonical and, when a legacy record isn't, how to derive its canonical
// verdict without re-running.

export const CANONICAL_VERDICTS = Object.freeze(new Set([
  "PASS",
  "FAIL",
  "PARTIAL",
  "UNSUPPORTED",
  "TIMEOUT",
  "HARNESS_ERROR",
]));

// Legacy lane-record `status` values that are not verdicts themselves but
// still name a well-defined outcome. The normalizer collapses them:
//   NOT_MEASURED / DEFERRED / UNSUPPORTED_PENDING_HOST_CONTROL -> UNSUPPORTED
// (the lane has no reviewed runner yet; drift classifier treats them the
// same as UNSUPPORTED).
const UNSUPPORTED_ALIASES = Object.freeze(new Set([
  "NOT_MEASURED",
  "DEFERRED",
  "UNSUPPORTED_PENDING_HOST_CONTROL",
]));

// schema:1 batch-04 lanes emit `status: "OK"` as a "harness ran to
// completion" marker; the true verdict is encoded in `summary` row counts.
const HARNESS_COMPLETION_MARKER = "OK";

export function isCanonicalVerdict(verdict) {
  return typeof verdict === "string" && CANONICAL_VERDICTS.has(verdict);
}

export function assertCanonicalVerdict(verdict, context = {}) {
  if (typeof verdict !== "string" || verdict.length === 0) {
    const where = formatContext(context);
    throw new Error(`verdict-schema: missing verdict${where}; expected one of ${listCanonical()}`);
  }
  if (!CANONICAL_VERDICTS.has(verdict)) {
    const where = formatContext(context);
    throw new Error(`verdict-schema: non-canonical verdict ${JSON.stringify(verdict)}${where}; expected one of ${listCanonical()}`);
  }
  return verdict;
}

// Map a schema:1 summary object to the canonical verdict. Every branch is
// tested in verdict-schema.test.mjs.
export function deriveVerdictFromSummary(summary) {
  if (summary === null || typeof summary !== "object") {
    throw new Error("verdict-schema: deriveVerdictFromSummary needs a summary object");
  }
  const pass = toCount(summary.pass);
  const fail = toCount(summary.fail);
  const timeout = toCount(summary.timeout);
  if (pass === 0 && fail === 0 && timeout === 0) {
    return "HARNESS_ERROR";
  }
  if (fail > 0 && pass > 0) {
    return "PARTIAL";
  }
  if (fail > 0) {
    return "FAIL";
  }
  if (timeout > 0 && pass === 0) {
    return "TIMEOUT";
  }
  if (timeout > 0) {
    return "PARTIAL";
  }
  return "PASS";
}

// Normalize any lane record from any current baseline schema to a canonical
// verdict. Consumers that count verdicts across baselines (pending-baselines
// producers, drift classifiers, the release-time per-lane totaliser) call
// this; it never returns a non-canonical string and throws when a record
// cannot be normalized.
export function normalizeLaneVerdict(laneRecord, context = {}) {
  if (laneRecord === null || typeof laneRecord !== "object") {
    const where = formatContext(context);
    throw new Error(`verdict-schema: lane record is not an object${where}`);
  }
  const raw = laneRecord.status;
  if (typeof raw !== "string" || raw.length === 0) {
    const where = formatContext(context);
    throw new Error(`verdict-schema: lane record has no status${where}`);
  }
  if (CANONICAL_VERDICTS.has(raw)) {
    return raw;
  }
  if (UNSUPPORTED_ALIASES.has(raw)) {
    return "UNSUPPORTED";
  }
  if (raw === HARNESS_COMPLETION_MARKER) {
    if (!laneRecord.summary) {
      const where = formatContext(context);
      throw new Error(`verdict-schema: OK lane record has no summary${where}; cannot derive canonical verdict`);
    }
    return deriveVerdictFromSummary(laneRecord.summary);
  }
  const where = formatContext(context);
  throw new Error(`verdict-schema: unknown lane status ${JSON.stringify(raw)}${where}; expected canonical verdict or a legacy alias`);
}

function toCount(value) {
  if (typeof value !== "number" || !Number.isFinite(value) || value < 0) {
    return 0;
  }
  return Math.floor(value);
}

function listCanonical() {
  return Array.from(CANONICAL_VERDICTS).join(" | ");
}

function formatContext(context) {
  if (!context || typeof context !== "object") return "";
  const parts = [];
  if (context.slug) parts.push(`slug=${context.slug}`);
  if (context.lane) parts.push(`lane=${context.lane}`);
  if (context.url) parts.push(`url=${context.url}`);
  if (parts.length === 0) return "";
  return ` (${parts.join(", ")})`;
}
