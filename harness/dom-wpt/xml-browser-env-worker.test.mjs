import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import { xmlScriptText, scriptsForXml } from './xml-browser-env-worker.mjs';
test('XML scripts preserve CDATA and decode text entities once',()=>{
  assert.equal(xmlScriptText('//<![CDATA[\nif (a < b && x) {}\n]]>\n//'), '//\nif (a < b && x) {}\n\n//');
  assert.equal(xmlScriptText('a &lt; b &amp;&amp; x &amp;lt; &#65; &#x42;'), 'a < b && x &lt; A B');
  assert.throws(()=>xmlScriptText('&unknown;'));
  assert.throws(()=>xmlScriptText('<script>'));
  assert.throws(()=>xmlScriptText('<![CDATA[unfinished'));
});

test('self-closing XML scripts remain tracked resources',()=>{
  const blocks=scriptsForXml('<script src="/resources/testharness.js"></script><script src="helper.js"/><script><![CDATA[test(()=>{})]]></script>');
  assert.deepEqual(blocks,[{source:'/resources/testharness.js',inline:''},{source:'helper.js',inline:''},{source:null,inline:'test(()=>{})'}]);
});
test('SVG XHTML script prefix retains source and CDATA boundaries',()=>{
  const source='<svg xmlns:h="http://www.w3.org/1999/xhtml"><h:script src="/resources/testharness.js"/><h:script><![CDATA[test(()=>{})]]></h:script></svg>';
  assert.deepEqual(scriptsForXml(source),[{source:'/resources/testharness.js',inline:''},{source:null,inline:'test(()=>{})'}]);
  assert.throws(()=>scriptsForXml(source.replace('http://www.w3.org/1999/xhtml','urn:other')));
});
