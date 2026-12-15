(w) => {
  const walker=w.document.createTreeWalker(w.document.body,null,null);
  const desc=Object.getOwnPropertyDescriptor(w.TreeWalker.prototype,'root');
  const failure=fn=>{try{fn();return 'no throw'}catch(e){return e.name}};
  return [Object.prototype.toString.call(walker),walker.root===w.document.body,walker.whatToShow,walker.filter,typeof w.TreeWalker,w.TreeWalker.length,[desc.enumerable,desc.configurable,typeof desc.get,typeof desc.set],failure(()=>new w.TreeWalker()),failure(()=>w.document.createTreeWalker()),failure(()=>w.document.createTreeWalker(null)),failure(()=>w.document.createTreeWalker({})),failure(()=>w.document.createTreeWalker(w.document.body,1,7)),failure(()=>{walker.root=w.document}),walker.root===w.document.body];
}
