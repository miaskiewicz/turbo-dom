const rows = [];
function record() {
  rows.push(document.elementsFromPoint(10, 10).map(element => element.id || element.tagName));
}
d.showModal();
p.showPopover();
record();
p.hidePopover();
d.close();
p.showPopover();
d.showModal();
record();
d.close();
d.showModal();
record();
document.body.textContent = JSON.stringify(rows);
