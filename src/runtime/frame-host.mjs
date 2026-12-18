// A document host owns frame loading. Unhosted documents have no frames.
const hosts = new WeakMap();
export function registerDocumentFrameHost(document, read) {
  if (typeof read !== 'function') throw new TypeError('Frame reader required');
  if (hosts.has(document)) throw new Error('Document already has a frame host');
  hosts.set(document, read);
  return () => hosts.delete(document);
}
export function readHostedFrame(frame, document, property) {
  return hosts.get(document)?.(frame, property) ?? null;
}
