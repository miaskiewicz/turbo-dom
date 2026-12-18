// Exact generated Window pages whose sole unnamed WPT test uses the page title.
export const TITLE_SOURCES=Object.freeze({
 'dom/events/Event-isTrusted.any.js':Object.freeze({title:'Event-isTrusted',sha256:'73925cca5b100206b4070406e0666fa8516373af4a0285132af1fc40d5880084'}),
 'dom/events/Event-dispatch-listener-order.window.js':Object.freeze({title:'Event-dispatch-listener-order',sha256:'9154fe480941d2e9e283fb2db1dbff3453c740f48cd4172cef88de8c0466f3e7'}),
});
export const titleFor=file=>TITLE_SOURCES[file]?.title;
export const validTitleResources=(file,resources)=>!!TITLE_SOURCES[file]&&!!resources&&Object.keys(resources).length===3&&resources[file]===TITLE_SOURCES[file].sha256&&resources['resources/testharness.js']==='7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa'&&resources['resources/testharnessreport.js']==='3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae';
export const titleEvidence=file=>({model:'pinned-generated-title',title:titleFor(file),assertion:'captured-wpt-failure'});
export const validTitleEvidence=(file,host)=>!!titleFor(file)&&host?.model==='pinned-generated-title'&&host.title===titleFor(file)&&host.assertion==='captured-wpt-failure';
export const TITLE_SENTINEL=`test(function(){assert_equals(1,2,'generated title assertion sentinel')},'__wpt_title_sentinel__')`;
export function consumeTitleSentinel(results,before) {
 if(results.length!==before+1)return false;
 const row=results[before];
 if(row.name!=='__wpt_title_sentinel__'||row.status!==1||row.message!=='assert_equals: generated title assertion sentinel expected 2 but got 1')return false;
 results.splice(before,1);return true;
}
