(async function(AbortSignal, AbortController, Request, fetch) {
  const requestController = new AbortController();
  requestController.signal.onabort = event => event.stopImmediatePropagation();
  const request = new Request('https://example.test/', { signal: requestController.signal });
  requestController.abort('request reason');
  const fetchController = new AbortController();
  fetchController.signal.onabort = event => event.stopImmediatePropagation();
  const pending = fetch('data:text/plain,ok', { signal: fetchController.signal });
  fetchController.abort('fetch reason');
  let fetchResult;
  try { fetchResult = { resolved: await (await pending).text() }; }
  catch (error) { fetchResult = { rejected: error }; }
  const sourceController = new AbortController();
  const dependent = AbortSignal.any([sourceController.signal]);
  const nested = AbortSignal.any([dependent]);
  const dependentRequest = new Request('https://example.test/', { signal: dependent });
  let atSourceEvent;
  sourceController.signal.addEventListener('abort', () => {
    atSourceEvent = [dependent.aborted, nested.aborted, dependentRequest.signal.aborted];
  });
  sourceController.abort('dependent reason');
  return {
    request: { aborted: request.signal.aborted, reason: request.signal.reason ?? null },
    fetch: fetchResult,
    dependentAtSourceEvent: atSourceEvent,
    dependentAfterAbort: [dependent.aborted, nested.aborted, dependentRequest.signal.aborted],
  };
})
