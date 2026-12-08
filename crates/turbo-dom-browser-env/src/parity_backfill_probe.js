(async () => {
  const result = {};
  const attempt = (fn) => { try { return fn(); } catch (e) { return e.name; } };
  const streamHost = document.createElement('div');
  const writer = streamHost.streamAppendHTMLUnsafe().getWriter();
  await writer.write('<b id=first>one');
  const first = streamHost.firstChild;
  const before = streamHost.innerHTML;
  await writer.write('two</b><i>three</i>');
  await writer.close();
  result.streaming = [before, streamHost.innerHTML, first === streamHost.firstChild];

  const template = document.createElement('template');
  template.innerHTML = '<i>old</i>';
  const tw = template.streamHTMLUnsafe().getWriter();
  await tw.write('<b>new</b>'); await tw.close();
  result.template = template.innerHTML;

  const reads = [];
  const stream = streamHost.streamAppendHTMLUnsafe({ get sanitizer() { reads.push('sanitizer'); return undefined; } });
  const atOpen = reads.slice();
  await stream.getWriter().close();
  result.streamOptions = [atOpen, reads, attempt(() => { streamHost.streamAppendHTMLUnsafe({ sanitizer: 1 }); return 'accepted'; })];

  const logs = [];
  const input = (name, value) => ({ toString() { logs.push(name); return value; } });
  attempt(() => streamHost.appendHTMLUnsafe(input('html', 'x'), 1));
  const htmlOrder = logs.splice(0);
  URL.canParse(input('input', 'https://a.test/'), input('base', 'https://b.test/'));
  const canParseOrder = logs.splice(0);
  URL.parse(input('input', 'https://a.test/'), input('base', 'https://b.test/'));
  const parseOrder = logs.splice(0);
  attempt(() => new TextEncoder().encodeInto(input('source', 'x'), {}));
  result.conversion = [htmlOrder, canParseOrder, parseOrder, logs.splice(0)];

  const p = new URLSearchParams('a=1&a=undefined&a=null&a=');
  const has = new URLSearchParams('a=1').has('a', undefined);
  p.delete('a', undefined);
  const nulls = new URLSearchParams('a=1&a=null'); nulls.delete('a', null);
  const linked = new URL('https://a.test/?a=1&a=undefined&b=2'); linked.searchParams.delete('a', undefined);
  result.optionalValue = [has, p.toString(), nulls.toString(), linked.search];

  const s = new URLSearchParams(); s.append('\uD800', '\uDC00');
  const record = new URLSearchParams({ '\uD800': '\uDC00' });
  const sequence = new URLSearchParams([['\uD800', '\uDC00']]);
  const units = (value) => value === null ? null : Array.from(value, c => c.charCodeAt(0));
  result.usv = [units(s.get('\uFFFD')), units(s.get('\uD800')), [...record].map(pair => pair.map(units)), [...sequence].map(pair => pair.map(units))];
  const observed = [];
  for (const C of [ResizeObserver, IntersectionObserver]) {
    const o = new C(() => {});
    observed.push(attempt(() => o.unobserve()), attempt(() => o.unobserve(null)), attempt(() => o.unobserve({})));
    o.unobserve(document.createElement('div'));
    o.disconnect();
  }
  observed.push(attempt(() => { new IntersectionObserver(() => {}, 1); return 'accepted'; }));
  result.observers = observed;
  const matrix = {};
  for (const name of ['streamBeforeHTMLUnsafe', 'streamAfterHTMLUnsafe', 'streamReplaceWithHTMLUnsafe']) {
    const host = document.createElement('div'); host.innerHTML = '<i>seed</i><em>end</em>';
    const target = host.firstChild, w = target[name]().getWriter();
    const open = host.innerHTML;
    await w.write('<b>one</b>'); const written = host.innerHTML;
    await w.close(); matrix[name] = [open, written, host.innerHTML];
  }
  for (const comments of [true, false]) {
    const host = document.createElement('div');
    const w = host.streamAppendHTML({ sanitizer: { replaceWithChildrenElements: ['div'], comments } }).getWriter();
    await w.write('<div><!--a--><b>one'); await w.write('two</b></div>'); await w.close();
    matrix['sanitize:' + comments] = host.innerHTML;
  }
  const script = document.createElement('script'); script.textContent = 'old'; script.appendHTML('new');
  matrix.scriptSafe = script.textContent;
  matrix.urlNoBase = [URL.canParse('https://a.test/'), URL.parse('https://a.test/').href];
  const detached = document.implementation.createHTMLDocument('');
  matrix.documentComment = attempt(() => { detached.documentElement.beforeHTMLUnsafe('<!--before-->'); return 'accepted'; });
  matrix.documentParent = await (async () => {
    try {
      const w = detached.documentElement.streamBeforeHTMLUnsafe().getWriter();
      try { await w.write('<p>invalid</p>'); await w.close(); return ['accepted', detached.documentElement.localName]; }
      catch (e) { return ['write', e.name, detached.documentElement.localName]; }
    } catch (e) { return ['open', e.name, detached.documentElement.localName]; }
  })();
  result.matrix = matrix;
  return JSON.stringify(result);
})()
