// Synchronous generated Window fixtures. Worker and query variants are not approved.
export const CASES = Object.freeze([
  {
    path: 'dom/nodes/Document-cloneNode-base-url-xml.window.js',
    support: { npm:'unreviewed', browserEnv:'reviewed', chrome:'reviewed' },
    reason: 'Synchronous DOMParser clone checks use the same authored XML and absolute base URL; preserve Chrome failures.',
  },
  {
    path: 'dom/nodes/Document-createEvent-touchevent.window.js',
    support: { npm:'unreviewed', browserEnv:'reviewed', chrome:'reviewed' },
    reason: 'Synchronous feature-dependent check; reviewed pinned Chrome and native hosts both have ontouchstart absent.',
  },
]);
