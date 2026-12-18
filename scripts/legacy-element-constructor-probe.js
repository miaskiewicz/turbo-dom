(win, other) => {
	const definitions = [
		["dir", "HTMLDirectoryElement"],
		["font", "HTMLFontElement"],
		["frame", "HTMLFrameElement"],
		["frameset", "HTMLFrameSetElement"],
		["param", "HTMLParamElement"],
	];
	const observe = (call, owner, Type) => {
		try {
			const node = call();
			return [
				"created",
				node.localName,
				node.ownerDocument === owner,
				node instanceof Type,
			];
		} catch (error) {
			return [error.name];
		}
	};
	const rows = [];
	for (let i = 0; i < definitions.length; i++) {
		const [tag, name] = definitions[i],
			Type = win[name],
			wrong = definitions[(i + 1) % definitions.length][0];
		class Good extends Type {}
		win.customElements.define("ctor-good-" + tag, Good, { extends: tag });
		class Bad extends Type {}
		win.customElements.define("ctor-bad-" + tag, Bad, { extends: wrong });
		class Auto extends Type {}
		win.customElements.define("ctor-auto-" + tag, Auto);
		win.customElements.define("ctor-base-" + tag, Type, { extends: tag });
		rows.push({
			tag,
			name,
			good: observe(() => new Good(), win.document, Good),
			wrong: observe(() => new Bad(), win.document, Bad),
			autonomous: observe(() => new Auto(), win.document, Auto),
			base: observe(() => new Type(), win.document, Type),
		});
	}
	class Foreign extends win.HTMLFontElement {}
	other.customElements.define("ctor-foreign-font", Foreign, {
		extends: "font",
	});
	const foreign = {
		direct: observe(() => new Foreign(), other.document, Foreign),
		created: observe(
			() => other.document.createElement("font", { is: "ctor-foreign-font" }),
			other.document,
			Foreign,
		),
	};
	const holder = other.document.createElement("div");
	holder.innerHTML = '<font is="ctor-foreign-font"></font>';
	foreign.parsed = observe(() => holder.firstChild, other.document, Foreign);
	class Shared extends win.HTMLFontElement {}
	win.customElements.define("ctor-shared-font", Shared, { extends: "font" });
	other.customElements.define("ctor-shared-font", Shared, { extends: "font" });
	const shared = {
		direct: observe(() => new Shared(), win.document, Shared),
		a: observe(
			() => win.document.createElement("font", { is: "ctor-shared-font" }),
			win.document,
			Shared,
		),
		b: observe(
			() => other.document.createElement("font", { is: "ctor-shared-font" }),
			other.document,
			Shared,
		),
	};
	let inner = false,
		nestedResult;
	class Nested extends win.HTMLFontElement {
		constructor() {
			super();
			if (!inner) {
				inner = true;
				const node = other.document.createElement("font", {
					is: "ctor-nested-font",
				});
				nestedResult = [
					node.ownerDocument === other.document,
					node instanceof Nested,
					observe(
						() => Reflect.construct(win.HTMLFontElement, [], Nested),
						win.document,
						Nested,
					),
				];
				inner = false;
			}
		}
	}
	win.customElements.define("ctor-nested-font", Nested, { extends: "font" });
	other.customElements.define("ctor-nested-font", Nested, { extends: "font" });
	const nested = observe(
		() => win.document.createElement("font", { is: "ctor-nested-font" }),
		win.document,
		Nested,
	);
	let gets = 0;
	class Wrong extends win.HTMLFontElement {}
	const ProxyWrong = new Proxy(Wrong, {
		get(target, key, receiver) {
			if (key === "prototype") gets++;
			return Reflect.get(target, key, receiver);
		},
	});
	win.customElements.define("ctor-proxy-wrong", ProxyWrong, { extends: "dir" });
	gets = 0;
	const beforePrototype = observe(
		() => new ProxyWrong(),
		win.document,
		ProxyWrong,
	);
	let goodGets = 0;
	class GoodProxyTarget extends win.HTMLFontElement {}
	const ProxyGood = new Proxy(GoodProxyTarget, {
		get(target, key, receiver) {
			if (key === "prototype") goodGets++;
			return Reflect.get(target, key, receiver);
		},
	});
	win.customElements.define("ctor-proxy-good", ProxyGood, { extends: "font" });
	goodGets = 0;
	const goodProxy = observe(
			() => new ProxyGood(),
			win.document,
			GoodProxyTarget,
		),
		goodPrototypeGets = goodGets;
	return {
		goodProxy,
		goodPrototypeGets,
		rows,
		foreign,
		shared,
		nested,
		nestedResult,
		beforePrototype,
		prototypeGets: gets,
	};
};
