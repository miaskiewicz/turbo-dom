// Diagnostic only. Existing conformance assertions remain separate.
import { readFileSync, writeFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { AbortSignal, AbortController } from '../../src/runtime/abort.mjs';

const path = new URL('../../test/fixtures/native-abort-suppression-control.js', import.meta.url);
const source = readFileSync(path, 'utf8');
const probe = new Function(`return ${source}`)();
const report = {
  schema: 1,
  diagnostic: 'native-vs-runtime-abort-suppression',
  node: process.version,
  executable: process.execPath,
  probeSha256: createHash('sha256').update(source).digest('hex'),
  runtimeSourceSha256: Object.fromEntries(['abort.mjs', 'abort-signal-state.mjs', 'events.mjs'].map(name => [name, createHash('sha256').update(readFileSync(new URL(`../../src/runtime/${name}`, import.meta.url))).digest('hex')])),
  native: await probe(globalThis.AbortSignal, globalThis.AbortController, globalThis.Request, globalThis.fetch),
  runtime: await probe(AbortSignal, AbortController, globalThis.Request, globalThis.fetch),
};
const output = process.argv.find(arg => arg.startsWith('--output='))?.slice(9);
const json = `${JSON.stringify(report, null, 2)}\n`;
if (output) writeFileSync(output, json);
else process.stdout.write(json);
