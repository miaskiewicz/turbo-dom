(async () => {
	const ns = "http://www.w3.org/2000/svg",
		root = document.createElementNS(ns, "svg"),
		rect = document.createElementNS(ns, "rect"),
		anim = document.createElementNS(ns, "animate");
	rect.setAttribute("x", "5");
	for (const [k, v] of Object.entries({
		attributeName: "x",
		from: "10",
		to: "110",
		dur: "20s",
		fill: "freeze",
	}))
		anim.setAttribute(k, v);
	rect.appendChild(anim);
	root.appendChild(rect);
	const unattached = root.getCurrentTime() === 0;
	document.body.appendChild(root);
	const tick = () => new Promise((resolve) => requestAnimationFrame(resolve));
	await tick();
	await tick();
	await tick();
	const before = root.getCurrentTime(),
		advanced = before > 0;
	root.pauseAnimations();
	const hold = root.getCurrentTime();
	await tick();
	await tick();
	const paused = root.getCurrentTime() === hold;
	root.setCurrentTime(1);
	const sought = root.getCurrentTime() === 1;
	root.unpauseAnimations();
	await tick();
	await tick();
	const resumed = root.getCurrentTime() > 1;
	root.remove();
	const detachedAt = root.getCurrentTime();
	await tick();
	await tick();
	const detached =
		root.getCurrentTime() > detachedAt && rect.x.animVal.value === 5;
	document.body.appendChild(root);
	const reattached = rect.x.animVal.value === 5;
	await tick();
	await tick();
	const reactivated = rect.x.animVal.value > 10;
	const shadowModes = [];
	for (const mode of ["open", "closed"]) {
		const host = document.createElement("div");
		document.body.appendChild(host);
		const shadow = host.attachShadow({ mode });
		const svg = document.createElementNS(ns, "svg"),
			shape = document.createElementNS(ns, "rect"),
			a = document.createElementNS(ns, "animate");
		shape.setAttribute("x", "5");
		for (const [k, v] of Object.entries({
			attributeName: "x",
			from: "10",
			to: "110",
			dur: "20s",
			fill: "freeze",
		}))
			a.setAttribute(k, v);
		shape.appendChild(a);
		svg.appendChild(shape);
		shadow.appendChild(svg);
		await tick();
		await tick();
		await tick();
		const advanced = svg.getCurrentTime() > 0 && shape.x.animVal.value > 10;
		host.remove();
		document.body.appendChild(host);
		const reattached = shape.x.animVal.value === 5;
		await tick();
		await tick();
		const reactivated = shape.x.animVal.value > 10;
		shadowModes.push(advanced && reattached && reactivated);
		host.remove();
	}
	const outer = document.createElement("div"),
		outerShadow = outer.attachShadow({ mode: "closed" }),
		inner = document.createElement("div");
	outerShadow.appendChild(inner);
	const innerShadow = inner.attachShadow({ mode: "closed" }),
		nested = document.createElementNS(ns, "svg"),
		nestedRect = document.createElementNS(ns, "rect"),
		nestedAnim = document.createElementNS(ns, "animate");
	nestedRect.setAttribute("x", "5");
	for (const [k, v] of Object.entries({
		attributeName: "x",
		from: "10",
		to: "110",
		dur: "20s",
		fill: "freeze",
	}))
		nestedAnim.setAttribute(k, v);
	nestedRect.appendChild(nestedAnim);
	nested.appendChild(nestedRect);
	innerShadow.appendChild(nested);
	document.body.appendChild(outer);
	await tick();
	await tick();
	await tick();
	const nestedStarted =
		nested.getCurrentTime() > 0 && nestedRect.x.animVal.value > 10;
	outer.remove();
	document.body.appendChild(outer);
	const nestedReset = nestedRect.x.animVal.value === 5;
	await tick();
	await tick();
	const nestedDetached =
		nestedStarted && nestedReset && nestedRect.x.animVal.value > 10;
	const frame = document.createElement("iframe");
	document.body.appendChild(frame);
	const foreign = frame.contentDocument,
		foreignHost = foreign.createElement("div");
	foreign.body.appendChild(foreignHost);
	const foreignShadow = foreignHost.attachShadow({ mode: "closed" }),
		foreignRoot = foreign.createElementNS(ns, "svg"),
		foreignRect = foreign.createElementNS(ns, "rect"),
		foreignAnim = foreign.createElementNS(ns, "animate");
	foreignRect.setAttribute("x", "5");
	for (const [k, v] of Object.entries({
		attributeName: "x",
		from: "10",
		to: "110",
		dur: "2s",
		fill: "freeze",
	}))
		foreignAnim.setAttribute(k, v);
	foreignRect.appendChild(foreignAnim);
	foreignRoot.appendChild(foreignRect);
	foreignShadow.appendChild(foreignRoot);
	foreignRoot.pauseAnimations();
	foreignRoot.setCurrentTime(1);
	const beforeAdoption = [
		foreignRoot.getCurrentTime(),
		foreignRect.x.animVal.value,
	];
	document.adoptNode(foreignHost);
	document.body.appendChild(foreignHost);
	const afterAdoption = [
		foreignRoot.getCurrentTime(),
		foreignRect.x.animVal.value,
	];
	foreignRoot.setCurrentTime(1);
	const afterReseek = [
		foreignRoot.getCurrentTime(),
		foreignRect.x.animVal.value,
	];
	const shadowAdoption = [beforeAdoption, afterAdoption, afterReseek];
	const container = document.createElement("div");
	document.body.appendChild(container);
	container.setHTMLUnsafe(
		'<div><template shadowrootmode="open"><svg><rect x="5"><animate attributeName="x" from="10" to="110" dur="20s"></animate></rect></svg></template></div>',
	);
	const declarativeRoot =
			container.firstElementChild.shadowRoot.firstElementChild,
		declarativeRect = declarativeRoot.firstElementChild;
	await tick();
	await tick();
	await tick();
	const declarative =
		declarativeRoot.getCurrentTime() > 0 &&
		declarativeRect.x.animVal.value > 10;
	const cloneHost = document.createElement("div"),
		cloneShadow = cloneHost.attachShadow({ mode: "open", clonable: true }),
		cloneRoot = document.createElementNS(ns, "svg"),
		cloneRect = document.createElementNS(ns, "rect"),
		cloneAnim = document.createElementNS(ns, "animate");
	cloneRect.setAttribute("x", "5");
	for (const [k, v] of Object.entries({
		attributeName: "x",
		from: "10",
		to: "110",
		dur: "20s",
	}))
		cloneAnim.setAttribute(k, v);
	cloneRect.appendChild(cloneAnim);
	cloneRoot.appendChild(cloneRect);
	cloneShadow.appendChild(cloneRoot);
	const clonedHost = cloneHost.cloneNode(true);
	document.body.appendChild(clonedHost);
	const clonedRoot = clonedHost.shadowRoot.firstElementChild,
		clonedRect = clonedRoot.firstElementChild;
	await tick();
	await tick();
	await tick();
	const cloned =
		clonedRoot.getCurrentTime() > 0 && clonedRect.x.animVal.value > 10;
	return {
		cloned,
		declarative,
		shadowAdoption,
		nestedDetached,
		shadowModes,
		unattached,
		advanced,
		paused,
		sought,
		resumed,
		detached,
		reattached,
		reactivated,
	};
})();
