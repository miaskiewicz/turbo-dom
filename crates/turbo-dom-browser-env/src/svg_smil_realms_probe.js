(() => {
	const ns = "http://www.w3.org/2000/svg";
	const frame = document.createElement("iframe");
	document.body.appendChild(frame);
	const child = frame.contentWindow;
	const foreignRoot = child.document.createElementNS(ns, "svg");
	const rect = child.document.createElementNS(ns, "rect");
	const anim = child.document.createElementNS(ns, "animate");
	rect.setAttribute("x", "5");
	rect.setAttribute("width", "10");
	rect.setAttribute("height", "10");
	for (const [name, value] of [
		["attributeName", "x"],
		["from", "10"],
		["to", "110"],
		["dur", "2s"],
		["fill", "freeze"],
	])
		anim.setAttribute(name, value);
	rect.appendChild(anim);
	foreignRoot.appendChild(rect);
	child.document.body.appendChild(foreignRoot);
	const parentRoot = document.createElementNS(ns, "svg");
	document.body.appendChild(parentRoot);
	parentRoot.pauseAnimations();
	parentRoot.setCurrentTime(0.5);
	SVGSVGElement.prototype.pauseAnimations.call(foreignRoot);
	SVGSVGElement.prototype.setCurrentTime.call(foreignRoot, 1);
	const length = rect.x.animVal;
	const before = [
		SVGSVGElement.prototype.getCurrentTime.call(foreignRoot),
		length.value,
		rect.getBBox().x,
		length instanceof child.SVGLength,
	];
	document.adoptNode(rect);
	parentRoot.appendChild(rect);
	const adopted = [
		rect.x.animVal === length,
		length.value,
		rect.getBBox().x,
		foreignRoot.getCurrentTime(),
	];
	frame.remove();
	const retired = [length.value, rect.getBBox().x];
	const frame2 = document.createElement("iframe");
	document.body.appendChild(frame2);
	const doc2 = frame2.contentDocument;
	doc2.adoptNode(parentRoot);
	doc2.body.appendChild(parentRoot);
	parentRoot.pauseAnimations();
	parentRoot.setCurrentTime(1);
	const movedRoot = [length.value, rect.getBBox().x];
	rect.remove();
	parentRoot.appendChild(rect);
	const movedReinsert = [length.value, rect.getBBox().x];
	parentRoot.setCurrentTime(1);
	const movedReseek = [length.value, rect.getBBox().x];
	return { before, adopted, retired, movedRoot, movedReinsert, movedReseek };
})();
