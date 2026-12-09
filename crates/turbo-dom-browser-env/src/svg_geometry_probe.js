(async function () {
	"use strict";
	const attempt = (fn) => {
		try {
			return fn();
		} catch (e) {
			return e.name;
		}
	};
	const ns = "http://www.w3.org/2000/svg";
	const svg = document.createElementNS(ns, "svg");
	svg.setAttribute("width", "200");
	svg.setAttribute("height", "100");
	document.body.appendChild(svg);
	const cases = [
		["rect", { x: 10, y: 10, width: 40, height: 20 }],
		["path", { d: "M-1 -1 H10 V10 Z" }],
		["rect", { width: 40, height: 20, style: "display:none" }],
		["path", { d: "M0 0 H40 V40 H0 Z", style: "display:none" }],
		["rect", { width: 40, height: 20, rx: 5 }],
		["circle", { cx: 20, cy: 20, r: 10 }],
		["ellipse", { cx: 20, cy: 20, rx: 15, ry: 10 }],
		["line", { x1: 10, y1: 10, x2: 40, y2: 50 }],
		["line", { x1: "calc(NaN * 1px)", x2: 30 }],
		["polyline", { points: "0,0 30,0 30,40" }],
		["polygon", { points: "0,0 30,0 30,40" }],
		["path", { d: "M0 0 L30 0 L30 40 Z" }],
		["path", { d: "m0 0 h30 v40 h-30 z" }],
		["path", { d: "M0 0 C0 30 30 30 30 0 Q45 -20 60 0 T90 0" }],
		["path", { d: "M0 10 A10 10 0 0 1 20 10" }],
		["path", { d: "M0 0 L30 0 garbage" }],
		["path", { d: "" }],
		["rect", { width: -1, height: 10 }],
		["circle", { r: 0 }],
		["polyline", { points: "" }],
		["path", { d: "M0 0 L10 0 " + "Z ".repeat(20000) }],
		[
			"path",
			{
				d: "M0 0 S10 10 20 0 C20 20 30 20 30 0 S40 -20 40 0 T50 0 Q60 10 70 0 T90 0",
			},
		],
		[
			"path",
			{
				d: "m1 1 l10 0 h10 v10 q10 10 20 0 t20 0 c10 0 10 10 20 10 s10 -10 20 0 a10 20 15 0 1 20 20",
			},
		],
		["path", { d: "M0 0 A0 0 0 0 1 10 0" }],
		["line", { x2: 30, style: "stroke-width:0" }],
		[
			"line",
			{
				x2: 30,
				style: "stroke-width:10;stroke-linecap:square;stroke-linejoin:round",
			},
		],
		["line", { x2: 30, style: "stroke-width:10;stroke-dasharray:0 0" }],
		["path", { d: "Z" }],
		["rect", { width: "50%", height: "50%" }],
		[
			"rect",
			{
				width: 20,
				height: 20,
				style: "width: 30px; stroke: red; stroke-width: 4;",
			},
		],
		[
			"path",
			{ d: "M0 0 H40 V40 H0 Z M10 10 H30 V30 H10 Z", "fill-rule": "evenodd" },
		],
		["path", { d: "M0 0 H40 V40 H0 Z M10 10 H30 V30 H10 Z" }],
		[
			"line",
			{ x2: 30, style: "stroke:red;stroke-width:10;stroke-linecap:round" },
		],
		[
			"path",
			{
				d: "M0 0 H40 V40",
				style:
					"stroke:red;stroke-width:10;stroke-linejoin:bevel;stroke-dasharray:10 10",
			},
		],
	];
	const snapshots = cases.map(([tag, attrs]) => {
		const element = document.createElementNS(ns, tag);
		for (const [key, value] of Object.entries(attrs))
			element.setAttribute(key, value);
		svg.appendChild(element);
		const length = attempt(() => element.getTotalLength());
		const box = attempt(() => {
			const b = element.getBBox();
			return [b.x, b.y, b.width, b.height];
		});
		const points = [
			-10,
			0,
			typeof length === "number" ? length / 2 : 1,
			1e6,
		].map((distance) =>
			attempt(() => {
				const p = element.getPointAtLength(distance);
				return [p.x, p.y];
			}),
		);
		const hits = [
			[0, 0],
			[15, 15],
			[20, 20],
			[30, 0],
			[-3, 0],
			[100, 100],
		].map(([x, y]) => [
			element.isPointInFill({ x, y }),
			element.isPointInStroke({ x, y }),
		]);
		element.remove();
		return {
			tag,
			length,
			box,
			points,
			hits,
			detachedLength: attempt(() => element.getTotalLength()),
			detachedBox: attempt(() => {
				const b = element.getBBox();
				return [b.x, b.y, b.width, b.height];
			}),
			detachedHits: [
				[0, 0],
				[20, 20],
			].map(([x, y]) => [
				element.isPointInFill({ x, y }),
				element.isPointInStroke({ x, y }),
			]),
		};
	});
	const rect = document.createElementNS(ns, "rect");
	rect.setAttribute("width", "30");
	rect.setAttribute("height", "20");
	svg.appendChild(rect);
	const methods = [
		"getBBox",
		"getTotalLength",
		"getPointAtLength",
		"isPointInFill",
		"isPointInStroke",
	];
	const contracts = methods.map((name) => {
		const fn = SVGGeometryElement.prototype[name];
		const order = [];
		const point = {};
		for (const key of ["w", "x", "y", "z"])
			Object.defineProperty(point, key, {
				get() {
					order.push(key);
					return 1;
				},
			});
		const hit = name.startsWith("isPoint");
		return {
			name,
			length: fn.length,
			wrong: attempt(() => fn.call({}, point)),
			html: attempt(() => fn.call(document.body, point)),
			svgWrong: attempt(() => fn.call(svg, point)),
			forged: attempt(() =>
				fn.call(Object.create(SVGGeometryElement.prototype), point),
			),
			missing: attempt(() => {
				const p = fn.call(rect);
				return typeof p === "object" ? [p.x, p.y] : p;
			}),
			argument: attempt(() => {
				const p = fn.call(rect, hit ? point : 10);
				return typeof p === "object" ? [p.x, p.y] : p;
			}),
			order,
			symbol: attempt(() => fn.call(rect, hit ? { x: Symbol() } : Symbol())),
			bigint: attempt(() => fn.call(rect, hit ? { x: 1n } : 1n)),
			callable: attempt(() => {
				const p = fn.call(rect, function () {});
				return typeof p === "object" ? [p.x, p.y] : p;
			}),
			undetectable: attempt(() => {
				const p = fn.call(rect, document.all);
				return typeof p === "object" ? [p.x, p.y] : p;
			}),
			nanPoint: attempt(() => {
				const p = fn.call(rect, { x: NaN, y: 1 });
				return typeof p === "object" ? [p.x, p.y] : p;
			}),
			nanY: attempt(() => {
				const p = fn.call(rect, { x: 1, y: NaN });
				return typeof p === "object" ? [p.x, p.y] : p;
			}),
			primitive: attempt(() => {
				const p = fn.call(rect, true);
				return typeof p === "object" ? [p.x, p.y] : p;
			}),
			null: attempt(() => {
				const p = fn.call(rect, null);
				return typeof p === "object" ? [p.x, p.y] : p;
			}),
		};
	});
	const pointValue = rect.getPointAtLength(2),
		rectValue = rect.getBBox();
	const values = [
		[SVGPoint.prototype, pointValue, rectValue, "x"],
		[SVGRect.prototype, rectValue, pointValue, "width"],
	].map(([prototype, value, other, key]) => {
		const descriptor = Object.getOwnPropertyDescriptor(prototype, key);
		return {
			own: Reflect.ownKeys(value).map(String),
			getWrong: attempt(() => descriptor.get.call({})),
			getOther: attempt(() => descriptor.get.call(other)),
			setWrong: attempt(() => descriptor.set.call({}, 3)),
			setOther: attempt(() => descriptor.set.call(other, 3)),
			set: attempt(() => {
				value[key] = "7.25";
				return value[key];
			}),
			symbol: attempt(() => {
				value[key] = Symbol();
				return "set";
			}),
			big: attempt(() => {
				value[key] = 1n;
				return "set";
			}),
			infinite: attempt(() => {
				value[key] = Infinity;
				return "set";
			}),
			nan: attempt(() => {
				value[key] = NaN;
				return "set";
			}),
		};
	});
	const parentGroup = document.createElementNS(ns, "g"),
		child = document.createElementNS(ns, "path");
	parentGroup.setAttribute("fill-rule", "evenodd");
	child.setAttribute("d", "M0 0 H40 V40 H0 Z M10 10 H30 V30 H10 Z");
	parentGroup.appendChild(child);
	svg.appendChild(parentGroup);
	const inheritance = [child.isPointInFill({ x: 20, y: 20 })];
	const sheet = document.createElement("style");
	sheet.textContent = "path.cascade-geometry {fill-rule: nonzero}";
	document.head.appendChild(sheet);
	child.setAttribute("class", "cascade-geometry");
	inheritance.push(child.isPointInFill({ x: 20, y: 20 }));
	child.style.fillRule = "evenodd";
	inheritance.push(child.isPointInFill({ x: 20, y: 20 }));
	child.style.fillRule = "";
	child.setAttribute("fill-rule", "garbage");
	child.removeAttribute("class");
	inheritance.push(child.isPointInFill({ x: 20, y: 20 }));
	child.setAttribute("fill-rule", "nonzero;stroke-width:100");
	inheritance.push(child.isPointInFill({ x: 20, y: 20 }));
	sheet.remove();
	const dynamic = [rect.getTotalLength()];
	rect.setAttribute("width", "40");
	dynamic.push(rect.getTotalLength());
	rect.setAttribute("width", "50%");
	const savedDefine = Object.defineProperty;
	const patches = [
		[Reflect, "apply"],
		[RegExp.prototype, "exec"],
		[String.prototype, "split"],
		[String.prototype, "trim"],
		[String.prototype, "indexOf"],
		[WeakMap.prototype, "get"],
		[WeakMap.prototype, "set"],
		[Element.prototype, "getAttribute"],
		[globalThis, "getComputedStyle"],
		[globalThis, "SVGRect"],
		[globalThis, "SVGPoint"],
		[globalThis, "parseFloat"],
		[Math, "fround"],
	];
	const saved = patches.map(([o, k]) => [
		o,
		k,
		Object.getOwnPropertyDescriptor(o, k),
	]);
	const bomb = () => {
		throw new Error("guest hook called");
	};
	let poisoned;
	try {
		for (const [o, k] of patches)
			savedDefine(o, k, { value: bomb, writable: true, configurable: true });
		const p = rect.getPointAtLength(2),
			b = rect.getBBox();
		poisoned = [
			rect.getTotalLength(),
			[p.x, p.y],
			[b.x, b.y, b.width, b.height],
			rect.isPointInFill({ x: 5, y: 5 }),
		];
	} catch (e) {
		poisoned = e.name;
	} finally {
		for (const [o, k, d] of saved) savedDefine(o, k, d);
	}
	const viewports = [
		[{ viewBox: "0 0 400 200" }, "rect", { width: "50%", height: "50%" }, true],
		[{ viewBox: "0 0 400 200" }, "circle", { r: "50%" }, false],
		[{}, "rect", { width: "50%", height: "50%" }, false],
		[{}, "rect", { width: 40, height: 20, style: "rx:4px;ry:2px" }, false],
		[{}, "rect", { width: 40, height: 20, ry: 4 }, false],
		[{}, "circle", { r: "1e999" }, false],
		[{}, "circle", { r: "Infinity" }, false],
		[{}, "circle", { r: "10deg" }, false],
		[{}, "circle", { r: "calc(NaN * 1px)" }, false],
		[
			{},
			"rect",
			{
				width: 40,
				height: 20,
				rx: 5,
				ry: 4,
				style: "rx:auto;ry:auto;width:auto",
			},
			false,
		],
		[{}, "rect", { width: "10px;height:100px", height: 20 }, false],
		[{}, "rect", { width: 40, height: 20 }, "hidden"],
		[{}, "rect", { x: "2em", y: "1rem", width: "2cm", height: "10mm" }, false],
		[
			{ width: 200, height: 100 },
			"rect",
			{ style: "width:calc(50% + 10px);height:calc(25% + 5px)" },
			false,
		],
		[null, "rect", { width: "50%", height: "50%" }, false],
		[null, "rect", { width: 40, height: 20 }, false],
		[{ htmlRoot: true }, "rect", { width: 40, height: 20 }, false],
	].map(([attrs, tag, values, grouped]) => {
		const root =
			attrs === null
				? document.body
				: attrs.htmlRoot
					? document.createElement("svg")
					: document.createElementNS(ns, "svg");
		if (attrs !== null) {
			for (const [k, v] of Object.entries(attrs)) root.setAttribute(k, v);
			document.body.appendChild(root);
		}
		const group = grouped ? document.createElementNS(ns, "g") : root;
		if (grouped) root.appendChild(group);
		if (grouped === "hidden") group.style.display = "none";
		const element = document.createElementNS(ns, tag);
		for (const [k, v] of Object.entries(values)) element.setAttribute(k, v);
		group.appendChild(element);
		const result = {
			hits: [
				element.isPointInFill({ x: 0, y: 0 }),
				element.isPointInStroke({ x: 0, y: 0 }),
			],
			length: attempt(() => element.getTotalLength()),
			box: attempt(() => {
				const b = element.getBBox();
				return [b.x, b.y, b.width, b.height];
			}),
		};
		if (attrs !== null) root.remove();
		else element.remove();
		return result;
	});
	svg.remove();
	return JSON.stringify({
		viewports,
		snapshots,
		contracts,
		values,
		inheritance,
		dynamic,
		poisoned,
	});
})();
