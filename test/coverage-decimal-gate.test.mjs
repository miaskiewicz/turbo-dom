import test from 'node:test';
import assert from 'node:assert/strict';
import {mkdtempSync, writeFileSync, rmSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import {runCoverage} from '../scripts/test-js-coverage.mjs';

test('real Node coverage counts enforce a fractional branch floor exactly', () => {
  const directory = mkdtempSync(join(tmpdir(), 'coverage-fraction-fixture-'));
  try {
    const branches = Array.from({length:16}, (_, index) => `sum += value === ${index} ? 1 : 0;`).join('');
    writeFileSync(join(directory, 'fixture.mjs'), `import test from 'node:test';import assert from 'node:assert/strict';function classify(value){let sum=0;${branches}return sum;}test('values',()=>{for(let value=0;value<15;value++)assert.equal(classify(value),1);});\n`);
    const options = {cwd:directory, files:['fixture.mjs'], include:['fixture.mjs'], capture:true};
    // Measure real counts, then test thresholds immediately around them.
    const observed = runCoverage({...options, floors:{line:100, branch:0, function:100}});
    assert.equal(observed.status, 0, observed.error);
    const actual = observed.summary.totals.coveredBranchPercent;
    assert.notEqual(actual, Math.floor(actual), 'fixture has genuinely fractional coverage');
    const below = Math.floor(actual * 100) / 100;
    const above = below + 0.01;
    const passing = runCoverage({...options, floors:{line:100, branch:below, function:100}});
    assert.equal(passing.status, 0, passing.error);
    const failing = runCoverage({...options, floors:{line:100, branch:above, function:100}});
    assert.equal(failing.status, 1);
    assert.deepEqual(failing.failed, ['branch']);
  } finally {rmSync(directory, {recursive:true, force:true});}
});

test('a Node test invocation without a coverage report cannot pass the gate', () => {
  const directory = mkdtempSync(join(tmpdir(), 'coverage-missing-fixture-'));
  try {
    const result = runCoverage({cwd:directory, files:['missing.mjs'], include:['missing.mjs'], capture:true});
    assert.equal(result.status, 1);
    assert.match(result.error, /could not read a valid summary/);
  } finally {rmSync(directory, {recursive:true, force:true});}
});

test('a passing test with no included source coverage cannot pass the gate', () => {
  const directory = mkdtempSync(join(tmpdir(), 'coverage-empty-fixture-'));
  try {
    writeFileSync(join(directory, 'fixture.mjs'), "import test from 'node:test';test('passes',()=>{});\n");
    const result = runCoverage({cwd:directory, files:['fixture.mjs'], include:['absent-source.mjs'], capture:true});
    assert.equal(result.status, 1);
    assert.match(result.error, /No included source files were measured/);
  } finally {rmSync(directory, {recursive:true, force:true});}
});
