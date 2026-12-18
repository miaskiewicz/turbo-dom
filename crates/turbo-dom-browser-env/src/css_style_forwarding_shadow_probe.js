(() => {
	const sheet = new CSSStyleSheet();
	sheet.replaceSync(
		"div{color:red;& span{}background:blue} @keyframes x{from{color:red}} @page{margin:0;@top-left{color:red}}",
	);
	const rules = [
		sheet.cssRules[0],
		sheet.cssRules[0].cssRules[1],
		sheet.cssRules[1].cssRules[0],
		sheet.cssRules[2],
		sheet.cssRules[2].cssRules[0],
	];
	const nativeSet = Reflect.set;
	Reflect.set = () => {
		throw new Error("poisoned Reflect.set");
	};
	try {
		return rules.map((rule) => {
			const setter = Object.getOwnPropertyDescriptor(
				Object.getPrototypeOf(rule),
				"style",
			).set;
			const original = rule.style;
			const marker = {
				toString() {
					throw new Error("converted");
				},
			};
			const seen = [];
			Object.defineProperty(original, "cssText", {
				configurable: true,
				set(value) {
					seen.push(value === marker ? "original-object" : "original-other");
				},
			});
			const target = {
				set cssText(value) {
					seen.push(
						value === marker
							? "shadow-object"
							: typeof value === "symbol"
								? "shadow-symbol"
								: "shadow-other",
					);
				},
			};
			Object.defineProperty(rule, "style", {
				configurable: true,
				get() {
					seen.push("get");
					return target;
				},
			});
			const invalid = [{}, null, new Proxy(rule, {})].map((receiver) => {
				try {
					setter.call(receiver, marker);
					return "ok";
				} catch (error) {
					return error.name;
				}
			});
			setter.call(rule, marker);
			setter.call(rule, Symbol("x"));
			const targets = [
				null,
				undefined,
				1,
				"x",
				Object.freeze({}),
				{},
				new Proxy(
					{},
					{
						set() {
							return false;
						},
					},
				),
				new Proxy(
					{},
					{
						set() {
							throw new Error("trap");
						},
					},
				),
			].map((value) => {
				Object.defineProperty(rule, "style", {
					configurable: true,
					get() {
						return value;
					},
				});
				try {
					setter.call(rule, marker);
					return "ok";
				} catch (error) {
					return error.name;
				}
			});
			Object.defineProperty(rule, "style", {
				configurable: true,
				get() {
					throw new RangeError("getter");
				},
			});
			let getterError;
			try {
				setter.call(rule, marker);
				getterError = "ok";
			} catch (error) {
				getterError = error.name;
			}
			return {
				type: rule.constructor.name,
				invalid,
				seen,
				targets,
				getterError,
			};
		});
	} finally {
		Reflect.set = nativeSet;
	}
})();
