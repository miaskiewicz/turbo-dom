const rect = id => {
  const box = document.getElementById(id).getBoundingClientRect();
  return [box.x, box.y, box.width, box.height];
};
const result = { parent: rect('parent'), child: rect('child'), hit: document.elementsFromPoint(46, 21).map(element => element.id || element.tagName) };
document.body.textContent = JSON.stringify(result);
