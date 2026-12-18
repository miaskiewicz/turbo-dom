globalThis.Observable = class Observable {
  constructor(fn) {this.fn=fn}
  map(mapper) {const source=this;return {subscribe(observer){const subscriber={active:true,addTeardown(){},next(value){try{observer.next(mapper(value))}catch(error){observer.error(error)}},complete(){observer.complete?.()}};try{source.fn(subscriber)}catch{}}}}
};
