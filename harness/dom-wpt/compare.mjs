import { readFileSync, realpathSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

// A comparison is valid only when both engines completed identical subtests and
// Chrome passed all controls. A differing name is not a product failure.
export function compare(candidate, chrome) {
  if (candidate.revision !== chrome.revision || chrome.engine !== 'Chrome 158') throw new Error('revision or Chrome engine mismatch');
  const baseline = new Map();
  for (const file of chrome.reports) {
    if (baseline.has(file.file)) throw new Error(`duplicate Chrome file: ${file.file}`);
    baseline.set(file.file, file);
  }
  if (candidate.reports.length !== baseline.size) throw new Error('file count mismatch');
  const result = [];
  for (const file of candidate.reports) {
    const control = baseline.get(file.file);
    if (!control) throw new Error(`missing or duplicate Chrome file: ${file.file}`);
    baseline.delete(file.file);
    if (file.outcome !== 'complete' || control.outcome !== 'complete' || file.hash !== control.hash ||
        JSON.stringify(file.resources) !== JSON.stringify(control.resources)) throw new Error(`incomplete or different fixture: ${file.file}`);
    const tests = new Map();
    for (const row of control.results) {
      if (row.status !== 0 || tests.has(row.name)) throw new Error(`Chrome control failed or duplicated: ${file.file} ${row.name}`);
      tests.set(row.name, row);
    }
    if (file.results.length !== tests.size) throw new Error(`subtest count mismatch: ${file.file}`);
    for (const row of file.results) {
      if (!tests.has(row.name)) throw new Error(`missing or duplicate subtest: ${file.file} ${row.name}`);
      tests.delete(row.name);
      if (row.status !== 0 && row.status !== 1) throw new Error(`incomplete subtest: ${file.file} ${row.name}`);
      const adapterConfounded = candidate.engine === 'npm runtime' && row.status === 1 &&
        row.message?.includes('expected instance of function');
      result.push({ file: file.file, name: row.name, status: row.status === 0 ? 'pass' : adapterConfounded ? 'adapter-confounded' : 'fail', message: row.message });
    }
  }
  return result;
}

function cli(args) {
  if (args.length !== 2) throw new Error('Usage: node harness/dom-wpt/compare.mjs npm-or-browser-env.json chrome.json');
  const candidate = JSON.parse(readFileSync(args[0], 'utf8'));
  const chrome = JSON.parse(readFileSync(args[1], 'utf8'));
  const results = compare(candidate, chrome);
  const counts = { pass: 0, fail: 0, adapterConfounded: 0 };
  for (const row of results) {
    if (row.status === 'adapter-confounded') counts.adapterConfounded++;
    else counts[row.status]++;
  }
  console.log(JSON.stringify({ revision: candidate.revision, engine: candidate.engine, cases: results.length, counts, results }, null, 2));
}
if (process.argv[1] && fileURLToPath(import.meta.url) === realpathSync(process.argv[1])) cli(process.argv.slice(2));
