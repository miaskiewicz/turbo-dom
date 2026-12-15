// Reviewed fixtures run in the runtime's actual Node realm. The Window proxy
// remains distinct from the host global, so this is not browser-global parity.
export const SAME_REALM_CUSTOM_PROOF='same-realm-custom-assertion-v1';
export const SAME_REALM_EVENT_MODEL='npm-event-node-realm-v1';
export const SAME_REALM_EVENT_EVIDENCE=Object.freeze({model:SAME_REALM_EVENT_MODEL,runtimeErrorRealm:'node-main',windowIsGlobal:false,foreignErrorAssertion:'captured-failure',assertionSentinel:'captured-failure',listenerSentinel:'captured-failure',scope:'provisional'});
export const SAME_REALM_SIGNAL_EVIDENCE=Object.freeze({...SAME_REALM_EVENT_EVIDENCE,abortProvider:'runtime-abort-algorithms-v1',listenerGuard:'positive-listener-controls-v1'});
export const SAME_REALM_EVENT_SOURCES=Object.freeze({
  'dom/events/AddEventListenerOptions-signal.any.js':Object.freeze({sha256:'26d439086c069f05f930ee3a3fda181e0034b489a89a7031696106cbdd97bc4c',count:11,namesSha256:'b910a562af2187e5682ba56f5d45b1d239848e505744df69ab0c84b235ed7fa0',generatedScript:true}),
  'dom/nodes/CharacterData-appendData.html':Object.freeze({sha256:'128b9216f18e8a8703b91e9d844c41643b41058e1bb2679909d119e9a86b8447',count:14,namesSha256:'66a1c627f840ef41c96d7d1b0dde3288a3d8c030a8233c5d52d45f17629eecf3'}),
  'dom/nodes/CharacterData-substringData.html':Object.freeze({sha256:'c24866e8283234ff9069b277cbdd2ab193e2a21b8139e0c21c757605fdfaedaa',count:28,namesSha256:'4b1fdb56df16a36bd5ef27813bb1044f9f17af2196f3242a1d5c5454b3dff83a'}),
  'dom/ranges/Range-comparePoint-2.html':Object.freeze({sha256:'0070855ad9d02766f846db8b80e44d91cdf9fdf1824f9d6ea5e199b4dc3e3efd',count:3,namesSha256:'af7025b81761be863486371cdb9a0a972d5f07c37ed5a53f021f926c16282b44'}),
  'dom/ranges/Range-intersectsNode-binding.html':Object.freeze({sha256:'9cafe5759d66802292e50727ce2e7d7b15903debc594c43977489d3481916c38',count:1,namesSha256:'a13eff192d7e33f2423171e7814e12160a92fffbd09679a9aff61d2764857ccb'}),
  'dom/ranges/StaticRange-constructor.html':Object.freeze({sha256:'3d2414e33a541ab0c8f899cf8f664983e84d3a6d211486b3f4cb0157e4e46bc0',count:17,namesSha256:'58b98d0a4b5bf56d6b265bdbe9d8a9b4a0c4f926c12ef0d7eceaf1647eccc2c7'}),
  'dom/traversal/TreeWalker-acceptNode-filter.html':Object.freeze({sha256:'e30b0c4908136a4a6367e36fa80ea8fa1b7662df00b734816aa7c4f03eb0633c',count:14,namesSha256:'e9179dc1cb9f052275f02724a451c61a42e32a2418d70378876266c8f88545d6',helpers:Object.freeze({'dom/traversal/support/assert-node.js':'f0acc4e2b3b9b154a586126d25889c727c2b2f4118478d9359016255ce771096'})}),
  'dom/events/Event-constructors.any.js':Object.freeze({sha256:'860c64f2813cc3e31547aeb49f0a56ec9dde1e1bdfe0a4be7d94155bfbc1028b',count:14,namesSha256:'c1cb93cd000a7971dc276872fbac99880fd6fb28c7b29553217cb4b15c4f562a',generatedTitle:'Event constructors'}),
  'dom/events/CustomEvent.html':Object.freeze({sha256:'4aaf8d6fdedafb2522239727d463734e0053546f858dd346c643ef83936d7bf5',count:3,namesSha256:'e42eb2c9d182e9079ff95097a48270028ae069aa63a0a184876ebd557b6109be',customSentinel:true}),
  'dom/events/Event-initEvent.html':Object.freeze({sha256:'053c70ec17a994c038eb91f11952258a9198aa823fd9af0b439aad3b457287c2',count:12,namesSha256:'a0591590255b34f3a1d7186a352074bec9662488b26745cdc4f4d862d5e08cd2'}),
  'dom/events/Event-subclasses-constructors.html':Object.freeze({sha256:'a8f6483d991ba5e6cefef9e7a3e599d04c4855a8ba93633992e83c4ac2ae7e98',count:49,namesSha256:'a312881c71570c9f57f031731cafe199cbf3bf11b78f8a46ca540216787091f6'}),
});
export const SAME_REALM_HARNESS='7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa';
export const SAME_REALM_REPORTER='3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae';
export function validSameRealmResources(file,resources) {
  const source=SAME_REALM_EVENT_SOURCES[file];
  const expected={[file]:source?.sha256,'resources/testharness.js':SAME_REALM_HARNESS,'resources/testharnessreport.js':SAME_REALM_REPORTER,...source?.helpers};
  return !!source && Object.keys(resources).length===Object.keys(expected).length && Object.entries(expected).every(([key,hash])=>resources[key]===hash);
}
export function validSameRealmEvidence(host) {
  return host?.model===SAME_REALM_EVENT_MODEL && host?.runtimeErrorRealm==='node-main' && host?.windowIsGlobal===false && host?.foreignErrorAssertion==='captured-failure' && host?.assertionSentinel==='captured-failure' && host?.listenerSentinel==='captured-failure' && host?.scope==='provisional';
}
