// Actual public DOM behavior; each case restores the authored prototype descriptor.
() => {
  function measure(mode) {
    const host = document.createElement('div');
    const input = document.createElement('input');
    if (mode === 'invalid') input.required = true;
    host.append(input); document.body.append(host);
    const foreign = document.implementation.createHTMLDocument('foreign');
    const define = Object.defineProperty;
    const descriptor = Object.getOwnPropertyDescriptor(Object.prototype, 'valid');
    const hasOwn = Object.prototype.hasOwnProperty;
    let armed = false, hits = 0, found = null, thrown = null;
    try {
      define(Object.prototype, 'valid', {configurable:true, set(value) {
        if (armed && Reflect.apply(hasOwn, this, ['valueMissing'])) {
          armed = false; hits++; foreign.adoptNode(host);
        }
        define(this, 'valid', {value, writable:true, enumerable:true, configurable:true});
      }});
      armed = true;
      if (mode === 'valid') found = host.querySelector(':valid');
      else if (mode === 'invalid') found = host.querySelector(':invalid');
      else if (mode === 'ordinary') found = host.querySelector('input');
      else { const synthetic = {valueMissing:false}; synthetic.valid = true; found = host.querySelector('input'); }
      armed = false;
    } catch (error) { thrown = {name:error.name, message:error.message}; }
    finally {
      armed = false;
      if (descriptor) define(Object.prototype, 'valid', descriptor);
      else delete Object.prototype.valid;
    }
    const result = {hits, matchedInput:found === input, ownerIsParent:host.ownerDocument === document,
      ownerIsForeign:host.ownerDocument === foreign, thrown};
    host.remove();
    return result;
  }
  return {valid:measure('valid'), invalid:measure('invalid'), ordinary:measure('ordinary'),
    positiveSetterControl:measure('positive')};
}
