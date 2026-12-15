// Reviewed fixtures run in the runtime's actual Node realm. The Window proxy
// remains distinct from the host global, so this is not browser-global parity.
export const SAME_REALM_EVENT_MODEL='npm-event-node-realm-v1';
export const SAME_REALM_EVENT_EVIDENCE=Object.freeze({model:SAME_REALM_EVENT_MODEL,runtimeErrorRealm:'node-main',windowIsGlobal:false,foreignErrorAssertion:'captured-failure',assertionSentinel:'captured-failure',listenerSentinel:'captured-failure',scope:'provisional'});
export const SAME_REALM_EVENT_SOURCES=Object.freeze({
  'dom/nodes/CharacterData-appendData.html':Object.freeze({sha256:'128b9216f18e8a8703b91e9d844c41643b41058e1bb2679909d119e9a86b8447',count:14,namesSha256:'66a1c627f840ef41c96d7d1b0dde3288a3d8c030a8233c5d52d45f17629eecf3'}),
  'dom/nodes/CharacterData-substringData.html':Object.freeze({sha256:'c24866e8283234ff9069b277cbdd2ab193e2a21b8139e0c21c757605fdfaedaa',count:28,namesSha256:'4b1fdb56df16a36bd5ef27813bb1044f9f17af2196f3242a1d5c5454b3dff83a'}),
  'dom/events/Event-initEvent.html':Object.freeze({sha256:'053c70ec17a994c038eb91f11952258a9198aa823fd9af0b439aad3b457287c2',count:12,namesSha256:'a0591590255b34f3a1d7186a352074bec9662488b26745cdc4f4d862d5e08cd2'}),
  'dom/events/Event-subclasses-constructors.html':Object.freeze({sha256:'a8f6483d991ba5e6cefef9e7a3e599d04c4855a8ba93633992e83c4ac2ae7e98',count:49,namesSha256:'a312881c71570c9f57f031731cafe199cbf3bf11b78f8a46ca540216787091f6'}),
});
export const SAME_REALM_HARNESS='7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa';
export const SAME_REALM_REPORTER='3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae';
export function validSameRealmResources(file,resources) {
  const source=SAME_REALM_EVENT_SOURCES[file];
  return !!source && Object.keys(resources).length===3 && resources[file]===source.sha256 && resources['resources/testharness.js']===SAME_REALM_HARNESS && resources['resources/testharnessreport.js']===SAME_REALM_REPORTER;
}
export function validSameRealmEvidence(host) {
  return host?.model===SAME_REALM_EVENT_MODEL && host?.runtimeErrorRealm==='node-main' && host?.windowIsGlobal===false && host?.foreignErrorAssertion==='captured-failure' && host?.assertionSentinel==='captured-failure' && host?.listenerSentinel==='captured-failure' && host?.scope==='provisional';
}
