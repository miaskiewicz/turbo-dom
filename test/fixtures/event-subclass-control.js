(w) => {
  const log = [];
  const options = {get bubbles(){log.push('bubbles');return true},get detail(){log.push('detail');return 3},get view(){log.push('view');return null},get clientX(){log.push('clientX');return 4},get isTrusted(){log.push('isTrusted');return true},get unrelated(){log.push('unrelated');return 9}};
  const mouse = new w.MouseEvent('x', options), key = new w.KeyboardEvent('x', null), wheel = new w.WheelEvent('x');
  const primitives=[];
  for(const value of [false,3,'x',Symbol()]) try {new w.MouseEvent('x',value);primitives.push('ok')} catch(error) {primitives.push(error.name)}
  return [log,[mouse instanceof w.UIEvent,wheel instanceof w.MouseEvent,key instanceof w.UIEvent],['location','isComposing','charCode'].map(k=>[k,k in key,key[k]]),['view','detail','clientX','unrelated'].map(k=>[k,k in mouse,mouse[k]??null]),primitives];
}
