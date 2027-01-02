(() => {
  const rows=[];
  for (const length of [1048577,8388608]) {
    const head='<!doctype html><!--',tail='--><?p \ud83d\ude00\ud800?><body><div a="\ud83e\udd17\udc00">\ud83d\ude42\ud800</div><template><?q \ud800\ud83d\ude00?></template>';
    const source=head+'a'.repeat(length-head.length-tail.length)+tail;
    const doc=new DOMParser().parseFromString(source,'text/html');
    const div=doc.querySelector('div'), template=doc.querySelector('template');
    rows.push({length,commentLength:doc.childNodes[1].length,pi:doc.childNodes[2].data,attribute:div.getAttribute('a'),text:div.textContent,template:template.content.firstChild.data});
  }
  return JSON.stringify(rows);
})()
