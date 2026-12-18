d.showModal();
p.showPopover();
document.body.textContent = JSON.stringify([
  getComputedStyle(d, '::backdrop').backgroundColor,
  getComputedStyle(p, '::backdrop').backgroundColor,
]);
