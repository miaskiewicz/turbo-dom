(function ({a,b}) {
  const mark=n=>[n.constructor===a.Text,n.constructor===b.Text,Object.getPrototypeOf(n)===a.Text.prototype,Object.getPrototypeOf(n)===b.Text.prototype,n.ownerDocument===b.document];
  const e=a.document.createElement('div'); b.document.adoptNode(e); e.append('append'); const append=mark(e.firstChild);
  e.innerHTML='html';const innerHTML=mark(e.firstChild);
  e.textContent='text';const textContent=mark(e.firstChild);
  const t=a.document.createElement('template');b.document.adoptNode(t);t.innerHTML='template';const template=mark(t.content.firstChild);
  const r=a.document.createRange();r.selectNodeContents(e);const fragment=r.createContextualFragment('range');const contextual=mark(fragment.firstChild);
  const x=Reflect.construct(a.Text,['reflect'],b.Text);const crossClone=mark(x.cloneNode());const crossSplit=mark(x.splitText(1));
  const host=a.document.createElement('div');b.document.adoptNode(host);
  const shadow=host.attachShadow({mode:'closed'});shadow.append('shadow');const shadowAppend=mark(shadow.firstChild);
  shadow.innerHTML='markup';const shadowMarkup=mark(shadow.firstChild);
  return {append,innerHTML,textContent,template,contextual,crossClone,crossSplit,shadowAppend,shadowMarkup};
});
