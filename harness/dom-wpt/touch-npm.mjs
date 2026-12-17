// One disposable, owned-global Window per pinned WPT document. Only the test
// runner holds the input capability. The page submits testdriver action ticks.
import { readFileSync } from 'node:fs';
import { runInThisContext } from 'node:vm';
import { createEnvironment } from '../../src/runtime/index.mjs';
import { withOwnedGlobalWindow } from '../../src/runtime/owned-global-window.mjs';
import { dispatchHostTouches } from '../../src/runtime/touch-device.mjs';

const { html, scripts } = JSON.parse(readFileSync(0, 'utf8'));
const mode = process.env.TURBO_DOM_WPT_CONFORMANCE;
const { environment } = withOwnedGlobalWindow(() => createEnvironment(html, { domConformance: mode }));
if (environment.conformance.mode !== mode) throw Error('Conformance mismatch');
const win = environment.window;
for (const script of scripts) runInThisContext(script, { timeout: 5000 });
for (let i = 0; i < 5000 && !win.__complete; i++) {
  await Promise.resolve();
  const tick = win.__queue.shift();
  if (!tick) continue;
  const points = tick.points.map(({ id, x, y, selector }) => ({
    id,
    x,
    y,
    hit: win.document.querySelector(selector),
  }));
  dispatchHostTouches(win, tick.phase, points);
  win.__resolveTick();
}
if (!win.__complete) throw Error('Incomplete npm WPT run');
process.stdout.write(JSON.stringify(win.__complete));
