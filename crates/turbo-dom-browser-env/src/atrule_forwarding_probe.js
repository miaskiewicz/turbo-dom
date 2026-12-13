(() => {
	const sheet = new CSSStyleSheet();
	sheet.replaceSync(
		'@keyframes x{from{color:red}} @font-face{font-family:x;src:url(x)} @page test{margin:0; @top-left{content:"x"}}',
	);
	const rules = sheet.cssRules;
	return [rules[0].cssRules[0], rules[1], rules[2], rules[2].cssRules[0]].map(
		(rule) => {
			const descriptor = Object.getOwnPropertyDescriptor(
				Object.getPrototypeOf(rule),
				"style",
			);
			const target = rule.style;
			const marker = {
				toString() {
					throw new Error("converted early");
				},
			};
			let received = [];
			Object.defineProperty(target, "cssText", {
				configurable: true,
				set(value) {
					received.push(
						value === marker
							? "object"
							: typeof value === "symbol"
								? "symbol"
								: value === null
									? "null"
									: value,
					);
				},
			});
			const outcomes = [];
			for (const value of [marker, Symbol("x"), null, "color:red"]) {
				try {
					rule.style = value;
					outcomes.push("ok");
				} catch (error) {
					outcomes.push(error.name);
				}
			}
			return {
				type: rule.constructor.name,
				setter: typeof descriptor.set,
				received,
				outcomes,
			};
		},
	);
})();
