function probe(document) {
  const element = document.createElement('input'); element.value = 'abcd';
  const cases = [[0,2],[4,2],[0,5],[-1,1],[NaN,Infinity],[1.9,3.8],[4294967296,4294967297],[null,undefined],[Symbol(),1]];
  const result = cases.map(args => { try { const r = element.createValueRange(...args); return ['ok', r.startOffset, r.endOffset]; } catch (e) { return [e.name]; } });
  const calls = [];
  try { element.createValueRange({valueOf() { calls.push('start'); return 10; }}, {valueOf() { calls.push('end'); throw new Error('marker'); }}); }
  catch (e) { calls.push(e.message); }
  element.value = 'ab';
  const reentered = element.createValueRange({valueOf() { element.value = 'abcd'; return 3; }}, 4);
  return [result, calls, [reentered.startOffset, reentered.endOffset]];
}
