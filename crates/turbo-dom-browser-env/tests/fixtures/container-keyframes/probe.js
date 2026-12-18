(() => {
 const groups = ["@import url('/possible-keyframes.css');", "@container(min-width:1px){@keyframes missing{to{opacity:1}}}"];
 const rows = groups.map(group => {document.body.innerHTML=`<style>${group}#target{animation:missing 1s}</style><div id=target></div>`; const target=document.getElementById('target'); return {group, animationName:getComputedStyle(target).animationName, animations:target.getAnimations().map(a=>({name:a.animationName, frames:a.effect.getKeyframes()}))};});
 return {fixtureHtml:document.body.innerHTML,cases:[],xmlCases:[],rows};
})()
