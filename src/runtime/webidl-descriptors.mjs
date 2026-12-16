// Web IDL prototype members are enumerable; constructor and tags are not.
const apply = Reflect.apply, ProxyConstructor = Proxy, TypeErrorConstructor = TypeError;
export function exposeInterface(Type, name = Type.name, brand = null) {
  for (const key of Reflect.ownKeys(Type.prototype)) {
    if (typeof key !== 'string' || key === 'constructor' || key.startsWith('__')) continue;
    const field = Object.getOwnPropertyDescriptor(Type.prototype, key);
    if (brand && !['sheet','checked','selected','disabled','required','readOnly','value','defaultValue','type','defaultChecked','selectionStart','selectionEnd','selectionDirection','setSelectionRange','setRangeText','select'].includes(key) && !(name==='Node' && (key==='parentNode'||key==='ownerDocument')) && field.configurable && !(typeof field.value === 'number' && /^[A-Z_]+$/.test(key))) {
      for (const slot of ['get','set','value']) if (typeof field[slot] === 'function') {
        const fn = field[slot];
        field[slot] = new ProxyConstructor(fn, {__proto__:null,apply(target, receiver, args) {
          if (!brand(receiver)) throw new TypeErrorConstructor('Illegal invocation');
          return apply(target, receiver, args);
        }});
      }
    }
    if (field.configurable) Object.defineProperty(Type.prototype, key, {...field, enumerable:true});
  }
  if (!Object.hasOwn(Type.prototype, Symbol.toStringTag))
    Object.defineProperty(Type.prototype, Symbol.toStringTag, {value:name, configurable:true});
}
