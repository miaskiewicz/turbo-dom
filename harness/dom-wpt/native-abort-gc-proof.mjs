// A completed diagnostic makes no conformance pass claim.
import { readFileSync, writeFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const sourceURL = new URL('../../test/fixtures/native-abort-gc-control.js', import.meta.url);
const source = readFileSync(sourceURL, 'utf8');
const probeSha256 = createHash('sha256').update(source).digest('hex');
const family = process.argv.find(arg => arg.startsWith('--family='))?.slice(9);
if (family) {
  if (!['native', 'runtime'].includes(family) || typeof globalThis.gc !== 'function') throw new Error('Child needs native/runtime family and --expose-gc');
  let Signal = globalThis.AbortSignal, Controller = globalThis.AbortController;
  if (family === 'runtime') ({ AbortSignal: Signal, AbortController: Controller } = await import('../../src/runtime/abort.mjs'));
  const probe = new Function(`return ${source}`)();
  process.stdout.write(`${JSON.stringify({ family, runtimeImported: family === 'runtime', probeSha256, result: await probe(Signal, Controller, globalThis.Request) })}\n`);
} else {
  const results = {};
  for (const family of ['native', 'runtime']) {
    const run = spawnSync(process.execPath, ['--expose-gc', fileURLToPath(import.meta.url), `--family=${family}`], { encoding: 'utf8', timeout: 15000 });
    if (run.status !== 0) throw new Error(`${family} child incomplete: ${run.error || run.stderr || run.signal}`);
    const child = JSON.parse(run.stdout);
    if (child.probeSha256 !== probeSha256) throw new Error('Child probe hash mismatch');
    results[family] = child;
  }
  const report = {
    schema: 1,
    diagnostic: 'independent-native-vs-runtime-abort-gc',
    conformanceClaim: 'none; existing tests are unchanged',
    node: process.version,
    executable: process.execPath,
    probeSha256,
    runtimeSourceSha256: Object.fromEntries(['abort.mjs', 'abort-signal-state.mjs', 'events.mjs'].map(name => [name, createHash('sha256').update(readFileSync(new URL(`../../src/runtime/${name}`, import.meta.url))).digest('hex')])),
    ...results,
  };
  const json = `${JSON.stringify(report, null, 2)}\n`;
  const output = process.argv.find(arg => arg.startsWith('--output='))?.slice(9);
  if (output) writeFileSync(output, json);
  else process.stdout.write(json);
}
