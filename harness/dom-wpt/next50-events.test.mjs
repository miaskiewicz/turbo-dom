import test from 'node:test';
import assert from 'node:assert/strict';
import { validNext50EventHost, consumeNext50EventSentinel } from './next50-events.mjs';

const click = 'dom/events/Event-dispatch-click.html';
const npm = () => ({file:click, clock:'node-real', windowHost:{model:'npm-next50-native-node-realm', windowIsGlobal:false, listenerAssertion:'captured-wpt-failure'}, navigationHost:{model:'same-document-javascript-url-eval', authority:'npm-runtime-navigation-callback'}});
const native = () => ({file:click, clock:'virtual', listenerAssertion:'captured-wpt-failure', navigationHost:{model:'same-document-javascript-url-eval', authority:'probe-host-internals'}});

test('next50 event hosts reject missing and forged listener or navigation receipts', () => {
  for (const [engine, make] of [['npm',npm], ['browserEnv',native]]) {
    assert.equal(validNext50EventHost(engine,make()),true);
    const missing=make();delete missing.navigationHost;assert.equal(validNext50EventHost(engine,missing),false);
    const wrong=make();wrong.navigationHost.authority='fixture';assert.equal(validNext50EventHost(engine,wrong),false);
    const noListener=make();if(engine==='npm')delete noListener.windowHost.listenerAssertion;else delete noListener.listenerAssertion;
    assert.equal(validNext50EventHost(engine,noListener),false);
    const wrongClock=make();wrongClock.clock='fixture';assert.equal(validNext50EventHost(engine,wrongClock),false);
    const timeout={file:click,outcome:'timeout'};assert.equal(validNext50EventHost(engine,timeout),false);
  }
  const alias=npm();alias.windowHost.windowIsGlobal=true;assert.equal(validNext50EventHost('npm',alias),false);
  assert.equal(validNext50EventHost('chrome',{file:click}),true);
  assert.equal(validNext50EventHost('npm',{file:'dom/events/old-case.html'}),true);
});

test('listener proof consumes only one exact failing private row', () => {
  const row=()=>({name:'__next50_listener_assertion',status:1,message:'assert_unreached: next50 listener proof Reached unreachable code'});
  const rows=[{name:'authored',status:0},row()];assert.equal(consumeNext50EventSentinel(rows),true);assert.deepEqual(rows,[{name:'authored',status:0}]);
  for(const rows of [[],[row(),row()],[{...row(),status:0}],[{...row(),message:'wrong'}]])assert.equal(consumeNext50EventSentinel(rows),false);
});
