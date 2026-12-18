promise_test(async () => {
  const trace = globalThis.__clockTrace = ['sync'];
  const element = document.createElement('i');
  const observer = new MutationObserver(() => {
    trace.push('observer');
    Promise.resolve().then(() => trace.push('observer microtask'));
    setTimeout(() => trace.push('observer task'), 0);
  });
  observer.observe(element, {attributes:true});
  Promise.resolve().then(() => trace.push('pre-task microtask'));
  const cancelled = setTimeout(() => trace.push('cancelled'), 0);
  clearTimeout(cancelled);
  setTimeout(() => {
    trace.push('task one');
    element.setAttribute('x','1');
    Promise.resolve().then(() => trace.push('task microtask'));
    setTimeout(() => trace.push('nested task'), 0);
  }, 0);
  setTimeout(() => trace.push('task two'), 0);
  await new Promise(resolve => setTimeout(() => setTimeout(resolve, 0), 0));
  observer.disconnect();
  assert_array_equals(trace, ['sync','pre-task microtask','task one','observer','task microtask','observer microtask','task two','nested task','observer task']);
}, 'virtual event loop trace');

async_test(t => {
  setTimeout(() => { t.step(() => assert_true(false, 'callback sentinel')); t.done(); }, 0);
}, 'callback failure sentinel');
