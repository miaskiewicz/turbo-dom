(w) => {
  const e=w.document.createElement('div'), list=e.classList, observer=new w.MutationObserver(()=>{}), out=[];
  observer.observe(e,{attributes:true,attributeOldValue:true});
  const snapshot=()=>[e.getAttribute('class'),observer.takeRecords().map(record=>record.oldValue)];
  const call=fn=>{try{return fn()}catch(error){return error.name}};
  out.push(['add0',call(()=>list.add()),snapshot()]);
  out.push(['remove0',call(()=>list.remove()),snapshot()]);
  out.push(['toggle-undefined',call(()=>list.toggle('a',undefined)),snapshot()]);
  out.push(['toggle-present',call(()=>list.toggle('a',true)),snapshot()]);
  out.push(['remove-missing',call(()=>list.remove('b')),snapshot()]);
  out.push(['replace-missing',call(()=>list.replace('b','c')),snapshot()]);
  out.push(['replace-same',call(()=>list.replace('a','a')),snapshot()]);
  e.setAttribute('class','a b c');observer.takeRecords();
  out.push(['replace-existing',call(()=>list.replace('c','a')),snapshot()]);
  const log=[];
  out.push(['conversion',call(()=>list.add({toString(){log.push('first');return ''}},{toString(){log.push('second');throw Error('second')}})),log,snapshot()]);
  out.push(['errors',call(()=>list.contains()),call(()=>list.contains('')),call(()=>list.contains('x y')),call(()=>list.contains(Symbol())),call(()=>list.replace(' ',''))]);
  e.setAttribute('class','before');observer.takeRecords();
  out.push(['reentry',call(()=>list.add({toString(){e.setAttribute('class','changed');return 'new'}})),snapshot()]);
  const forwarded=[];Object.defineProperty(list,'value',{set(value){forwarded.push(value)},configurable:true});
  e.classList='via';out.push(['forwarded',forwarded,e.getAttribute('class')]);
  observer.disconnect();return out;
}
