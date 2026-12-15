(() => {
	const out = [];
	for (const kind of [
		"input",
		"textarea",
		"checkbox",
		"option",
		"rangeText",
		"reset",
	]) {
		const host = document.createElement("form"),
			control = document.createElement(
				kind === "textarea"
					? "textarea"
					: kind === "option"
						? "select"
						: "input",
			);
		const id = "validity-owner-" + kind;
		control.id = id;
		control.required = true;
		host.append(control);
		document.body.append(host);
		let target = control;
		if (kind === "checkbox") {
			control.type = "checkbox";
			control.checked = true;
		} else if (kind === "option") {
			control.innerHTML =
				'<option value="">empty</option><option value="ok" selected>ok</option>';
			target = control.lastChild;
		} else control.value = "ok";
		if (kind === "reset") target = host;
		const before = document.querySelector("#" + id + ":valid") === control;
		const own = Object.getOwnPropertyDescriptor(target, "ownerDocument");
		let calls = 0;
		try {
			Object.defineProperty(target, "ownerDocument", {
				configurable: true,
				get() {
					calls++;
					throw Error("guest owner");
				},
			});
			if (kind === "checkbox") control.checked = false;
			else if (kind === "option") target.selected = false;
			else if (kind === "rangeText") control.setRangeText("", 0, 2, "end");
			else if (kind === "reset") host.reset();
			else control.value = "";
			out.push({
				kind,
				before,
				after: [
					control.validity.valid,
					document.querySelector("#" + id + ":valid") === control,
					document.querySelector("#" + id + ":invalid") === control,
				],
				calls,
			});
		} finally {
			if (own) Object.defineProperty(target, "ownerDocument", own);
			else delete target.ownerDocument;
			host.remove();
		}
	}
	return out;
})();
