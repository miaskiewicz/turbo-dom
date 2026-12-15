(function(AbortSignal, AbortController, Request) {
  const controller = new AbortController();
  const dependent = AbortSignal.any([controller.signal]);
  const nested = AbortSignal.any([dependent]);
  const request = new Request('https://example.test/', {signal:dependent});
  const result = [];
  controller.signal.addEventListener('abort', () => result.push([dependent.aborted, nested.aborted, request.signal.aborted]));
  controller.abort('reason');
  result.push([dependent.aborted, nested.aborted, request.signal.aborted]);
  return result;
})
