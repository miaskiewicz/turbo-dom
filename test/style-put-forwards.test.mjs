import {test} from 'node:test';
import assert from 'node:assert/strict';
import {createEnvironment} from '../src/runtime/index.mjs';

for(const mode of ['chrome-158','spec'])test(`style assignment forwards to the same declaration in ${mode}`,()=>{
  const env=createEnvironment('<!doctype html>',{domConformance:mode});
  try {
    const element=env.document.createElement('div'),style=element.style;
    let conversions=0;
    element.style={toString(){conversions++;return 'color: red; background-color: green';}};
    assert.equal(conversions,1);
    assert.equal(element.style,style);
    assert.equal(style.color,'red');
    assert.equal(style.backgroundColor,'green');
    assert.equal(element.toggleAttribute('style'),false);
    assert.equal(element.hasAttribute('style'),false);
    assert.equal(style.color,'');
    assert.equal(element.style,style);
    const descriptor=Object.getOwnPropertyDescriptor(env.window.Element.prototype,'style');
    assert.throws(()=>descriptor.set.call({},'color: red'),TypeError);
  } finally {env.reset();}
});
