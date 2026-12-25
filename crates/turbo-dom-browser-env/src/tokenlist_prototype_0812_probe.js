(() => {
  const element=document.createElement('div');element.className='a';const list=element.classList;
  let zero=0,ninetyNine=0;
  const prototype=Object.create(Object.getPrototypeOf(list));
  Object.defineProperty(prototype,'0',{get(){zero++;return 'ancestor-zero';},configurable:true});
  Object.defineProperty(prototype,'99',{get(){ninetyNine++;return 'ancestor-99';},configurable:true});
  Object.setPrototypeOf(list,prototype);
  const read=()=>({zero:list[0],ninetyNine:list[99],hasZero:0 in list,has99:99 in list,ownZero:Object.hasOwn(list,'0'),own99:Object.hasOwn(list,'99'),item99:list.item(99),hits:[zero,ninetyNine]});
  const rows=[{route:'supported',...read()}];
  element.className='';rows.push({route:'empty',...read()});
  element.className='new';rows.push({route:'supported-again',...read()});
  const owner=document.createElement('div');owner.className='token';const tokens=owner.classList;
  for(const key of ['0','2']){
    const receiver={};const value=Reflect.set(tokens,key,'receiver',receiver);
    rows.push({route:'receiver',key,value,owns:Object.hasOwn(receiver,key),received:receiver[key]??null,token:tokens[0]});
  }
  return JSON.stringify(rows);
})()
