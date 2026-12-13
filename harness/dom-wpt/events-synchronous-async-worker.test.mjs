import { test } from 'node:test';
import assert from 'node:assert/strict';
import { CASES, EVENT_SYNC_BLOBS } from './cohorts/events-synchronous-async.mjs';
import { reviewedEventSource } from './events-synchronous-async-worker.mjs';

test('only the exact pinned event sources are admitted', () => {
  assert.equal(Object.keys(EVENT_SYNC_BLOBS).length, 5);
  for (const row of CASES) {
    assert.equal(row.variants[0].url, '/' + row.path);
    assert.equal(row.variants[0].support.browserEnv, 'reviewed');
    assert.equal(row.variants[0].support.chrome, 'reviewed');
    assert.match(EVENT_SYNC_BLOBS[row.path], /^[0-9a-f]{40}$/);
    assert.equal(reviewedEventSource(row.path, '<script>async_test(()=>fetch("/"))</script>'), false);
  }
  assert.equal(reviewedEventSource('dom/events/not-reviewed.html',''),false);
});
