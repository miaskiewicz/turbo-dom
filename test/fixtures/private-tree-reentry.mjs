import {Document,Node} from '../../src/runtime/dom.mjs';
const d=new Document(),old=d.createElement('old'),a=d.createElement('a'),dest=d.createElement('b');old.append(a);let calls=0;
Object.defineProperty(old,'ownerDocument',{get(){if(++calls===1)a.append(dest);return d;}});
let error=null;try{Node.prototype.insertBefore.call(dest,a,null);}catch(e){error=e.name;}
const parent=Object.getOwnPropertyDescriptor(Node.prototype,'parentNode').get;
process.stdout.write(JSON.stringify({error,calls,detached:parent.call(a)===null,destinationInside:a.contains(dest)}));
