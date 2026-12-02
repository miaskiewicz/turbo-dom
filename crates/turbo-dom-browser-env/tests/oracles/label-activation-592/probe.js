function labelActivationCase(name) {
	document.body.innerHTML =
		"<label id=l><input id=c type=checkbox><span id=t><b id=n>text</b></span></label>";
	const get = (id) => document.getElementById(id);
	let target = "t";
	const init = { bubbles: true, cancelable: true };
	if (name === "explicit" || name === "retarget" || name === "reentry")
		document.body.innerHTML =
			"<label id=l for=c><span id=t>text</span></label><input id=c type=checkbox><input id=d type=checkbox>";
	if (name === "nested") target = "n";
	if (
		name === "label" ||
		name === "label-nonbubbling" ||
		name === "disabled-label" ||
		name === "generic-label"
	)
		target = "l";
	if (name === "control") target = "c";
	if (name === "nonbubbling" || name === "label-nonbubbling")
		init.bubbles = false;
	if (name === "disabled" || name === "disabled-label")
		get("c").disabled = true;
	if (name === "fieldset") {
		const fieldset = document.createElement("fieldset");
		fieldset.disabled = true;
		get("c").replaceWith(fieldset);
		fieldset.appendChild(
			Object.assign(document.createElement("input"), {
				id: "c",
				type: "checkbox",
			}),
		);
	}
	const interactive = {
		link: ["a", "href", "#"],
		button: ["button", "type", "button"],
		select: ["select"],
		textarea: ["textarea"],
		media: ["video", "controls", ""],
		image: ["img", "usemap", "#m"],
		details: ["details"],
		plainAnchor: ["a"],
	};
	if (interactive[name]) {
		const [tag, attr, value] = interactive[name];
		const node = document.createElement(tag);
		node.id = "i";
		if (attr) node.setAttribute(attr, value);
		get("t").replaceWith(node);
		node.appendChild(
			Object.assign(document.createElement("span"), {
				id: "t",
				textContent: "text",
			}),
		);
	}
	const c = get("c"),
		l = get("l"),
		t = get(target),
		log = [];
	for (const type of ["click", "input", "change"])
		c.addEventListener(type, (event) => {
			log.push([type, c.checked]);
			if (name === "cancel-control" && type === "click") event.preventDefault();
		});
	t.addEventListener("click", (event) => {
		log.push(["target", c.checked]);
		if (name === "cancel-target") event.preventDefault();
		if (name === "stop") event.stopPropagation();
		if (name === "remove") t.remove();
		if (name === "retarget") l.htmlFor = "d";
	});
	l.addEventListener("click", (event) => {
		if (event.target !== c) log.push(["label", c.checked]);
		if (name === "cancel-label") event.preventDefault();
	});
	if (name === "reentry") c.addEventListener("click", () => l.click());
	if (name === "focus-disabled")
		c.addEventListener("focus", () => {
			c.disabled = true;
		});
	const event = name.startsWith("generic")
		? new Event("click", init)
		: new MouseEvent("click", init);
	const result = t.dispatchEvent(event);
	return {
		name,
		checked: c.checked,
		otherChecked: !!get("d")?.checked,
		log,
		result,
		active: document.activeElement?.id || "",
	};
}
