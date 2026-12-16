// Build an ordinary-window variant of a reviewed generated WPT source.
// This is deliberately stricter than WPT's full runner: unsupported metadata,
// execution hosts and unreviewed async behavior are reported rather than approximated.
import { posix } from 'node:path';
import { createHash } from 'node:crypto';
import { next50EventPreflightSource } from './next50-events.mjs';

export class UnsupportedGeneratedTest extends Error {}

// Only exact WPT blobs reviewed for ordinary-window timers may use async WPT APIs.
export const REVIEWED_ASYNC_BLOBS = Object.freeze({
  'dom/observable/tentative/observable-toArray.any.js': '582bc67453ecbe03d39759f17d661485f5b688d3',
  'dom/observable/tentative/observable-some.any.js': 'b692610df329c601d38b3407eac1b242b62f9b05',
  'dom/nodes/MutationObserver-callback-order.window.js': 'b223e46a004284d81efff9e7f14895ba57520573',
  'dom/nodes/MutationObserver-transient-registered-observers.window.js': '503392e94a3f5dd798a95c0636b176145e2f2cf8',
  'dom/nodes/moveBefore/mutation-observer-moved-subtree.window.js': 'e00fd5bc7a42b9f0f9672e1ea76d90cc0df20a59',
  'dom/observable/tentative/observable-catch.any.js': 'a1555225b46a57e3f84f8a4a5b3c8fa134576fd3',
  'dom/observable/tentative/observable-every.any.js': '74a344b8f78559ad9d23247a4d2dc87cf095320d',
  'dom/observable/tentative/observable-find.any.js': '0e09060fc5ac199f976f952b50e048546627b850',
  'dom/observable/tentative/observable-first.any.js': 'e6551ed3783b5cb003e768f98f8a025e17d22a92',
  'dom/observable/tentative/observable-last.any.js': '0acdafed92ec6a949c7ef6ff212a93820e368674',
  'dom/observable/tentative/observable-reduce.any.js': '18f91e34fca244505cff8f1d858192eb57ddcbe9',
  'dom/observable/tentative/observable-take.any.js': '736a08abe31ae6eaf0780e745d1dbedeb5e4d834',
  'dom/abort/AbortSignal.any.js': 'ab238ebc0cd581f090906c66b1464374f3c4d8bc',
  'dom/abort/timeout.any.js': '61b595e717c844259b6f75d9bd8b1cbd9b66d8d2',
  'dom/events/AddEventListenerOptions-passive.any.js': '8e59cf5b379f2e806fa52b82d87dd09f90c212d7',
});
export function gitBlobHash(source) {
  return createHash('sha1').update(`blob ${Buffer.byteLength(source)}\0`).update(source).digest('hex');
}

export function generatedWindow(file, variant, source, asyncBlobs = REVIEWED_ASYNC_BLOBS, { allowInterval = false } = {}) {
  if (!/^dom\/[A-Za-z0-9_./-]+\.(?:any|window)\.js$/.test(file) || file.split('/').includes('..')) {
    throw new UnsupportedGeneratedTest('not a supported generated test path');
  }
  const expectedVariant = `/${file.replace(/\.js$/, '.html')}`;
  if (variant !== expectedVariant) throw new UnsupportedGeneratedTest('variant does not name this source window');
  if (/\.(?:https|sub)\./.test(file)) throw new UnsupportedGeneratedTest('secure or substituted origin required');
  const metadata = [];
  for (const line of source.split(/\r?\n/)) {
    if (/^\s*$/.test(line)) continue;
    if (!/^\s*\/\//.test(line)) break;
    const match = /^\s*\/\/\s*META:\s*([^=\s]+)\s*=\s*(.*?)\s*$/.exec(line);
    if (match) metadata.push([match[1], match[2]]);
  }
  const scripts = [];
  let globals;
  const titles = [];
  for (const [key, value] of metadata) {
    if (key === 'global') {
      if (globals) throw new UnsupportedGeneratedTest('duplicate global metadata');
      globals = value.split(',').map(part => part.trim());
      if (!globals.includes('window')) throw new UnsupportedGeneratedTest('window is not a declared global');
    } else if (key === 'script') {
      if (!value || /[?#\\\\<>"'\s]/.test(value)) throw new UnsupportedGeneratedTest('unsupported script URL');
      const base = `http://wpt.invalid/${file}`;
      const url = new URL(value, base);
      if (url.origin !== 'http://wpt.invalid' || !url.pathname.startsWith('/')) {
        throw new UnsupportedGeneratedTest('external script URL');
      }
      const path = posix.normalize(url.pathname);
      if (!/^\/[A-Za-z0-9_./-]+\.js$/.test(path) || path.includes('/testdriver')) {
        throw new UnsupportedGeneratedTest('unsupported script resource');
      }
      scripts.push(path);
    } else if (key === 'title') {
      titles.push(value.replaceAll('&', '&amp;').replaceAll('<', '&lt;'));
    } else if (key !== 'spec') {
      throw new UnsupportedGeneratedTest(`unsupported META: ${key}`);
    }
  }
  const allowAsync = Object.hasOwn(asyncBlobs, file) && gitBlobHash(source) === asyncBlobs[file];
  assertSynchronousSource(next50EventPreflightSource(file, variant, Buffer.from(source)), { allowAsync, allowInterval });
  const resources = ['/resources/testharness.js', '/resources/testharnessreport.js', ...scripts, `/${file}`];
  const global = file.endsWith('.any.js')
    ? '<script>self.GLOBAL={isWindow:function(){return true},isWorker:function(){return false},isShadowRealm:function(){return false}};</script>'
    : '';
  const scriptTag = path => `<script src="${path}"></script>`;
  // Match WPT's window wrappers: helpers precede the log element, while the
  // test itself follows it and runs in an ordinary document body.
  const html = '<!doctype html><meta charset="utf-8">' + titles.map(title => `<title>${title}</title>`).join('') + global +
    resources.slice(0, -1).map(scriptTag).join('') + '<div id="log"></div>' + scriptTag(resources.at(-1));
  return { file, variant, allowAsync, globals: globals ?? (file.endsWith('.any.js') ? ['window', 'dedicatedworker'] : ['window']), resources, html };
}

// False positives intentionally reject tests requiring closer review. This scan
// does not prove execution is safe; callers must retain a timeout and review
// selected source files and their helper closure.
export function assertSynchronousSource(source, { allowAsync = false, allowInterval = false } = {}) {
  const host = /\b(?:fetch|XMLHttpRequest|test_driver|importScripts|Worker|SharedWorker|ServiceWorker|postMessage|MessageChannel)\b/;
  const async = /\b(?:async_test|promise_test|promise_setup|setTimeout)\b|\basync\s+(?:function|\()/;
  if (host.test(source) || (!allowInterval && /\bsetInterval\b/.test(source)) || (!allowAsync && async.test(source))) {
    throw new UnsupportedGeneratedTest('asynchronous or host-dependent test');
  }
}
