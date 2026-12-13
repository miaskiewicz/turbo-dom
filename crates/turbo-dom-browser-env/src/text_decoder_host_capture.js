// Window bootstrap replaces the global prototype. Promote an inherited host
// provider first so that replacing the prototype does not hide it.
(() => {
  const global = globalThis;
  if (Object.getOwnPropertyDescriptor(global, 'TextDecoder')) return;
  let owner = Object.getPrototypeOf(global);
  while (owner) {
    const descriptor = Object.getOwnPropertyDescriptor(owner, 'TextDecoder');
    if (descriptor) {
      if (typeof descriptor.value === 'function' || Object.getOwnPropertyDescriptor(descriptor, 'get') !== undefined || Object.getOwnPropertyDescriptor(descriptor, 'set') !== undefined) {
        Object.defineProperty(global, 'TextDecoder', { ...descriptor, configurable: true });
      }
      return;
    }
    owner = Object.getPrototypeOf(owner);
  }
})();
