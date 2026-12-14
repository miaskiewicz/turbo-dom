import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { SOURCE, HELPER, CASES, isReviewedHelper } from './opaque-unsupported-helper.mjs';
import { RANGE_CLASSIC_CASES } from './range-classic.mjs';

test('only the exact fixture and helper blobs bypass host checks', {skip:!process.env.WPT_TEST_ROOT}, () => {
  const root=process.env.WPT_TEST_ROOT,source=readFileSync(join(root,SOURCE),'utf8'),helper=readFileSync(join(root,HELPER),'utf8');
  assert.equal(isReviewedHelper(SOURCE,source,HELPER,helper),true);
  assert.equal(isReviewedHelper(SOURCE,source+' ',HELPER,helper),false);
  assert.equal(isReviewedHelper(SOURCE,source,HELPER,helper+' '),false);
  assert.equal(isReviewedHelper(SOURCE,source,HELPER,helper,`/${SOURCE}?variant`),false);
  assert.equal(isReviewedHelper('dom/other.html',source,HELPER,helper),false);
  assert.equal(isReviewedHelper(SOURCE,source,'html/other.js',helper),false);
  assert.ok(RANGE_CLASSIC_CASES.includes(SOURCE));
  assert.deepEqual(CASES[0].support,{npm:'reviewed',browserEnv:'reviewed',chrome:'reviewed'});
});
