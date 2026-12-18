const MATCH_VALUE_OPS = {
  __proto__:null,
  equals: (v, t) => v === t,
  prefix: (v, t) => t !== '' && v.startsWith(t),
  suffix: (v, t) => t !== '' && v.endsWith(t),
  substr: (v, t) => t !== '' && v.includes(t),
  includes: (v, t) => t !== '' && !/\s/.test(t) && v.split(/[ \t\n\r\f]+/).includes(t),
  dash: (v, t) => v === t || v.startsWith(t + '-'),
};
export function matchAttributeValue(operation, got, wanted, ci) {
  if(operation==='present') return true;
  const value=ci ? got.toLowerCase() : got, target=ci ? wanted.toLowerCase() : wanted;
  return (MATCH_VALUE_OPS[operation] || MATCH_VALUE_OPS.dash)(value,target);
}
