// This fixture only checks default inactive state, without input or focus.
export const ACTIVE_SOURCE = 'dom/nodes/Element-matches-active-pseudo-class.html';
export const ACTIVE_SHA256 = '918358303ef470a934793a3275771900d6884cc8ca88bd5cf8a946fa98e16bd9';
export function validActiveSource(file, resources) { return file !== ACTIVE_SOURCE || resources[file] === ACTIVE_SHA256; }

export const CASES = Object.freeze([]);
