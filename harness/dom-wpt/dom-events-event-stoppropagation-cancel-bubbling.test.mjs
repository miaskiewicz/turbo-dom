import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {runNpmLane} from './wpt-batch-04-lane.mjs';

const selection = JSON.parse(readFileSync(new URL('./dom-events-event-stoppropagation-cancel-bubbling.selection.json', import.meta.url)));
const baseline = JSON.parse(readFileSync(new URL('./dom-events-event-stoppropagation-cancel-bubbling.baseline.json', import.meta.url)));

test(`wpt-batch-04 ${selection.url} :: npm-native-spec baseline`, async () => {
  const result = await runNpmLane(selection, {parser: 'native', domConformance: 'spec'});
  const lane = baseline.lanes['npm-native-spec'];
  assert.equal(result.status, 'OK', 'lane runs without harness error');
  assert.deepEqual(result.summary, lane.summary, 'per-status counts stay equal to the committed baseline');
});
