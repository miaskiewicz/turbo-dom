// Build the ordinary-window variant of a synchronous generated WPT source.
// This is deliberately stricter than WPT's full runner: unsupported metadata,
// execution hosts and async behavior are reported rather than approximated.
import { posix } from 'node:path';

export class UnsupportedGeneratedTest extends Error {}

export function generatedWindow(file, variant, source) {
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
  assertSynchronousSource(source);
  const resources = ['/resources/testharness.js', '/resources/testharnessreport.js', ...scripts, `/${file}`];
  const global = file.endsWith('.any.js')
    ? '<script>self.GLOBAL={isWindow:function(){return true},isWorker:function(){return false},isShadowRealm:function(){return false}};</script>'
    : '';
  const scriptTag = path => `<script src="${path}"></script>`;
  // Match WPT's window wrappers: helpers precede the log element, while the
  // test itself follows it and runs in an ordinary document body.
  const html = '<!doctype html><meta charset="utf-8">' + titles.map(title => `<title>${title}</title>`).join('') + global +
    resources.slice(0, -1).map(scriptTag).join('') + '<div id="log"></div>' + scriptTag(resources.at(-1));
  return { file, variant, globals: globals ?? (file.endsWith('.any.js') ? ['window', 'dedicatedworker'] : ['window']), resources, html };
}

// False positives intentionally reject tests requiring closer review. This scan
// is not proof of synchronous execution; callers must retain a timeout and
// separately review selected source files and their helper closure.
export function assertSynchronousSource(source) {
  if (/\b(?:async_test|promise_test|promise_setup|fetch|XMLHttpRequest|setTimeout|setInterval|test_driver|importScripts|Worker|SharedWorker|ServiceWorker|postMessage|MessageChannel)\b|\basync\s+(?:function|\()/.test(source)) {
    throw new UnsupportedGeneratedTest('asynchronous or host-dependent test');
  }
}
