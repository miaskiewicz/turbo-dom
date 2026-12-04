// Input transport only; all modes use the same Rust CSS implementation.
export function validateCssRequestProtocol(backend, request = 'wire-v1', result = 'wire-v1') {
 if(request !== 'wire-v1' && request !== 'context-template-v1' && request !== 'native-assembly-v1')throw new TypeError('turbo-dom: cssRequestProtocol must be "wire-v1" or "context-template-v1" or "native-assembly-v1"');
 if(request === 'wire-v1')return false;
 if(backend !== 'rust')throw new TypeError(`turbo-dom: ${request} requires cssBackend "rust"`);
 requireCompatibleResult(request,result);
 return request === "context-template-v1";
}

function requireCompatibleResult(request,result) {
 // Reached only when request is not 'wire-v1', so the binary result transport
 // (G2) is incompatible with every request protocol that lands here.
 if(result === 'wire-bin-v1')throw new TypeError('turbo-dom: wire-bin-v1 requires cssRequestProtocol "wire-v1"');
 if(request === 'context-template-v1' && result !== 'wire-v1')throw new TypeError(`turbo-dom: ${request} requires cssResultProtocol "wire-v1"; native-state-v1 combination is not supported`);
}
