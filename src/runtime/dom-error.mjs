// Historical Chrome interface, omitted by the spec environment.
const StringValue = String, ErrorType = TypeError;
const states = new WeakMap(), apply = Reflect.apply, get = WeakMap.prototype.get, set = WeakMap.prototype.set;
const string = value => { if (typeof value === 'symbol') throw new ErrorType('Cannot convert a Symbol value to a string'); return StringValue(value); };
function state(receiver) { const result = apply(get, states, [receiver]); if (!result) throw new ErrorType('Illegal invocation'); return result; }
export class DOMError {
  constructor(name, ...args) {
    if (!arguments.length) throw new ErrorType('DOMError requires an argument');
    apply(set, states, [this, {name:string(name), message:args[0] === undefined ? '' : string(args[0])}]);
  }
  get name() { return state(this).name; }
  get message() { return state(this).message; }
}
const constructor = Object.getOwnPropertyDescriptor(DOMError.prototype, 'constructor');
delete DOMError.prototype.constructor;
for (const name of ['name','message']) Object.defineProperty(DOMError.prototype, name, {...Object.getOwnPropertyDescriptor(DOMError.prototype,name),enumerable:true});
Object.defineProperty(DOMError.prototype, Symbol.toStringTag, {value:'DOMError',configurable:true});
Object.defineProperty(DOMError.prototype, 'constructor', constructor);
