// The protocol selects the result transport, not a second CSS implementation.
// 'wire-bin-v1' (G2) is the compact binary transport for the resolve response.
export function validateCssResultProtocol(backend, protocol = 'wire-v1') {
 if(protocol !== 'wire-v1' && protocol !== 'native-state-v1' && protocol !== 'wire-bin-v1')throw new TypeError('turbo-dom: cssResultProtocol must be "wire-v1" or "native-state-v1" or "wire-bin-v1"');
 if(protocol !== 'wire-v1' && backend !== 'rust')throw new TypeError(`turbo-dom: ${protocol} requires cssBackend "rust"`);
 return protocol === 'native-state-v1';
}
// G2 binary result transport flag, derived from the same validated protocol.
export function binaryResultProtocol(protocol = 'wire-v1') {
 return protocol === 'wire-bin-v1';
}
