(() => {
	const out = [];
	for (const shadow of [false, true]) {
		const form = document.createElement("form"),
			input = document.createElement("input");
		input.required = true;
		form.append(input);
		document.body.append(form);
		const observed = [];
		let calls = 0;
		input.addEventListener("invalid", (event) => {
			observed.push({
				target: event.target === input,
				bubbles: event.bubbles,
				cancelable: event.cancelable,
				trusted: event.isTrusted,
			});
			event.preventDefault();
		});
		const own = Object.getOwnPropertyDescriptor(input, "ownerDocument");
		try {
			if (shadow)
				Object.defineProperty(input, "ownerDocument", {
					configurable: true,
					get() {
						calls++;
						throw Error("guest invalid owner");
					},
				});
			out.push({
				shadow,
				check: input.checkValidity(),
				report: input.reportValidity(),
				form: form.checkValidity(),
				observed,
				calls,
			});
		} finally {
			if (own) Object.defineProperty(input, "ownerDocument", own);
			else delete input.ownerDocument;
			form.remove();
		}
	}
	return out;
})();
