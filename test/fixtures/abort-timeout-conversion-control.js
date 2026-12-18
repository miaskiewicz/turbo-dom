(function(AbortSignal) {
  const cases = [
    ['undefined', undefined], ['null', null], ['false', false], ['true', true],
    ['zero', 0], ['negative-zero', -0], ['fraction', 1.9], ['negative-fraction', -.5],
    ['negative-one', -1], ['negative-below-one', -1.1], ['infinity', Infinity],
    ['nan', NaN], ['safe-limit', Number.MAX_SAFE_INTEGER], ['above-safe-limit', 2 ** 53],
    ['uint32-limit', 2 ** 32 - 1], ['above-uint32-limit', 2 ** 32], ['uint64-limit', 2 ** 64], ['uint64-near-limit', 2 ** 64 - 2048],
    ['string', '1.9'], ['empty-string', ''], ['negative-string', '-0.5'],
    ['bad-string', 'bad'], ['bigint', 1n], ['symbol', Symbol('delay')],
    ['object-number', {valueOf() {return -.9;}}],
    ['object-string', {valueOf() {return {};}, toString() {return '1.8';}}],
  ];
  const results = cases.map(([name, value]) => {
    try {const signal = AbortSignal.timeout(value); return [name, 'ok', signal.aborted];}
    catch (error) {return [name, error.name];}
  });
  const log = [];
  try {AbortSignal.timeout({[Symbol.toPrimitive](hint) {log.push(hint); throw new Error('marker');}});}
  catch (error) {results.push(['conversion-throws', error.message, log]);}
  try {AbortSignal.timeout(); results.push(['missing', 'ok']);}
  catch (error) {results.push(['missing', error.name]);}
  return results;
})
