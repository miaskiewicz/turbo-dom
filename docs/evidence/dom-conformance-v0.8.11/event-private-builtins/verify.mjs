import {readFileSync} from 'node:fs';
import {gunzipSync} from 'node:zlib';
import {createHash} from 'node:crypto';
import assert from 'node:assert/strict';
const sha=bytes=>createHash('sha256').update(bytes).digest('hex');
const manifest=JSON.parse(readFileSync(new URL('./manifest.json',import.meta.url)));
const logs={};
for(const [name,row] of Object.entries(manifest.logs)) {
 const bytes=readFileSync(new URL(row.file,import.meta.url)),text=gunzipSync(bytes);
 assert.equal(sha(bytes),row.sha256);assert.equal(sha(text),row.uncompressedSha256);logs[name]=text.toString();
}
assert.deepEqual(manifest.finalTotals,{passed:2030,failed:0,ignored:10});
assert.ok(logs['original-mutation-baseline'].includes('DeviceMotionEvent.acceleration -> WeakMap.prototype.get'));
assert.ok(logs['original-mutation-baseline'].includes('new StorageEvent -> WeakMap.prototype.set'));
assert.ok(logs['final-focused'].includes('every_member_avoids_page_patched_builtins ... ok'));
assert.ok(logs['final-focused'].includes('34 passed; 0 failed; 0 ignored'));
assert.ok(!logs['final-package'].includes(' ... FAILED'));
assert.ok(logs['parent-clock-regression'].includes('inspection_cancellation_never_reads_guest_performance_or_date_clocks ... FAILED'));
for(const name of ['performance_replaceable','storage_event_capture']) {
 const report=JSON.parse(readFileSync(new URL(`../../../../crates/turbo-dom-browser-env/src/${name}_chrome158.json`,import.meta.url)));
 assert.equal(report.version,'158.0.8127.88');assert.equal(report.chromeExecutableSha256,'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97');
 assert.equal(sha(readFileSync(new URL('../../../../'+report.collector.path,import.meta.url))),report.collector.sha256);
}
console.log('Verified captured-intrinsics, clock replacement and full package evidence');
