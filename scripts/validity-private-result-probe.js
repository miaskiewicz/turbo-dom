(() => {
	const out = [];
	const form = document.createElement("form"),
		fieldset = document.createElement("fieldset"),
		input = document.createElement("input");
	input.required = true;
	fieldset.append(input);
	form.append(fieldset);
	document.body.append(form);
	const state = input.validity,
		prototype = Object.getPrototypeOf(state);
	for (const key of ["valid", "valueMissing"]) {
		const descriptor = Object.getOwnPropertyDescriptor(prototype, key);
		let calls = 0;
		try {
			Object.defineProperty(prototype, key, {
				...descriptor,
				get() {
					calls++;
					return key === "valid";
				},
			});
			out.push({
				key,
				answer: [
					input.checkValidity(),
					input.matches(":valid"),
					form.checkValidity(),
					form.matches(":valid"),
					fieldset.matches(":valid"),
				],
				calls,
			});
		} finally {
			Object.defineProperty(prototype, key, descriptor);
		}
	}
	Object.defineProperty(state, "valid", { configurable: true, value: true });
	out.push({
		key: "own valid",
		answer: [input.checkValidity(), input.matches(":valid")],
	});
	delete state.valid;
	const select = document.createElement("select");
	select.required = true;
	select.setAttribute("size", "1");
	const option = document.createElement("option");
	option.value = "";
	option.selected = true;
	select.append(option);
	const before = [select.validity.valueMissing, select.checkValidity()],
		NativeNumber = globalThis.Number;
	let calls = 0;
	try {
		globalThis.Number = function () {
			calls++;
			return 2;
		};
		out.push({
			key: "Number",
			before,
			answer: [select.validity.valueMissing, select.checkValidity()],
			calls,
		});
	} finally {
		globalThis.Number = NativeNumber;
	}
	form.remove();
	return out;
})();
