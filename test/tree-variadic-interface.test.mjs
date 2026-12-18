import test from 'node:test';
import assert from 'node:assert/strict';
import {Document} from '../src/runtime/dom.mjs';

test('variadic mixin methods reject cross-interface receivers before conversion', () => {
  const doc=new Document(),element=doc.createElement('p'),text=doc.createTextNode(''),comment=doc.createComment(''),doctype=doc.implementation.createDocumentType('html','',''),fragment=doc.createDocumentFragment();
  const cases=[
    [element,['before','after','replaceWith'],[text,comment,doctype,fragment,doc]],
    [text,['before','after','replaceWith'],[element,doctype,fragment,doc]],
    [doctype,['before','after','replaceWith'],[element,text,comment,fragment,doc]],
    [element,['append','prepend'],[text,comment,doctype,fragment,doc]],
    [fragment,['append','prepend'],[element,text,comment,doctype,doc]],
    [doc,['append','prepend'],[element,text,comment,doctype,fragment]],
  ];let calls=0;
  for(const [source,names,receivers] of cases)for(const name of names) {
    for(const receiver of receivers) assert.throws(()=>source[name].call(receiver,{toString(){calls++;return 'x';}}),TypeError);
    assert.doesNotThrow(()=>source[name].call(source));
  }
  assert.equal(calls,0);
});
test('variadic mixin brands admit genuine subclass receivers', () => {
  const doc=new Document(),text=doc.createTextNode(''),comment=doc.createComment(''),host=doc.createElement('div'),shadow=host.attachShadow({mode:'closed'});
  assert.doesNotThrow(()=>text.before.call(comment));
  assert.doesNotThrow(()=>doc.createDocumentFragment().append.call(shadow));
});
