// CSS whitespace, escaped spaces and nonbreaking-space identifiers.
(async () => JSON.stringify((() => {
  const rows=[];
  for(const field of ['fallback','speakAs']) for(const value of ['\u00a0foo','foo\u00a0','\u00a0','foo\\ ','a\\;b',' foo ','inherit','a b']) {
    const style=document.createElement('style');style.textContent='@counter-style example {system:cyclic; symbols:"a"}';document.head.append(style);
    const rule=style.sheet.cssRules[0];rule[field]=value;
    rows.push(['setter',field,value,rule[field],rule.cssText]);style.remove();
  }
  for(const body of ['fallback:foo\\ ','speak-as:foo\\ ','system:extends \u00a0foo','symbols:foo\\ ','prefix:\u00a0foo','fallback:foo\u00a0','fallback:a\\;b','symbols:a\\;b']) {
    const style=document.createElement('style');style.textContent='@counter-style example {'+body+'}';document.head.append(style);
    const rule=style.sheet.cssRules[0];rows.push(['initial',body,rule.cssText]);style.remove();
  }
  return rows;
})()))()
