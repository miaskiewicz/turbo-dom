// Verify saved observations offline. No package install, build or browser needed.
import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {readFileSync} from 'node:fs';
import {gunzipSync} from 'node:zlib';

const source = '6d5ab1f1fe56132f52de94fc039cb0deda6622e2';
const revision = 'e4262470e942d456c363f674c6b5eec749845aca';
const sha = bytes => createHash('sha256').update(bytes).digest('hex');
const read = name => readFileSync(new URL(name, import.meta.url));
const manifest = JSON.parse(read('manifest.json'));
const compressed = read('packet.json.gz');
assert.equal(sha(compressed), '15dce7fdef65e7705305467f7fa91a23d07e3fdcb26bde0848ea2a24dca9afb7');
assert.equal(sha(compressed), manifest.compressedSha256);
assert.equal(compressed.length, manifest.compressedBytes);
const bytes = gunzipSync(compressed);
assert.equal(sha(bytes), manifest.uncompressedSha256);
assert.equal(bytes.length, manifest.uncompressedBytes);
const packet = JSON.parse(bytes);
assert.equal(packet.testedSourceCommit, source);
assert.equal(manifest.testedSourceCommit, source);
const files = new Map();
for (const {path, text, bytes, sha256} of packet.files) {
  assert.ok(!files.has(path), path);
  assert.equal(Buffer.byteLength(text), bytes, path);
  assert.equal(sha(text), sha256, path);
  files.set(path, text);
}
assert.deepEqual(packet.files.map(({path, sha256, bytes}) => ({path, sha256, bytes})), manifest.files);
const json = name => JSON.parse(files.get(name));
const summary = json('comparisons/summary.json');
const resources = json('matrix/wpt-resources.json');
const frozen = json('matrix/frozen-selection.json');
const added = json('matrix/next50-selection.json');
const pairs = list => new Set(list.variants.map(row => JSON.stringify([row.source, row.url])).sort());
const expected = pairs(frozen);
const extra = pairs(added);
assert.equal(expected.size, 451);
assert.equal(extra.size, 50);
assert.equal(frozen.wptRevision, revision);
assert.equal(sha(JSON.stringify([...expected].map(pair => JSON.parse(pair)))), frozen.selectionSha256);
assert.equal(Object.keys(resources).length, 588);
assert.equal(summary.buildIdentity.sourceCommit, source);
const result = json('tools/result.json');
assert.equal(result.testedSourceCommit, source);
assert.equal(result.observedRunAccepted, true);
assert.equal(result.sourceClosureUnchanged, true);
for (const [path, digest] of Object.entries(result.receipts)) {
  const key = files.has(path) ? path : 'tools/' + path;
  assert.ok(files.has(key), key);
  assert.equal(sha(files.get(key)), digest, key);
}
assert.equal(files.get('tools/source-before-manifest.json'), files.get('tools/source-after-manifest.json'));
for (const phase of ['before', 'after']) {
  const saved = json('tools/source-' + phase + '.json');
  const groups = json('tools/source-' + phase + '-manifest.json');
  const compressedManifest = Buffer.from(files.get('tools/' + saved.manifest + '.base64'), 'base64');
  assert.equal(saved.source, source);
  assert.equal(saved.tree, result.testedSourceTree);
  assert.equal(sha(compressedManifest), saved.manifestSha256);
  assert.equal(gunzipSync(compressedManifest).toString(), files.get('tools/source-' + phase + '-manifest.json'));
  for (const [name, group] of Object.entries(groups)) {
    assert.equal(Object.keys(group).length, saved.groups[name].fileCount, name);
    assert.equal(sha(JSON.stringify(group)), saved.groups[name].sha256, name);
  }
  if (phase === 'after') {
    assert.equal(saved.unchanged, true);
    for (const paths of Object.values(saved.mismatches)) assert.deepEqual(paths, []);
  }
}
const tracked = json('tools/source-before-manifest.json').tracked;
const fixture = read('strict-fixture.json');
assert.equal(sha(fixture), summary.strictManifest.sha256);
assert.equal(sha(fixture), tracked['harness/dom-wpt/strict-expected-failures.json']);
const strict = JSON.parse(fixture);
assert.equal(strict.revision, revision);
for (const [path, hash] of Object.entries(strict.evidence)) assert.equal(tracked[path], hash, path);
const errorKey = (variant, name, status, messageHash) => JSON.stringify([variant, name, status, messageHash]);
const reviewed = strict.variants.flatMap(row => row.entries.map(entry =>
  errorKey(row.variant, entry.name, entry.expectedStatus, entry.messageSha256))).sort();
assert.equal(reviewed.length, 192);

const counts = {};
let baseline;
for (const id of ['chrome', 'npm-chrome-158', 'browserEnv-chrome-158', 'npm-spec', 'browserEnv-spec']) {
  const report = json('matrix/' + id + '-report.json');
  const journal = files.get('matrix/' + id + '-journal.jsonl').trim().split('\n').map(line => JSON.parse(line));
  assert.equal(report.implementation, source);
  assert.equal(report.sourceState.dirty, false);
  assert.equal(report.revision, revision);
  assert.equal(report.engine, id.split('-')[0]);
  assert.equal(report.reports.length, 451);
  assert.equal(report.selection.sha256, frozen.selectionSha256);
  assert.equal(report.selection.planSha256, sha(files.get('matrix/preflight.json')));
  assert.equal(journal.at(-1).kind, 'complete');
  assert.deepEqual(journal.filter(row => row.kind === 'variant').map(row => row.report), report.reports);
  const statuses = new Map();
  const failures = [];
  let pass = 0, addedPass = 0;
  for (const row of report.reports) {
    const pair = JSON.stringify([row.file, row.variant]);
    assert.equal(row.outcome, 'complete', pair);
    assert.equal(row.complete.status, 0, pair);
    assert.equal(row.resources[row.file], resources[row.file], pair);
    for (const [name, digest] of Object.entries(row.resources)) assert.equal(digest, resources[name], name);
    const named = row.results.map(test => JSON.stringify([test.name, test.status])).sort();
    statuses.set(pair, {named, resources: row.resources});
    for (const test of row.results) {
      if (test.status === 0) {
        pass++;
        if (extra.has(pair)) addedPass++;
      } else {
        assert.equal(test.status, 1, pair);
        assert.ok(!extra.has(pair), pair);
        failures.push(errorKey(row.variant, test.name, test.status, sha(test.message)));
      }
    }
  }
  assert.deepEqual(new Set(statuses.keys()), expected);
  assert.equal(pass + failures.length, 52537);
  assert.equal(addedPass, 5489);
  counts[id] = {pass, fail: failures.length, addedPass};
  if (id === 'chrome') {
    assert.equal(failures.length, 319);
    baseline = statuses;
  } else if (id.endsWith('-spec')) {
    assert.equal(report.domConformance, 'spec');
    assert.deepEqual(failures.sort(), reviewed);
    const review = summary.scopes.all451.comparisons[report.engine + 'SpecVsReviewedWpt'];
    assert.equal(review.conservative.expectations.accepted, true);
  } else {
    assert.equal(report.domConformance, 'chrome-158');
    assert.deepEqual(statuses, baseline);
  }
}
for (const scope of Object.values(summary.scopes)) {
  for (const lane of Object.values(scope.adapterQualification)) assert.deepEqual(lane.guardFailureCounts, {});
}
console.log(JSON.stringify({verified: true, source, files: files.size, packetSha256: sha(compressed), counts}, null, 2));
