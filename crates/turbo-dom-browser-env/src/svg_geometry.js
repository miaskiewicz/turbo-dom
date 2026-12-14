// SVG path queries use local user coordinates; page layout stays with the host.
(() => {
	"use strict";
	const ns = __tsNs,
		make = ns.makeNativeFunction;
	const apply = Reflect.apply,
		define = Object.defineProperty,
		descriptor = Object.getOwnPropertyDescriptor,
		hasOwn = Object.hasOwn;
	const create = Object.create,
		finite = Number.isFinite,
		integer = Number.isInteger;
	const sqrt = Math.sqrt,
		abs = Math.abs,
		max = Math.max,
		min = Math.min,
		fround = Math.fround;
	const parseNumber = parseFloat,
		exec = RegExp.prototype.exec,
		trim = String.prototype.trim,
		lower = String.prototype.toLowerCase,
		slice = String.prototype.slice,
		join = Array.prototype.join;
	const attr = Element.prototype.getAttribute,
		attrNS = Element.prototype.getAttributeNS;
	ns.svgXmlSpace = (element) => apply(attrNS, element, ["http://www.w3.org/XML/1998/namespace", "space"]);
	const brand = ns.domAccessor("nodeType", false, "SVGElement");
	const localName = ns.domAccessor("localName", false, "Element");
	const namespaceOf = ns.domAccessor("namespaceURI", false, "Element");
	const parent = ns.domAccessor("parentElement", false, "Node");
	const connected = ns.domAccessor("isConnected", false, "Node");
	const ownerDocument = ns.domAccessor("ownerDocument", false, "Node"),
		rootNode = Node.prototype.getRootNode;
	const textContent = ns.domAccessor("textContent", false, "Node");
	const firstElement = ns.domAccessor("firstElementChild", false, "Element"),
		nextElement = ns.domAccessor("nextElementSibling", false, "Element");
	const styles = getComputedStyle,
		property = CSSStyleDeclaration.prototype.getPropertyValue;
	const native = globalThis.__svgGeometryNative,
		viewportProvider = globalThis.__svgViewportProviderNative,
		transformNative = globalThis.__svgTransformNative,
		screenCTMProvider = globalThis.__svgScreenCTMProviderNative,
		textGeometryProvider = globalThis.__svgTextGeometryProviderNative;
	delete globalThis.__svgGeometryNative;
	delete globalThis.__svgViewportProviderNative;
	delete globalThis.__svgTransformNative;
	delete globalThis.__svgScreenCTMProviderNative;
	delete globalThis.__svgTextGeometryProviderNative;
	const TypeErrorValue = TypeError,
		Exception = ns.DOMException;
	const geometry = {
		__proto__: null,
		path: 1,
		rect: 1,
		circle: 1,
		ellipse: 1,
		line: 1,
		polyline: 1,
		polygon: 1,
	};
	const pointPrototype = SVGPoint.prototype,
		rectPrototype = SVGRect.prototype;
	const valueStates = new WeakMap(),
		weakGet = WeakMap.prototype.get,
		weakSet = WeakMap.prototype.set;
	function valueState(value, prototype) {
		const state = apply(weakGet, valueStates, [value]);
		if (!state || state[0] !== prototype)
			throw new TypeErrorValue("Illegal invocation");
		return state[1];
	}
	function svgValue(prototype, values) {
		const value = create(prototype);
		apply(weakSet, valueStates, [value, [prototype, values]]);
		return value;
	}
	for (const [prototype, names] of [
		[pointPrototype, ["x", "y"]],
		[rectPrototype, ["x", "y", "width", "height"]],
	]) {
		for (let index = 0; index < names.length; index++) {
			const name = names[index];
			define(prototype, name, {
				enumerable: true,
				configurable: true,
				get: make(
					function () {
						return valueState(this, prototype)[index];
					},
					"get " + name,
					0,
				),
				set: make(
					function (value) {
						const state = valueState(this, prototype),
							number = fround(+value);
						if (!finite(number))
							throw new TypeErrorValue(
								"The provided float value is non-finite",
							);
						state[index] = number;
					},
					"set " + name,
					1,
				),
			});
		}
	}
	ns.makeSVGPoint = () => svgValue(pointPrototype, [0, 0]);
	ns.makeSVGRect = () => svgValue(rectPrototype, [0, 0, 0, 0]);
	const read = (element, key) => apply(attr, element, [key]) || "";
	function receiver(element) {
		apply(brand, element, []);
		const tag = apply(localName, element, []);
		if (!geometry[tag]) throw new TypeErrorValue("Illegal invocation");
		return tag;
	}
	function svgRoot(element) {
		let node = apply(parent, element, []);
		while (node) {
			if (
				apply(localName, node, []) === "svg" &&
				apply(namespaceOf, node, []) === "http://www.w3.org/2000/svg"
			)
				return node;
			node = apply(parent, node, []);
		}
		return null;
	}
	function viewport(element, axis) {
		const node = svgRoot(element);
		if (!node) return 0;
		const box = { __proto__: null },
			source = read(node, "viewBox"),
			pattern = /[+-]?(?:\d*\.\d+|\d+\.?\d*)(?:[eE][+-]?\d+)?/g;
		let count = 0,
			match;
		while ((match = apply(exec, pattern, [source]))) box[count++] = +match[0];
		if (count === 4) return box[axis === "x" ? 2 : 3];
		return (
			parseNumber(read(node, axis === "x" ? "width" : "height")) ||
			(axis === "x" ? 300 : 150)
		);
	}
	// Percentage dash lengths use the normalized diagonal of the SVG viewport.
	// A viewBox provides that basis without asking the host for live layout.
	function viewportBasis(element, axis, depth = 0) {
		if (depth >= 64 || (axis !== "x" && axis !== "y" && axis !== "r"))
			return null;
		const root = svgRoot(element);
		if (!root) return null;
		const viewBox = read(root, "viewBox");
		if (viewBox.length > 256) return null;
		const match = apply(
			exec,
			/^[ \t\n\r\f]*([+-]?(?:\d*\.\d+|\d+)(?:[eE][+-]?\d+)?)(?:[ \t\n\r\f]*,[ \t\n\r\f]*|[ \t\n\r\f]+)([+-]?(?:\d*\.\d+|\d+)(?:[eE][+-]?\d+)?)(?:[ \t\n\r\f]*,[ \t\n\r\f]*|[ \t\n\r\f]+)([+-]?(?:\d*\.\d+|\d+)(?:[eE][+-]?\d+)?)(?:[ \t\n\r\f]*,[ \t\n\r\f]*|[ \t\n\r\f]+)([+-]?(?:\d*\.\d+|\d+)(?:[eE][+-]?\d+)?)[ \t\n\r\f]*$/,
			[viewBox],
		);
		if (match) {
			const x = fround(+match[1]),
				y = fround(+match[2]),
				width = fround(+match[3]),
				height = fround(+match[4]);
			if (
				finite(x) &&
				finite(y) &&
				finite(width) &&
				finite(height) &&
				width >= 0 &&
				height >= 0
			) {
				if (width !== 0 && height !== 0)
					return viewportAxis(width, height, axis);
			}
		}
		// Nested SVG dimensions are in the parent's user space, not CSS pixels.
		if (svgRoot(root)) {
			const style = styles(root);
			function dimension(name, parentAxis) {
				let value = read(root, name);
				if (value.length > 1_000_000) return null;
				// SVG length attributes reject CSS-only whitespace and trailing dots.
				const length =
					/^[ \t\n\r\f]*[+-]?(?:\d*\.\d+|\d+)(?:[eE][+-]?\d+)?(?:%|[a-zA-Z]+)?[ \t\n\r\f]*$/;
				const math = /^[ \t\n\r\f]*(?:calc|min|max|clamp)\(/i;
				if (
					!value ||
					(!apply(exec, length, [value]) && !apply(exec, math, [value]))
				)
					value = "100%";
				let parts = ns.svgLengthParts(value, style);
				if (!parts) parts = ns.svgLengthParts("100%", style);
				if (!parts) return null;
				let result = (parts[""] || 0) + (parts.px || 0);
				if (parts["%"] !== undefined && parts["%"] !== 0) {
					const basis = viewportBasis(root, parentAxis, depth + 1);
					if (basis === null) return null;
					if (basis !== 0) result += (parts["%"] * basis) / 100;
				}
				return result === result ? fround(max(0, min(33554426, result))) : null;
			}
			if (axis === "x") return dimension("width", "x");
			if (axis === "y") return dimension("height", "y");
			const width = dimension("width", "x"),
				height = dimension("height", "y");
			return width === null || height === null
				? null
				: viewportAxis(width, height, axis);
		}
		const provider = viewportProvider(root);
		if (typeof provider !== "function") return null;
		try {
			const box = provider(root);
			if (!box) return null;
			const width = box[2],
				height = box[3];
			if (
				typeof width !== "number" ||
				typeof height !== "number" ||
				!finite(width) ||
				!finite(height) ||
				width < 0 ||
				height < 0
			)
				return null;
			return viewportAxis(width, height, axis);
		} catch (_) {
			return null;
		}
	}
	function viewportAxis(width, height, axis) {
		const basis =
			axis === "x"
				? width
				: axis === "y"
					? height
					: sqrt((width * width + height * height) / 2);
		return finite(basis) ? basis : null;
	}
	// Shared with SVGLength. An SVG element's own percentages use its parent
	// viewport; svgRoot intentionally starts with the parent element.
	ns.svgViewportBasis = viewportBasis;
	function inheritedGeometryValue(element, style, name, initial) {
		let node = element,
			snapshot = style;
		for (let depth = 0; depth < 512; depth++) {
			let value = apply(property, snapshot, [name]);
			if (!value) return initial;
			if (value.length > 1_000_000)
				throw new Exception(
					"SVG geometry exceeds the query budget",
					"NotSupportedError",
				);
			value = ns.svgResolveVariables(snapshot, value);
			if (value === undefined || value === null)
				throw new Exception(
					"SVG CSS variables cannot be resolved",
					"NotSupportedError",
				);
			if (value === false) value = "unset";
			const keyword = apply(lower, apply(trim, value, []), []);
			if (keyword === "initial") return initial;
			if (keyword === "revert" || keyword === "revert-layer")
				throw new Exception(
					"SVG CSS cascade rollback cannot be resolved",
					"NotSupportedError",
				);
			if (keyword !== "inherit" && keyword !== "unset") return value;
			node = apply(parent, node, []);
			if (!node) return initial;
			snapshot = styles(node);
		}
		throw new Exception(
			"SVG geometry exceeds the query budget",
			"NotSupportedError",
		);
	}

	function resolvedDashLength(token, style, getBasis) {
		const parts = ns.svgLengthParts(token, style);
		if (!parts) return null;
		const basis = parts["%"] ? getBasis() : 0;
		if (basis === null)
			throw new Exception(
				"SVG dash percentages require a viewport basis",
				"NotSupportedError",
			);
		const value =
			(parts[""] === undefined ? 0 : parts[""]) +
			(parts.px === undefined ? 0 : parts.px) +
			((parts["%"] === undefined ? 0 : parts["%"]) * (basis || 0)) / 100;
		return finite(value) ? value : null;
	}
	function dashTokens(text) {
		if (text.length > 1_000_000)
			throw new Exception(
				"SVG geometry exceeds the query budget",
				"NotSupportedError",
			);
		const out = create(null);
		out.length = 0;
		let start = -1,
			depth = 0;
		for (let i = 0; i <= text.length; i++) {
			const ch = i === text.length ? " " : text[i];
			if (ch === "(") {
				depth++;
				if (depth > 64)
					throw new Exception(
						"SVG geometry exceeds the query budget",
						"NotSupportedError",
					);
			} else if (ch === ")") {
				if (!depth) return null;
				depth--;
			}
			const separator =
				depth === 0 &&
				(ch === "," ||
					ch === " " ||
					ch === "\t" ||
					ch === "\n" ||
					ch === "\r" ||
					ch === "\f");
			if (!separator) {
				if (start < 0) start = i;
				continue;
			}
			if (start >= 0) {
				if (out.length >= 4096)
					throw new Exception(
						"SVG geometry exceeds the query budget",
						"NotSupportedError",
					);
				out[out.length++] = apply(slice, text, [start, i]);
				start = -1;
			}
		}
		return depth ? null : out;
	}
	function resolvedDashes(text, style, getBasis) {
		if (!text || apply(lower, apply(trim, text, []), []) === "none")
			return { text: "", active: false };
		const tokens = dashTokens(text);
		if (!tokens || !tokens.length)
			throw new Exception(
				"SVG dash lengths cannot be resolved",
				"NotSupportedError",
			);
		const values = create(null);
		values.length = 0;
		let active = false;
		for (let i = 0; i < tokens.length; i++) {
			const value = resolvedDashLength(tokens[i], style, getBasis);
			if (value === null || value < 0)
				throw new Exception(
					"SVG dash lengths cannot be resolved",
					"NotSupportedError",
				);
			if (value > 0) active = true;
			values[values.length++] = value;
		}
		return { text: apply(join, values, [" "]), active };
	}

	function shape(element, tag) {
		const style = styles(element);
		const css = (key) => apply(property, style, [key]);
		function number(key, axis = "x") {
			const computed = css(key);
			const text = computed === "auto" ? "0" : computed || read(element, key);
			const parts = ns.svgLengthParts(text, style);
			if (!parts) return 0;
			let value =
				parts.px === undefined
					? parts[""] === undefined
						? 0
						: parts[""]
					: parts.px;
			if (parts["%"] !== undefined) {
				const known = viewportBasis(element, axis);
				const extent =
					known === null
						? axis === "r"
							? sqrt(
									(viewport(element, "x") ** 2 + viewport(element, "y") ** 2) /
										2,
								)
							: viewport(element, axis)
						: known;
				value += (parts["%"] * extent) / 100;
			}
			// Blink's finite SVG used-length range (pinned by overflow controls).
			value = max(-33554428, min(33554428, value));
			return finite(value) ? value : 0;
		}
		let d,
			cssPath = false,
			oval = null;
		if (tag === "path") {
			let node = element,
				pathStyle = style,
				value = css("d");
			if (value) {
				let depth = 0,
					work = 0;
				for (;;) {
					work += value.length;
					if (++depth > 512 || work > 1_000_000)
						throw new Exception(
							"SVG geometry exceeds the query budget",
							"NotSupportedError",
						);
					const resolved = ns.svgResolveVariables(pathStyle, value);
					if (resolved === undefined || resolved === null)
						throw new Exception(
							"SVG path CSS variables cannot be resolved",
							"NotSupportedError",
						);
					value = resolved === false ? "none" : resolved;
					const keyword = apply(lower, apply(trim, value, []), []);
					if (keyword === "revert-layer") {
						value = "";
						break;
					}
					if (keyword !== "inherit") break;
					node = apply(parent, node, []);
					if (!node) {
						value = "none";
						break;
					}
					pathStyle = styles(node);
					value = apply(property, pathStyle, ["d"]) || "none";
				}
				if (value) {
					d = value;
					cssPath = true;
				} else d = read(element, "d");
			} else d = read(element, "d");
		} else if (tag === "line")
			d = `M${number("x1")} ${number("y1", "y")}L${number("x2")} ${number("y2", "y")}`;
		else if (tag === "polyline" || tag === "polygon")
			d = `M${read(element, "points")}${tag === "polygon" ? "Z" : ""}`;
		else if (tag === "rect") {
			const x = number("x"),
				y = number("y", "y");
			const w = max(0, number("width")),
				h = max(0, number("height", "y"));
			const hasX = css("rx") !== "" && css("rx") !== "auto";
			const hasY = css("ry") !== "" && css("ry") !== "auto";
			const rx = min(w / 2, max(0, hasX ? number("rx") : number("ry", "y")));
			const ry = min(h / 2, max(0, hasY ? number("ry", "y") : number("rx")));
			d =
				rx && ry
					? `M${x + rx} ${y}H${x + w - rx}A${rx} ${ry} 0 0 1 ${x + w} ${y + ry}V${y + h - ry}A${rx} ${ry} 0 0 1 ${x + w - rx} ${y + h}H${x + rx}A${rx} ${ry} 0 0 1 ${x} ${y + h - ry}V${y + ry}A${rx} ${ry} 0 0 1 ${x + rx} ${y}Z`
					: `M${x} ${y}H${x + w}V${y + h}H${x}Z`;
		} else {
			const x = number("cx"),
				y = number("cy", "y");
			const rx = tag === "circle" ? number("r", "r") : number("rx");
			const ry = tag === "circle" ? rx : number("ry", "y");
			oval = [x, y, rx, ry];
			d =
				rx > 0 && ry > 0
					? `M${x + rx} ${y}A${rx} ${ry} 0 0 1 ${x - rx} ${y}A${rx} ${ry} 0 0 1 ${x + rx} ${y}Z`
					: "";
		}
		return { d, css, cssPath, style, oval };
	}
	function pointInit(value) {
		if (value === undefined || value === null) return [0, 0];
		if (
			typeof value !== "object" &&
			typeof value !== "function" &&
			typeof value !== "undefined"
		)
			throw new TypeErrorValue(
				"The provided value is not of type DOMPointInit",
			);
		const w = value.w;
		if (w !== undefined) +w;
		const x = value.x,
			nx = x === undefined ? 0 : +x;
		const y = value.y,
			ny = y === undefined ? 0 : +y;
		const z = value.z;
		if (z !== undefined) +z;
		return [nx, ny];
	}
	// A missing or negative pathLength does not calibrate distances. Invalid
	// attributes have the same zero base value Chrome uses for this query.
	function pathLength(element) {
		const value = apply(attr, element, ["pathLength"]);
		if (value === null) return -1;
		const valid = apply(
			exec,
			/^\s*[+-]?(?:\d*\.\d+|\d+\.?\d*)(?:[eE][+-]?\d+)?\s*$/,
			[value],
		);
		if (!valid) return 0;
		const result = fround(+value);
		return finite(result) ? result : 0;
	}
	function query(element, tag, operation, x = 0, y = 0, groupWork = null) {
		let basis;
		const getBasis = () => {
			if (basis === undefined) basis = viewportBasis(element, "r");
			return basis;
		};
		const data = shape(element, tag);
		if (groupWork) {
			groupWork.used += data.d.length;
			if (groupWork.used > 1_000_000)
				throw new Exception(
					"SVG group geometry exceeds the query budget",
					"NotSupportedError",
				);
		}
		const css = data.css,
			calibration = pathLength(element),
			dashes =
				operation === 3 && calibration !== 0
					? resolvedDashes(
							inheritedGeometryValue(
								element,
								data.style,
								"stroke-dasharray",
								"none",
							),
							data.style,
							getBasis,
						)
					: { text: "", active: false },
			offsetText = dashes.active
				? inheritedGeometryValue(element, data.style, "stroke-dashoffset", "0")
				: "",
			offset = offsetText
				? resolvedDashLength(offsetText, data.style, getBasis)
				: 0;
		if (offset === null)
			throw new Exception(
				"SVG dash offset cannot be resolved",
				"NotSupportedError",
			);
		const result = native(
			data.d,
			operation,
			x,
			y,
			css("stroke-width") === "" ? 1 : parseNumber(css("stroke-width")),
			css("fill-rule") === "evenodd",
			css("stroke-linecap"),
			css("stroke-linejoin"),
			parseNumber(css("stroke-miterlimit")) || 4,
			dashes.text,
			offset,
			calibration,
			data.cssPath,
			tag === "path",
			tag === "circle" || tag === "ellipse",
			tag === "rect",
			data.oval ? data.oval[0] : 0,
			data.oval ? data.oval[1] : 0,
			data.oval ? data.oval[2] : 0,
			data.oval ? data.oval[3] : 0,
		);
		if (result.length === 1 && result[0] === -1)
			throw new Exception(
				"SVG geometry exceeds the query budget",
				"NotSupportedError",
			);
		return result;
	}
	function rendered(element) {
		return (
			apply(connected, element, []) &&
			apply(property, styles(element), ["display"]) !== "none" &&
			svgRoot(element) !== null
		);
	}
	function requireLayout(element, tag) {
		if (tag !== "path" && !apply(connected, element, []))
			throw new Exception("The element has no geometry", "InvalidStateError");
	}
	function method(name, length, fn) {
		define(SVGGeometryElement.prototype, name, {
			value: make(fn, name, length),
			enumerable: true,
			writable: true,
			configurable: true,
		});
	}

	const textPrototype = SVGTextContentElement.prototype;
	function textReceiver(element) {
		apply(brand, element, []);
		const tag = apply(localName, element, []);
		if (tag !== "text" && tag !== "tspan" && tag !== "textPath")
			throw new TypeErrorValue("Illegal invocation");
	}
	function simpleTextContext(element) {
		if (apply(localName, element, []) !== "text") return false;
		let node = element,
			depth = 0,
			sawSvg = false;
		while (node && ++depth <= 512) {
			const style = styles(node),
				visibility = apply(property, style, ["content-visibility"]);
			if (visibility !== "visible") return false;
			const name = apply(localName, node, []),
				namespace = apply(namespaceOf, node, []);
			if (
				namespace === "http://www.w3.org/2000/svg" &&
				name === "foreignObject"
			)
				return false;
			if (
				namespace === "http://www.w3.org/2000/svg" &&
				name === "svg" &&
				apply(property, style, ["display"]) === "contents"
			)
				return false;
			if (!sawSvg && node !== element) {
				if (namespace !== "http://www.w3.org/2000/svg") return false;
				if (name === "svg") {
					if (apply(property, style, ["display"]) === "contents") return false;
					if (apply(rootNode, node, []) !== apply(ownerDocument, node, []))
						return false;
					sawSvg = true;
				} else if (name !== "g") return false;
			}
			node = apply(parent, node, []);
		}
		return sawSvg && node === null;
	}
	function simpleTextSecurityNone(element) {
		let node = element, depth = 0;
		while (node && ++depth <= 512) {
			const value = apply(property, styles(node), ["-webkit-text-security"]);
			if (value !== "" && value !== "none") return false;
			node = apply(parent, node, []);
		}
		return node === null;
	}
	function hasExplicitXmlSpace(element) {
		return apply(attr, element, ["xml:space"]) !== null ||
			apply(attrNS, element, ["http://www.w3.org/XML/1998/namespace", "space"]) !== null;
	}
	function simpleTextCollapsesSpaces(element) {
		return !hasExplicitXmlSpace(element) &&
			apply(property, styles(element), ["white-space-collapse"]) === "collapse";
	}

	function textQuery(element, operation, args) {
		const provider = textGeometryProvider(element);
		if (typeof provider !== "function") return undefined;
		const value = apply(provider, undefined, [element, operation, args]);
		return value === undefined ? undefined : { value };
	}
	function textNumber(value) {
		if (typeof value !== "number" || !finite(value))
			throw new Exception("SVG text geometry unavailable", "NotSupportedError");
		return value;
	}
	function textPoint(value, rect) {
		const count = rect ? 4 : 2;
		if (!value || typeof value !== "object")
			throw new Exception("SVG text geometry unavailable", "NotSupportedError");
		const values = [];
		for (let i = 0; i < count; i++) {
			const entry = descriptor(value, i);
			if (!entry || !hasOwn(entry, "value"))
				throw new Exception(
					"SVG text geometry unavailable",
					"NotSupportedError",
				);
			const n = fround(textNumber(entry.value));
			if (!finite(n))
				throw new Exception(
					"SVG text geometry unavailable",
					"NotSupportedError",
				);
			define(values, i, {
				value: n,
				writable: true,
				enumerable: true,
				configurable: true,
			});
		}
		return svgValue(rect ? rectPrototype : pointPrototype, values);
	}
	for (const spec of [
		["getNumberOfChars", 0, "unsigned"],
		["getComputedTextLength", 0, "float"],
		["getSubStringLength", 2, "float"],
		["getStartPositionOfChar", 1, "point"],
		["getEndPositionOfChar", 1, "point"],
		["getExtentOfChar", 1, "rect"],
		["getRotationOfChar", 1, "float"],
		["getCharNumAtPosition", 1, "signed"],
		["selectSubString", 2, "void"],
	]) {
		const name = spec[0],
			required = spec[1],
			kind = spec[2],
			old = textPrototype[name];
		define(textPrototype, name, {
			configurable: true,
			enumerable: true,
			writable: true,
			value: make(
				function () {
					textReceiver(this);
					if (arguments.length < required)
						throw new TypeErrorValue(
							name + " requires " + required + " argument(s)",
						);
					let args = [];
					if (name === "getCharNumAtPosition") {
						const p = pointInit(arguments[0]);
						args = [p[0], p[1]];
					} else
						for (let i = 0; i < required; i++)
							define(args, i, {
								value: +arguments[i] >>> 0,
								writable: true,
								enumerable: true,
								configurable: true,
							});
					const result = textQuery(this, name, args);
					if (result === undefined) {
						if (
							name === "getNumberOfChars" &&
							ctmHasBox(this) &&
							simpleTextContext(this) &&
							!apply(firstElement, this, [])
						) {
							const source = apply(textContent, this, []);
							const display = apply(property, styles(this), ["display"]);
							if (
								display !== "contents" &&
								source.length <= 1_000_000 &&
								(apply(exec, /^[A-Za-z0-9]+$/, [source]) ||
									(apply(property, styles(this), ["text-transform"]) === "none" &&
										simpleTextSecurityNone(this) &&
										apply(exec, /^[^\s\u0000-\u001f\u007f-\u009f]+(?: [^\s\u0000-\u001f\u007f-\u009f]+)*$/, [source])))
							)
								return source.length;
							if (
								display !== "contents" && source.length <= 1_000_000 &&
								apply(property, styles(this), ["text-transform"]) === "none" &&
								simpleTextSecurityNone(this) &&
								(ns.svgXmlSpace(this) === "preserve" ||
									(!hasExplicitXmlSpace(this) &&
										(apply(property, ns.makeInlineStyleDeclaration(this), ["white-space"]) !== "" ||
											apply(property, ns.makeInlineStyleDeclaration(this), ["white-space-collapse"]) !== ""))) &&
								apply(property, styles(this), ["white-space-collapse"]) === "preserve" &&
								apply(property, styles(this), ["text-wrap-mode"]) === "nowrap" &&
								!apply(exec, /[^\S \t\n\r\f]|[\u0000-\u0008\u000b\u000e-\u001f\u007f-\u009f]/, [source])
							) {
								let count = source.length;
								for (let i = 0; i < source.length; i++) if (source[i] === "\f") count--;
								return count;
							}
							if (
								display !== "contents" && source.length <= 1_000_000 &&
								apply(property, styles(this), ["text-transform"]) === "none" &&
								simpleTextSecurityNone(this) && !hasExplicitXmlSpace(this) &&
								(apply(property, ns.makeInlineStyleDeclaration(this), ["white-space"]) !== "" ||
									apply(property, ns.makeInlineStyleDeclaration(this), ["white-space-collapse"]) !== "") &&
								(apply(property, styles(this), ["white-space-collapse"]) === "preserve" ||
									apply(property, styles(this), ["white-space-collapse"]) === "break-spaces") &&
								apply(property, styles(this), ["text-wrap-mode"]) === "wrap" &&
								!apply(exec, /[^\S \t\n\r\f]|[\u0000-\u0008\u000b\u000e-\u001f\u007f-\u009f]/, [source])
							) {
								let count = 0, visible = false;
								for (let i = 0; i < source.length; i++) {
									const char = source[i];
									if (char !== "\f") count++;
									if (char !== " " && char !== "\t" && char !== "\n" && char !== "\r" && char !== "\f") visible = true;
								}
								return visible ? count : 0;
							}
							if (
								display !== "contents" && source.length <= 1_000_000 &&
								apply(property, styles(this), ["text-transform"]) === "none" &&
								simpleTextSecurityNone(this) && simpleTextCollapsesSpaces(this) &&
								!apply(exec, /[^\S \t\n\r\f]|[\u0000-\u0008\u000b\u000e-\u001f\u007f-\u009f]/, [source])
							) {
								let count = 0, pendingSpace = false;
								for (let i = 0; i < source.length; i++) {
									const char = source[i];
									if (char === " " || char === "\t" || char === "\n" || char === "\r" || char === "\f") pendingSpace = count > 0;
									else {
										if (pendingSpace) count++;
										count++;
										pendingSpace = false;
									}
								}
								return count;
							}
						}
						if (
							required &&
							name !== "getCharNumAtPosition" &&
							(apply(textContent, this, []) === "" ||
								apply(property, styles(this), ["content-visibility"]) ===
									"hidden" ||
								!ctmHasBox(this) ||
								!svgRoot(this))
						)
							throw new Exception(
								"The character index is out of range",
								"IndexSizeError",
							);
						if (name === "getCharNumAtPosition")
							return apply(old, this, [
								{ __proto__: null, x: args[0], y: args[1] },
							]);
						return apply(old, this, args);
					}
					if (kind === "void") return undefined;
					if (kind === "point" || kind === "rect")
						return textPoint(result.value, kind === "rect");
					const value = textNumber(result.value);
					if (
						kind === "unsigned" &&
						(!integer(value) || value < 0 || value > 4294967295)
					)
						throw new Exception(
							"SVG text geometry unavailable",
							"NotSupportedError",
						);
					if (
						kind === "signed" &&
						(!integer(value) || value < -2147483648 || value > 2147483647)
					)
						throw new Exception(
							"SVG text geometry unavailable",
							"NotSupportedError",
						);
					if (kind === "float") {
						const n = fround(value);
						if (!finite(n))
							throw new Exception(
								"SVG text geometry unavailable",
								"NotSupportedError",
							);
						return n;
					}
					return value;
				},
				name,
				required,
			),
		});
	}
	// Group bounds are admitted only when each descendant's local box is proven.
	function simpleGroupBBox(root, shared = null, raw = false) {
		const empty = () => raw ? [0, 0, 0, 0, 0] : ns.makeSVGRect();
		if (!apply(connected, root, [])) return empty();
		let ancestor = apply(parent, root, []),
			depth = 0,
			viewportFound = false;
		while (ancestor) {
			if (++depth > 64)
				throw new Exception(
					"SVG group exceeds the query budget",
					"NotSupportedError",
				);
			const namespace = apply(namespaceOf, ancestor, []),
				name = apply(localName, ancestor, []),
				style = styles(ancestor);
			if (
				namespace === "http://www.w3.org/2000/svg" &&
				name === "foreignObject"
			)
				throw new Exception(
					"SVG group geometry unavailable",
					"NotSupportedError",
				);
			if (namespace === "http://www.w3.org/2000/svg" && name === "svg")
				viewportFound = true;
			if (
				(namespace !== "http://www.w3.org/2000/svg" || name === "svg") &&
				apply(property, style, ["display"]) === "none"
			)
				return empty();
			const visibility = apply(property, style, ["content-visibility"]);
			if (visibility && visibility !== "visible")
				throw new Exception(
					"SVG group geometry unavailable",
					"NotSupportedError",
				);
			ancestor = apply(parent, ancestor, []);
		}
		if (!viewportFound) return empty();
		const ownVisibility = apply(property, styles(root), ["content-visibility"]);
		if (ownVisibility && ownVisibility !== "visible")
			throw new Exception(
				"SVG group geometry unavailable",
				"NotSupportedError",
			);
		const groupWork = shared || create(null),
			matrices = create(null),
			transformedStates = create(null),
			invertibleStates = create(null),
			affineStates = create(null),
			localMatrices = create(null);
		if (!shared) {
			groupWork.used = 0;
			groupWork.visited = 0;
		}
		matrices[0] = [1, 0, 0, 1, 0, 0];
		transformedStates[0] = false;
		invertibleStates[0] = true;
		affineStates[0] = false;
		let node = apply(firstElement, root, []),
			level = 1,
			have = false,
			left = 0,
			top = 0,
			right = 0,
			bottom = 0;
		while (node) {
			if (++groupWork.visited > 1024 || level > 64)
				throw new Exception(
					"SVG group exceeds the query budget",
					"NotSupportedError",
				);
			const name = apply(localName, node, []),
				namespace = apply(namespaceOf, node, []),
				style = styles(node),
				display = apply(property, style, ["display"]);
			let descend = false;
			if (namespace !== "http://www.w3.org/2000/svg")
				throw new Exception(
					"SVG group geometry unavailable",
					"NotSupportedError",
				);
			if (display !== "none") {
				if (display === "contents")
					throw new Exception(
						"SVG group geometry unavailable",
						"NotSupportedError",
					);
				const visibility = apply(property, style, ["content-visibility"]);
				if (visibility && visibility !== "visible")
					throw new Exception(
						"SVG group geometry unavailable",
						"NotSupportedError",
					);
				const keys = [
					"transform",
					"translate",
					"rotate",
					"scale",
					"perspective",
					"offset-path",
				];
				for (let i = 0; i < keys.length; i++) {
					const value = apply(property, style, [keys[i]]);
					if (value && value !== "none")
						throw new Exception(
							"SVG group geometry unavailable",
							"NotSupportedError",
						);
				}
				const zoom = apply(property, style, ["zoom"]);
				if (
					zoom &&
					zoom !== "1" &&
					zoom !== "1.0" &&
					zoom !== "normal" &&
					zoom !== "100%"
				)
					throw new Exception(
						"SVG group geometry unavailable",
						"NotSupportedError",
					);
				let local = [1, 0, 0, 1, 0, 0];
				const authored = ns.svgTransformAuthored(style),
					attribute = read(node, "transform");
				if (attribute && !authored) {
					groupWork.used += attribute.length;
					if (groupWork.used > 1_000_000)
						throw new Exception(
							"SVG group geometry exceeds the query budget",
							"NotSupportedError",
						);
					if (
						!apply(
							exec,
							/^[ \t\n\r\f]*(?:matrix|translate|scale|rotate)\([^()]*\)[ \t\n\r\f]*$/,
							[attribute],
						)
					)
						throw new Exception(
							"SVG group geometry unavailable",
							"NotSupportedError",
						);
					const origin = apply(property, style, ["transform-origin"]);
					if (origin && origin !== "0px 0px" && origin !== "0px 0px 0px")
						throw new Exception(
							"SVG group geometry unavailable",
							"NotSupportedError",
						);
					const turn = apply(
						exec,
						/^[ \t\n\r\f]*rotate\([ \t\n\r\f]*([+-]?[0-9]+)(?:[ \t\n\r\f]+([+-]?[0-9]+)[ \t\n\r\f]+([+-]?[0-9]+))?[ \t\n\r\f]*\)[ \t\n\r\f]*$/,
						[attribute],
					);
					if (turn) {
						const degrees = parseNumber(turn[1]);
						if (abs(degrees) > 1048576 || degrees % 90 !== 0)
							throw new Exception(
								"SVG group geometry unavailable",
								"NotSupportedError",
							);
						const angle = ((degrees % 360) + 360) % 360;
						local =
							angle === 90
								? [0, 1, -1, 0, 0, 0]
								: angle === 180
									? [-1, 0, 0, -1, 0, 0]
									: angle === 270
										? [0, -1, 1, 0, 0, 0]
										: [1, 0, 0, 1, 0, 0];
						if (turn[2] !== undefined) {
							const cx = parseNumber(turn[2]),
								cy = parseNumber(turn[3]);
							if (abs(cx) > 1048576 || abs(cy) > 1048576)
								throw new Exception(
									"SVG group geometry unavailable",
									"NotSupportedError",
								);
							local[4] = cx - local[0] * cx - local[2] * cy;
							local[5] = cy - local[1] * cx - local[3] * cy;
						}
					} else {
						if (apply(exec, /^[ \t\n\r\f]*rotate\(/, [attribute]))
							throw new Exception(
								"SVG group geometry unavailable",
								"NotSupportedError",
							);
						local = transformNative(attribute, true);
					}
					if (!local)
						throw new Exception("SVG group geometry unavailable", "NotSupportedError");
					const allowFractional = !transformedStates[level - 1];
					for (let i = 0; i < 6; i++) {
						const scaled = local[i] * (allowFractional ? 64 : 1);
						if (!integer(scaled) || abs(scaled) > 8388608)
							throw new Exception("SVG group geometry unavailable", "NotSupportedError");
					}
				}
				const fractionalLocal =
					!integer(local[0]) || !integer(local[1]) || !integer(local[2]) ||
					!integer(local[3]) || !integer(local[4]) || !integer(local[5]);
				const matrixGrid = fractionalLocal ? 64 : 1;
				const localMonomial =
					(local[1] === 0 && local[2] === 0) ||
					(local[0] === 0 && local[3] === 0);
				const affineChain = affineStates[level - 1] || !localMonomial;
				const singular = local[0] * local[3] - local[1] * local[2] === 0;
				let groupBox = null;
				if (name === "g" && (affineChain || singular || fractionalLocal)) {
					const child = apply(firstElement, node, []);
					if (fractionalLocal || singular || !child || apply(nextElement, child, []))
						groupBox = simpleGroupBBox(node, groupWork, true);
				}
				const prior = matrices[level - 1];
				const factors = [
					local[0],
					local[1],
					local[2],
					local[3],
					local[4],
					local[5],
					prior[0] * local[0],
					prior[2] * local[1],
					prior[1] * local[0],
					prior[3] * local[1],
					prior[0] * local[2],
					prior[2] * local[3],
					prior[1] * local[2],
					prior[3] * local[3],
					prior[0] * local[4],
					prior[2] * local[5],
					prior[1] * local[4],
					prior[3] * local[5],
				];
				for (let i = 0; i < factors.length; i++)
					if (!integer(factors[i] * matrixGrid) || abs(factors[i] * matrixGrid) > 8388608)
						throw new Exception(
							"SVG group geometry unavailable",
							"NotSupportedError",
						);
				const matrix = matrixProduct(prior, local);
				for (let i = 0; i < 6; i++)
					if (!integer(matrix[i] * matrixGrid) || abs(matrix[i] * matrixGrid) > 8388608)
						throw new Exception(
							"SVG group geometry unavailable",
							"NotSupportedError",
						);
				const transformed =
					transformedStates[level - 1] ||
					local[0] !== 1 ||
					local[1] !== 0 ||
					local[2] !== 0 ||
					local[3] !== 1 ||
					local[4] !== 0 ||
					local[5] !== 0;
				if (name === "g" && !groupBox) {
					descend = true;
					matrices[level] = matrix;
					transformedStates[level] = transformed;
					invertibleStates[level] =
						invertibleStates[level - 1] &&
						!singular;
					localMatrices[level] = local;
					affineStates[level] = affineChain;
				} else if (
					groupBox ||
					name === "rect" ||
					name === "circle" ||
					name === "ellipse" ||
					name === "line" ||
					name === "path" ||
					name === "polyline" ||
					name === "polygon"
				) {
					const monomial =
						(matrix[1] === 0 && matrix[2] === 0) ||
						(matrix[0] === 0 && matrix[3] === 0);
					if ((!monomial || affineStates[level - 1]) && !invertibleStates[level - 1])
						throw new Exception(
							"SVG group geometry unavailable",
							"NotSupportedError",
						);
					const pathLike =
						name === "path" || name === "polyline" || name === "polygon";
					const box = groupBox || query(node, name, pathLike ? 5 : 4, 0, 0, groupWork),
						x = fround(box[0]),
						y = fround(box[1]),
						w = fround(box[2]),
						h = fround(box[3]);
					if (groupBox ? box[4] === 1 : pathLike ? box[4] === 1 : name === "line" || (w > 0 && h > 0)) {
						const x2 = fround(x + w),
							y2 = fround(y + h),
							coordinateGrid = integer(x) && integer(y) && integer(w) &&
								integer(h) && integer(x2) && integer(y2) ? 1 :
								integer(x * 64) && integer(y * 64) && integer(w * 64) &&
								integer(h * 64) && integer(x2 * 64) && integer(y2 * 64) ? 64 : 4096,
							grid = coordinateGrid * matrixGrid;
						if (coordinateGrid === 4096 && !groupBox && (transformed || shared))
							throw new Exception("SVG group geometry unavailable", "NotSupportedError");
						if (transformed) {
							if ((!monomial && transformedStates[level - 1]) || affineStates[level - 1]) {
								let bound = max(abs(x), abs(y), abs(x2), abs(y2));
								for (let depth = level; depth > 0; depth--) {
									const step = depth === level ? local : localMatrices[depth];
									bound = max(
										(abs(step[0]) + abs(step[2])) * bound + abs(step[4]),
										(abs(step[1]) + abs(step[3])) * bound + abs(step[5]),
									);
									if (!finite(bound) || bound * grid > 8388608)
										throw new Exception("SVG group geometry unavailable", "NotSupportedError");
								}
							}
							const values = [
								x,
								y,
								w,
								h,
								x2,
								y2,
								matrix[0],
								matrix[1],
								matrix[2],
								matrix[3],
								matrix[4],
								matrix[5],
								matrix[0] * x,
								matrix[0] * x2,
								matrix[1] * x,
								matrix[1] * x2,
								matrix[2] * y,
								matrix[2] * y2,
								matrix[3] * y,
								matrix[3] * y2,
							];
							for (let i = 0; i < values.length; i++) {
								const valueGrid = i < 6 ? coordinateGrid : i < 12 ? matrixGrid : grid;
								const scaled = values[i] * valueGrid;
								if (!integer(scaled) || abs(scaled) > 8388608)
									throw new Exception(
										"SVG group geometry unavailable",
										"NotSupportedError",
									);
							}
							if (grid !== 1) {
								const outputs = [
									matrix[0] * x + matrix[2] * y + matrix[4],
									matrix[0] * x2 + matrix[2] * y2 + matrix[4],
									matrix[1] * x + matrix[3] * y + matrix[5],
									matrix[1] * x2 + matrix[3] * y2 + matrix[5],
								];
								for (let i = 0; i < outputs.length; i++)
									if (abs(outputs[i] * grid) > 8388608)
										throw new Exception("SVG group geometry unavailable", "NotSupportedError");
							}
						}
						let l, t, r, b;
						if (affineStates[level - 1]) {
							l = x; t = y; r = x2; b = y2;
							for (let depth = level; depth > 0; depth--) {
								const step = depth === level ? local : localMatrices[depth];
								const x0 = fround(step[0] * l + step[2] * t + step[4]);
								const x1 = fround(step[0] * r + step[2] * t + step[4]);
								const x2 = fround(step[0] * l + step[2] * b + step[4]);
								const x3 = fround(step[0] * r + step[2] * b + step[4]);
								const y0 = fround(step[1] * l + step[3] * t + step[5]);
								const y1 = fround(step[1] * r + step[3] * t + step[5]);
								const y2 = fround(step[1] * l + step[3] * b + step[5]);
								const y3 = fround(step[1] * r + step[3] * b + step[5]);
								l = min(x0, x1, x2, x3); r = max(x0, x1, x2, x3);
								t = min(y0, y1, y2, y3); b = max(y0, y1, y2, y3);
							}
						} else {
							const xa = fround(matrix[0] * x + matrix[2] * y + matrix[4]),
								xb = fround(matrix[0] * x2 + matrix[2] * y2 + matrix[4]),
								ya = fround(matrix[1] * x + matrix[3] * y + matrix[5]),
								yb = fround(matrix[1] * x2 + matrix[3] * y2 + matrix[5]);
							l = min(xa, xb);
							t = min(ya, yb);
							r = max(xa, xb);
							b = max(ya, yb);
							if (!monomial) {
								const sums = [
									matrix[0] * x + matrix[2] * y,
									matrix[0] * x2 + matrix[2] * y,
									matrix[0] * x + matrix[2] * y2,
									matrix[0] * x2 + matrix[2] * y2,
									matrix[1] * x + matrix[3] * y,
									matrix[1] * x2 + matrix[3] * y,
									matrix[1] * x + matrix[3] * y2,
									matrix[1] * x2 + matrix[3] * y2,
								];
								for (let i = 0; i < sums.length; i++)
									if (
										abs(sums[i] * grid) > 8388608 ||
										abs((sums[i] + matrix[i < 4 ? 4 : 5]) * grid) > 8388608
									)
										throw new Exception(
											"SVG group geometry unavailable",
											"NotSupportedError",
										);
								const xc = fround(sums[1] + matrix[4]),
									xd = fround(sums[2] + matrix[4]),
									yc = fround(sums[5] + matrix[5]),
									yd = fround(sums[6] + matrix[5]);
								l = min(l, xc, xd);
								r = max(r, xc, xd);
								t = min(t, yc, yd);
								b = max(b, yc, yd);
							}
						}
						if (!finite(l) || !finite(t) || !finite(r) || !finite(b))
							throw new Exception(
								"SVG group geometry unavailable",
								"NotSupportedError",
							);
						if (!have) {
							left = l;
							top = t;
							right = r;
							bottom = b;
							have = true;
						} else {
							left = min(left, l);
							top = min(top, t);
							right = max(right, r);
							bottom = max(bottom, b);
						}
					}
				} else
					throw new Exception(
						"SVG group geometry unavailable",
						"NotSupportedError",
					);
			}
			let next = descend ? apply(firstElement, node, []) : null;
			if (next) {
				node = next;
				level++;
				continue;
			}
			while (node !== root && !(next = apply(nextElement, node, []))) {
				node = apply(parent, node, []);
				level--;
			}
			node = node === root ? null : next;
		}
		function enclosingSpan(low, high) {
			const size = fround(high - low);
			if (fround(low + size) >= high) return size;
			const step = max(abs(size) * 2 ** -24, 2 ** -150) * 1.0000001;
			const next = fround(size + step);
			return finite(next) ? next : size;
		}
		if (!have) return empty();
		const width = enclosingSpan(left, right), height = enclosingSpan(top, bottom);
		if (raw) return [left, top, width, height, 1];
		return svgValue(rectPrototype, [left, top, width, height]);
	}
	const originalBBox = SVGGraphicsElement.prototype.getBBox;
	define(SVGGraphicsElement.prototype, "getBBox", {
		value: make(
			function () {
				apply(brand, this, []);
				const tag = apply(localName, this, []);
				if (tag === "g") return simpleGroupBBox(this);
				if (tag === "text" || tag === "tspan" || tag === "textPath") {
					const result = textQuery(this, "getBBox", []);
					if (result !== undefined) return textPoint(result.value, true);
				}
				if (!geometry[tag]) return apply(originalBBox, this, arguments);
				if (!rendered(this)) return ns.makeSVGRect();
				const values = query(
					this,
					tag,
					tag === "path" || tag === "polyline" || tag === "polygon" ? 5 : 4,
				);
				return svgValue(rectPrototype, [
					fround(values[0]),
					fround(values[1]),
					fround(values[2]),
					fround(values[3]),
				]);
			},
			"getBBox",
			0,
		),
		writable: true,
		enumerable: true,
		configurable: true,
	});
	method("getTotalLength", 0, function () {
		const tag = receiver(this);
		requireLayout(this, tag);
		return fround(query(this, tag, 0)[0]);
	});
	method("getPointAtLength", 1, function (distance) {
		const tag = receiver(this);
		if (!arguments.length)
			throw new TypeErrorValue("getPointAtLength requires 1 argument");
		distance = fround(+distance);
		if (!finite(distance))
			throw new TypeErrorValue("The provided float value is non-finite");
		requireLayout(this, tag);
		const result = query(this, tag, 1, distance);
		if (!result.length)
			throw new Exception("The element has no geometry", "InvalidStateError");
		return svgValue(pointPrototype, [fround(result[0]), fround(result[1])]);
	});
	function hit(operation) {
		return function (point) {
			const tag = receiver(this),
				xy = pointInit(point);
			if (!finite(xy[0]) || !finite(xy[1])) return false;
			if (!rendered(this)) return false;
			return query(this, tag, operation, xy[0], xy[1])[0] === 1;
		};
	}
	method("isPointInFill", 0, hit(2));
	method("isPointInStroke", 0, hit(3));
	const matrixProto = SVGMatrix.prototype;
	const matrixSetters = ["a", "b", "c", "d", "e", "f"].map(
		(key) => Object.getOwnPropertyDescriptor(matrixProto, key).set,
	);
	function matrixProduct(a, b) {
		return [
			a[0] * b[0] + a[2] * b[1],
			a[1] * b[0] + a[3] * b[1],
			a[0] * b[2] + a[2] * b[3],
			a[1] * b[2] + a[3] * b[3],
			a[0] * b[4] + a[2] * b[5] + a[4],
			a[1] * b[4] + a[3] * b[5] + a[5],
		];
	}

	function svgViewportMatrix(node, style) {
		const nested = !!svgRoot(node);
		function length(name, axis, fallback) {
			const source = read(node, name);
			if (!source) return fallback;
			if (source.length > 1_000_000)
				throw new Exception(
					"SVG viewport exceeds query budget",
					"NotSupportedError",
				);
			const numeric =
				/^[ \t\n\r\f]*[+-]?(?:\d*\.\d+|\d+)(?:[eE][+-]?\d+)?(?:%|[a-zA-Z]+)?[ \t\n\r\f]*$/;
			const math = /^[ \t\n\r\f]*(?:calc|min|max|clamp)\(/i;
			if (!apply(exec, numeric, [source]) && !apply(exec, math, [source]))
				return fallback;
			const parts = ns.svgLengthParts(source, style);
			if (!parts) return fallback;
			let n = (parts[""] || 0) + (parts.px || 0);
			if (parts["%"]) {
				const base = viewportBasis(node, axis);
				if (base === null)
					throw new Exception(
						"SVG viewport size unavailable",
						"NotSupportedError",
					);
				if (base !== 0) n += (parts["%"] * base) / 100;
			}
			if (n !== n) return fallback;
			const low = name === "width" || name === "height" ? 0 : -33554428;
			return fround(max(low, min(33554428, n)));
		}
		let x = nested ? length("x", "x", 0) : 0,
			y = nested ? length("y", "y", 0) : 0;
		const source = read(node, "viewBox");
		if (source.length > 256)
			throw new Exception(
				"SVG viewport exceeds query budget",
				"NotSupportedError",
			);
		const m = apply(
			exec,
			/^[ \t\n\r\f]*([+-]?(?:\d*\.\d+|\d+)(?:[eE][+-]?\d+)?)(?:[ \t\n\r\f]*,[ \t\n\r\f]*|[ \t\n\r\f]+)([+-]?(?:\d*\.\d+|\d+)(?:[eE][+-]?\d+)?)(?:[ \t\n\r\f]*,[ \t\n\r\f]*|[ \t\n\r\f]+)([+-]?(?:\d*\.\d+|\d+)(?:[eE][+-]?\d+)?)(?:[ \t\n\r\f]*,[ \t\n\r\f]*|[ \t\n\r\f]+)([+-]?(?:\d*\.\d+|\d+)(?:[eE][+-]?\d+)?)[ \t\n\r\f]*$/,
			[source],
		);
		if (!m) return [1, 0, 0, 1, x, y];
		const bx = fround(+m[1]),
			by = fround(+m[2]),
			bw = fround(+m[3]),
			bh = fround(+m[4]);
		if (
			!finite(bx) ||
			!finite(by) ||
			!finite(bw) ||
			!finite(bh) ||
			bw <= 0 ||
			bh <= 0
		)
			return [1, 0, 0, 1, x, y];
		let width, height;
		if (!nested) {
			const provider = viewportProvider(node);
			let box = null;
			try {
				if (typeof provider === "function") box = provider(node);
			} catch (_) {}
			if (
				box &&
				typeof box[2] === "number" &&
				typeof box[3] === "number" &&
				finite(box[2]) &&
				finite(box[3]) &&
				box[2] >= 0 &&
				box[3] >= 0
			) {
				width = box[2];
				height = box[3];
			}
		}
		if (!nested && (width === undefined || height === undefined))
			throw new Exception("SVG viewport size unavailable", "NotSupportedError");
		if (width === undefined)
			width = length("width", "x", viewportBasis(node, "x"));
		if (height === undefined)
			height = length("height", "y", viewportBasis(node, "y"));
		if (width === null || height === null)
			throw new Exception("SVG viewport size unavailable", "NotSupportedError");
		if (width <= 0 || height <= 0) return [1, 0, 0, 1, x, y];
		let sx = width / bw,
			sy = height / bh;
		const aspect = read(node, "preserveAspectRatio");
		const none = apply(
			exec,
			/^[ \t\n\r\f]*none(?:[ \t\n\r\f]+(?:meet|slice))?[ \t\n\r\f]*$/,
			[aspect],
		);
		if (!none) {
			let am = apply(
				exec,
				/^[ \t\n\r\f]*x(Min|Mid|Max)Y(Min|Mid|Max)(?:[ \t\n\r\f]+(meet|slice))?[ \t\n\r\f]*$/,
				[aspect],
			);
			if (!am) am = ["", "Mid", "Mid", "meet"];
			if (am) {
				const scale = am[3] === "slice" ? max(sx, sy) : min(sx, sy);
				sx = sy = scale;
				const dx = width - bw * scale,
					dy = height - bh * scale;
				x += am[1] === "Mid" ? dx / 2 : am[1] === "Max" ? dx : 0;
				y += am[2] === "Mid" ? dy / 2 : am[2] === "Max" ? dy : 0;
			}
		}
		return [sx, 0, 0, sy, x - bx * sx, y - by * sy];
	}
	function ctmReceiver(element) {
		apply(brand, element, []);
		const valid = {
			__proto__: null,
			svg: 1,
			g: 1,
			rect: 1,
			circle: 1,
			ellipse: 1,
			line: 1,
			path: 1,
			polygon: 1,
			polyline: 1,
			use: 1,
			image: 1,
			text: 1,
			tspan: 1,
			textPath: 1,
			defs: 1,
			symbol: 1,
			switch: 1,
			a: 1,
			foreignObject: 1,
		};
		if (!valid[apply(localName, element, [])])
			throw new TypeErrorValue("Illegal invocation");
	}

	function ctmHasBox(element) {
		if (!apply(connected, element, [])) return false;
		let node = element,
			depth = 0;
		while (node) {
			if (++depth > 512)
				throw new Exception(
					"SVG transform exceeds the query budget",
					"NotSupportedError",
				);
			const namespace = apply(namespaceOf, node, []),
				name = apply(localName, node, []);
			if (
				node === element ||
				namespace !== "http://www.w3.org/2000/svg" ||
				name === "svg"
			) {
				if (apply(property, styles(node), ["display"]) === "none") return false;
			}
			node = apply(parent, node, []);
		}
		return true;
	}
	function localCTM(element, full = false, raw = false) {
		ctmReceiver(element);
		if (!ctmHasBox(element))
			return raw ? [1, 0, 0, 1, 0, 0] : ns.makeSVGMatrix();
		let node = element,
			result = [1, 0, 0, 1, 0, 0],
			depth = 0;
		while (node) {
			if (++depth > 512)
				throw new Exception(
					"SVG transform exceeds the query budget",
					"NotSupportedError",
				);
			if (apply(namespaceOf, node, []) !== "http://www.w3.org/2000/svg") break;
			const name = apply(localName, node, []),
				snapshot = styles(node);
			if (name === "svg")
				result = matrixProduct(svgViewportMatrix(node, snapshot), result);
			const computed = apply(property, snapshot, ["transform"]);
			const cssTransform =
				ns.svgTransformAuthored(snapshot) || (computed && computed !== "none");
			let transform = cssTransform ? computed : read(node, "transform");
			if (transform && transform !== "none") {
				let parsed = transformNative(transform, !cssTransform);
				if (!parsed && !cssTransform) parsed = [1, 0, 0, 1, 0, 0];
				if (!parsed)
					throw new Exception(
						"SVG transform cannot be resolved",
						"NotSupportedError",
					);
				const origin = apply(property, snapshot, ["transform-origin"]);
				if (origin && origin !== "0px 0px" && origin !== "0px 0px 0px") {
					const match = apply(
						exec,
						/^([+-]?(?:\d*\.\d+|\d+)(?:[eE][+-]?\d+)?)px\s+([+-]?(?:\d*\.\d+|\d+)(?:[eE][+-]?\d+)?)px(?:\s+0px)?$/,
						[origin],
					);
					if (!match)
						throw new Exception(
							"SVG transform origin cannot be resolved",
							"NotSupportedError",
						);
					const ox = +match[1],
						oy = +match[2];
					parsed = matrixProduct(matrixProduct([1, 0, 0, 1, ox, oy], parsed), [
						1,
						0,
						0,
						1,
						-ox,
						-oy,
					]);
				}
				result = matrixProduct(parsed, result);
			}
			if (!full && name === "svg" && (node !== element || !svgRoot(node)))
				break;
			node = apply(parent, node, []);
		}
		if (raw) return result;
		const output = ns.makeSVGMatrix();
		for (let i = 0; i < 6; i++) apply(matrixSetters[i], output, [result[i]]);
		return output;
	}
	ns.svgScreenLocalMatrix = (element) => localCTM(element, true, true);
	const oldScreenCTM = SVGGraphicsElement.prototype.getScreenCTM;
	define(SVGGraphicsElement.prototype, "getScreenCTM", {
		value: make(
			function () {
				ctmReceiver(this);
				if (!apply(connected, this, [])) return ns.makeSVGMatrix();
				const provider = screenCTMProvider(this);
				if (typeof provider !== "function")
					return apply(oldScreenCTM, this, []);
				const values = provider(this);
				if (values === undefined) return apply(oldScreenCTM, this, []);
				if (!values || typeof values !== "object")
					throw new Exception(
						"SVG screen geometry unavailable",
						"NotSupportedError",
					);
				const output = ns.makeSVGMatrix();
				for (let i = 0; i < 6; i++) {
					if (typeof values[i] !== "number" || !finite(values[i]))
						throw new Exception(
							"SVG screen geometry unavailable",
							"NotSupportedError",
						);
					apply(matrixSetters[i], output, [values[i]]);
				}
				return output;
			},
			"getScreenCTM",
			0,
		),
		writable: true,
		enumerable: true,
		configurable: true,
	});
	define(SVGGraphicsElement.prototype, "getCTM", {
		value: make(
			function () {
				return localCTM(this);
			},
			"getCTM",
			0,
		),
		writable: true,
		enumerable: true,
		configurable: true,
	});
})();
