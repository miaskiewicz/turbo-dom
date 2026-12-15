(() => {
	const out = [];
	const form = document.createElement("form");
	const pattern = document.createElement("input");
	pattern.pattern = "[a-z]+";
	pattern.value = "123";
	form.append(pattern);
	document.body.append(form);
	const required = document.createElement("input");
	required.required = true;
	const number = document.createElement("input");
	number.type = "number";
	number.value = "0.5";
	const date = document.createElement("input");
	date.type = "date";
	date.min = "2021-01-01";
	date.value = "2020-01-01";
	const replace = (object, key, value, observe) => {
		const original = object[key];
		let calls = 0;
		try {
			object[key] = (...args) => {
				calls++;
				return value(...args);
			};
			const answer = observe();
			out[out.length] = { key, answer, calls };
		} finally {
			object[key] = original;
		}
	};
	replace(
		globalThis,
		"RegExp",
		() => ({ test: () => true }),
		() => [pattern.validity.patternMismatch, pattern.checkValidity()],
	);
	replace(
		Object,
		"values",
		() => [],
		() => [
			required.validity.valid,
			required.checkValidity(),
			required.matches(":valid"),
		],
	);
	replace(
		Object,
		"fromEntries",
		() => ({}),
		() => [required.validity.valueMissing, required.validity.valid],
	);
	replace(
		RegExp.prototype,
		"exec",
		() => null,
		() => [
			pattern.validity.patternMismatch,
			number.validity.stepMismatch,
			date.validity.rangeUnderflow,
		],
	);
	replace(
		RegExp.prototype,
		"test",
		() => true,
		() => [pattern.validity.patternMismatch, pattern.checkValidity()],
	);
	for (const key of ["some", "find", "filter", "map", "reverse"]) {
		replace(
			Array.prototype,
			key,
			() => [],
			() => [pattern.validity.patternMismatch, form.checkValidity()],
		);
	}
	replace(
		String.prototype,
		"toLowerCase",
		() => "hidden",
		() => [required.willValidate, required.validity.valueMissing],
	);
	replace(
		Number,
		"isFinite",
		() => false,
		() => [number.validity.stepMismatch, date.validity.rangeUnderflow],
	);
	replace(
		Math,
		"round",
		() => 0,
		() => number.validity.stepMismatch,
	);
	replace(
		Math,
		"abs",
		() => 0,
		() => number.validity.stepMismatch,
	);
	replace(
		Date.prototype,
		"getUTCFullYear",
		() => 0,
		() => date.validity.rangeUnderflow,
	);
	form.remove();
	return out;
})();
