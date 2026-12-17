import {mkdtempSync, readFileSync, rmSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join, resolve} from 'node:path';
import {fileURLToPath, pathToFileURL} from 'node:url';
import {spawnSync} from 'node:child_process';

export const coverageFloors = Object.freeze({line:100, branch:97.3, function:100});
const root = fileURLToPath(new URL('../', import.meta.url));
const reporter = fileURLToPath(new URL('./js-coverage-summary.mjs', import.meta.url));
const countNames = {line:'Line', branch:'Branch', function:'Function'};

function meetsFloor(covered, total, floor) {
  if (!Number.isSafeInteger(covered) || !Number.isSafeInteger(total) || covered < 0 || covered > total) {
    throw new TypeError('Invalid coverage counts');
  }
  if (!Number.isFinite(floor) || floor < 0 || floor > 100) throw new TypeError('Invalid coverage floor');
  const [whole, fraction=''] = String(floor).split('.');
  const scale = 10n ** BigInt(fraction.length);
  return BigInt(covered) * 100n * scale >= BigInt(whole + fraction) * BigInt(total);
}

function failedFloors(summary, floors) {
  if (!Array.isArray(summary.files) || summary.files.length === 0) throw new TypeError('No included source files were measured');
  const failed = [];
  for (const [kind, suffix] of Object.entries(countNames)) {
    if (!meetsFloor(summary.totals[`covered${suffix}Count`], summary.totals[`total${suffix}Count`], floors[kind])) failed.push(kind);
  }
  return failed;
}

export function runCoverage({cwd=root, files=['test/*.mjs'], include=['src/runtime/**'], floors=coverageFloors, capture=false} = {}) {
  const directory = mkdtempSync(join(tmpdir(), 'turbo-dom-js-coverage-'));
  const summaryPath = join(directory, 'summary.json');
  try {
    const args = ['--test', '--experimental-test-coverage',
      '--test-reporter=spec', `--test-reporter=${reporter}`,
      '--test-reporter-destination=stdout', `--test-reporter-destination=${summaryPath}`];
    for (const pattern of include) args.push(`--test-coverage-include=${pattern}`);
    for (const [kind, floor] of Object.entries(floors)) {
      const option = kind === 'branch' ? 'branches' : kind === 'function' ? 'functions' : 'lines';
      args.push(`--test-coverage-${option}=${floor}`);
    }
    const env = {...process.env};
    // This is a new test runner, including when a gate self-test invokes it.
    delete env.NODE_TEST_CONTEXT;
    const child = spawnSync(process.execPath, [...args, ...files], {
      cwd, env, stdio:capture ? 'pipe' : 'inherit', encoding:'utf8', timeout:600_000,
    });
    const summary = JSON.parse(readFileSync(summaryPath, 'utf8'));
    const failed = failedFloors(summary, floors);
    return {status:child.status === 0 ? (failed.length === 0 ? 0 : 1) : child.status ?? 1, childStatus:child.status,
      failed, summary, signal:child.signal, error:child.error?.message};
  } catch (error) {
    return {status:1, failed:[], error:`Coverage gate could not read a valid summary: ${error.message}`};
  } finally {rmSync(directory, {recursive:true, force:true});}
}

if (process.argv[1] && pathToFileURL(resolve(process.argv[1])).href === import.meta.url) {
  const result = runCoverage();
  if (result.error) console.error(result.error);
  if (result.signal) console.error(`Node coverage process terminated by ${result.signal}`);
  for (const kind of result.failed) {
    const suffix = countNames[kind], totals = result.summary.totals;
    console.error(`${kind} coverage ${totals[`covered${suffix}Count`]}/${totals[`total${suffix}Count`]} is below the exact ${coverageFloors[kind]}% floor`);
  }
  process.exitCode = result.status;
}
