(function(AbortSignal, AbortController, Request) {
  const source = new AbortController(), reason = {exact:true};
  const signal = AbortSignal.any([source.signal]), nested = AbortSignal.any([signal]);
  const request = new Request('https://example.test/', {signal});
  const nestedRequest = new Request('https://example.test/', {signal:nested});
  const result = [];
  signal.onabort = () => result.push([signal.reason === reason, nested.aborted, nested.reason === reason, request.signal.reason === reason]);
  source.abort(reason);
  result.push([signal.reason === reason, nested.reason === reason, request.signal.reason === reason, nestedRequest.signal.reason === reason]);
  return result;
})
