// HTML table algorithms over live native nodes; geometry belongs to the embedder.
(function () {
	"use strict";
	const g = globalThis,
		ns = __tsNs,
		make = ns.makeNativeFunction;
	const collection = ns.tableCollectionFactory;
	delete ns.tableCollectionFactory;
	const apply = Reflect.apply,
		define = Object.defineProperty,
		own = Object.hasOwn;
	const StringValue = String,
		TypeErrorValue = TypeError,
		finite = Number.isFinite,
		trunc = Math.trunc,
		min = Math.min;
	const exec = RegExp.prototype.exec,
		indexOf = Array.prototype.indexOf,
		lower = String.prototype.toLowerCase;
	const first = Object.getOwnPropertyDescriptor(
		Node.prototype,
		"firstChild",
	).get;
	const next = Object.getOwnPropertyDescriptor(
		Node.prototype,
		"nextSibling",
	).get;
	const parent = Object.getOwnPropertyDescriptor(
		Node.prototype,
		"parentNode",
	).get;
	const documentOf = Object.getOwnPropertyDescriptor(
		Node.prototype,
		"ownerDocument",
	).get;
	const type = Object.getOwnPropertyDescriptor(Node.prototype, "nodeType").get;
	const local = Object.getOwnPropertyDescriptor(
		Element.prototype,
		"localName",
	).get;
	const namespace = Object.getOwnPropertyDescriptor(
		Element.prototype,
		"namespaceURI",
	).get;
	const get = Element.prototype.getAttribute,
		set = Element.prototype.setAttribute,
		has = Element.prototype.hasAttribute,
		remove = Element.prototype.removeAttribute;
	const insert = Node.prototype.insertBefore,
		removeChild = Node.prototype.removeChild,
		create = Document.prototype.createElementNS;
	const HTML = "http://www.w3.org/1999/xhtml";
	const createMap = Object.create;
	const checks = createMap(null);
	const check = (tags) =>
		checks[tags] ||
		(checks[tags] = ns.domAccessor("nodeType", false, "HTML:" + tags));
	const tag = (node) =>
		node !== null &&
		apply(type, node, []) === 1 &&
		apply(namespace, node, []) === HTML
			? apply(local, node, [])
			: "";
	const children = (node, names) => {
		const rows = [];
		for (
			let child = apply(first, node, []);
			child;
			child = apply(next, child, [])
		) {
			const name = tag(child);
			if (names[name]) rows[rows.length] = child;
		}
		return rows;
	};
	const TR = { __proto__: null, tr: true },
		TD = { __proto__: null, td: true, th: true },
		TBODY = { __proto__: null, tbody: true };
	const tableRows = (table) => {
		const heads = [],
			middle = [],
			feet = [];
		for (
			let child = apply(first, table, []);
			child;
			child = apply(next, child, [])
		) {
			const name = tag(child);
			if (name === "tr") middle[middle.length] = child;
			else if (name === "thead" || name === "tbody" || name === "tfoot") {
				const target =
						name === "thead" ? heads : name === "tfoot" ? feet : middle,
					rows = children(child, TR);
				for (let i = 0; i < rows.length; i++) target[target.length] = rows[i];
			}
		}
		for (let i = 0; i < middle.length; i++) heads[heads.length] = middle[i];
		for (let i = 0; i < feet.length; i++) heads[heads.length] = feet[i];
		return heads;
	};
	const string = (value) => {
		if (typeof value === "symbol")
			throw new TypeErrorValue("Cannot convert a Symbol to a string");
		return StringValue(value);
	};
	const long = (value) => {
		const number = +value;
		if (!finite(number) || number === 0) return 0;
		const uint = ((trunc(number) % 4294967296) + 4294967296) % 4294967296;
		return uint >= 2147483648 ? uint - 4294967296 : uint;
	};
	const fresh = (owner, name) =>
		apply(create, apply(documentOf, owner, []), [HTML, name]);
	const append = (owner, node, before = null) =>
		apply(insert, owner, [node, before]);
	const detach = (node) => {
		const owner = apply(parent, node, []);
		// Callers just selected this child from a live native list.
		apply(removeChild, owner, [node]);
	};
	const lenient = {
		__proto__: null,
		caption: true,
		tHead: true,
		tFoot: true,
		colSpan: true,
		rowSpan: true,
		span: true,
	};
	const property = (owner, tags, name, read, write) => {
		const proto = g[owner].prototype;
		if (own(proto, name)) return;
		const brand = check(tags);
		define(proto, name, {
			enumerable: true,
			configurable: true,
			get: make(
				function () {
					apply(brand, this, []);
					return read(this);
				},
				"get " + name,
				0,
			),
			set: write
				? make(
						function (value) {
							apply(brand, this, []);
							if (!arguments.length && !lenient[name])
								throw new TypeErrorValue("A setter argument is required");
							write(this, value);
						},
						"set " + name,
						1,
					)
				: undefined,
		});
	};
	const method = (owner, tags, name, length, fn) => {
		const brand = check(tags);
		define(g[owner].prototype, name, {
			enumerable: true,
			configurable: true,
			writable: true,
			value: make(
				function () {
					apply(brand, this, []);
					return apply(fn, this, arguments);
				},
				name,
				length,
			),
		});
	};
	const reflect = (owner, tags, names, legacyNull = false) => {
		for (const name of names) {
			const attribute =
				name === "ch"
					? "char"
					: name === "chOff"
						? "charoff"
						: apply(lower, name, []);
			property(
				owner,
				tags,
				name,
				(node) => apply(get, node, [attribute]) ?? "",
				(node, value) =>
					apply(set, node, [
						attribute,
						legacyNull && value === null ? "" : string(value),
					]),
			);
		}
	};
	const direct = (table, name) => {
		const names = createMap(null);
		names[name] = true;
		return children(table, names)[0] ?? null;
	};
	const placeSection = (table, node, name) => {
		if (name === "caption") append(table, node, apply(first, table, []));
		else if (name === "thead") {
			let before = null;
			for (
				let child = apply(first, table, []);
				child;
				child = apply(next, child, [])
			) {
				const tagName = tag(child);
				if (tagName && tagName !== "caption" && tagName !== "colgroup") {
					before = child;
					break;
				}
			}
			append(table, node, before);
		} else if (name === "tbody") {
			const bodies = children(table, TBODY),
				last = bodies[bodies.length - 1];
			append(table, node, last ? apply(next, last, []) : null);
		} else append(table, node);
		return node;
	};
	const makeSection = (table, name) =>
		placeSection(table, fresh(table, name), name);

	for (const [name, key] of [
		["caption", "caption"],
		["thead", "tHead"],
		["tfoot", "tFoot"],
	]) {
		property(
			"HTMLTableElement",
			"table",
			key,
			(table) => direct(table, name),
			(table, value) => {
				if (value !== null && value !== undefined)
					apply(check(name), value, []);
				const current = direct(table, name);
				if (current) detach(current);
				if (value !== null && value !== undefined)
					placeSection(table, value, name);
			},
		);
		const suffix =
			key === "caption" ? "Caption" : key === "tHead" ? "THead" : "TFoot";
		method("HTMLTableElement", "table", "create" + suffix, 0, function () {
			return direct(this, name) ?? makeSection(this, name);
		});
		method("HTMLTableElement", "table", "delete" + suffix, 0, function () {
			const node = direct(this, name);
			if (node) detach(node);
		});
	}
	method("HTMLTableElement", "table", "createTBody", 0, function () {
		return makeSection(this, "tbody");
	});
	property("HTMLTableElement", "table", "rows", (node) =>
		collection(node, "table.rows", () => tableRows(node)),
	);
	property("HTMLTableElement", "table", "tBodies", (node) =>
		collection(node, "table.bodies", () => children(node, TBODY)),
	);
	property("HTMLTableSectionElement", "thead|tbody|tfoot", "rows", (node) =>
		collection(node, "table.rows", () => children(node, TR)),
	);
	property("HTMLTableRowElement", "tr", "cells", (node) =>
		collection(node, "table.cells", () => children(node, TD)),
	);
	property("HTMLTableRowElement", "tr", "rowIndex", (node) => {
		const owner = apply(parent, node, []),
			kind = tag(owner);
		const table =
			kind === "table"
				? owner
				: kind === "thead" || kind === "tbody" || kind === "tfoot"
					? apply(parent, owner, [])
					: null;
		return tag(table) === "table"
			? apply(indexOf, tableRows(table), [node])
			: -1;
	});
	property("HTMLTableRowElement", "tr", "sectionRowIndex", (node) => {
		const owner = apply(parent, node, []),
			kind = tag(owner);
		return kind === "table" ||
			kind === "thead" ||
			kind === "tbody" ||
			kind === "tfoot"
			? apply(indexOf, children(owner, TR), [node])
			: -1;
	});
	property("HTMLTableCellElement", "td|th", "cellIndex", (node) => {
		const owner = apply(parent, node, []);
		return tag(owner) === "tr"
			? apply(indexOf, children(owner, TD), [node])
			: -1;
	});
	const invalid = () => {
		throw new ns.DOMException(
			"The index is outside the collection.",
			"IndexSizeError",
		);
	};
	const deleteAt = (rows, index) => {
		if (index === -1) index = rows.length - 1;
		else if (index < 0 || index >= rows.length) invalid();
		if (rows.length) detach(rows[index]);
	};
	for (const [owner, tags, rows, child] of [
		["HTMLTableElement", "table", tableRows, "tr"],
		[
			"HTMLTableSectionElement",
			"thead|tbody|tfoot",
			(node) => children(node, TR),
			"tr",
		],
		["HTMLTableRowElement", "tr", (node) => children(node, TD), "td"],
	]) {
		const suffix = child === "td" ? "Cell" : "Row";
		method(owner, tags, "delete" + suffix, 1, function (index) {
			if (!arguments.length) throw new TypeErrorValue("An index is required");
			const converted = long(index);
			deleteAt(rows(this), converted);
		});
		method(owner, tags, "insert" + suffix, 0, function (index) {
			index = index === undefined ? -1 : long(index);
			const list = rows(this);
			if (index < -1 || index > list.length) invalid();
			let target = this,
				before = null;
			if (owner === "HTMLTableElement") {
				if (!list.length) {
					const bodies = children(this, TBODY);
					target = bodies[bodies.length - 1] ?? makeSection(this, "tbody");
				} else {
					const row =
						index === -1 || index === list.length
							? list[list.length - 1]
							: list[index];
					target = apply(parent, row, []);
					if (index !== -1 && index !== list.length) before = row;
				}
			} else if (index !== -1 && index !== list.length) before = list[index];
			const node = fresh(this, child);
			append(target, node, before);
			return node;
		});
	}
	reflect("HTMLTableElement", "table", [
		"align",
		"border",
		"frame",
		"rules",
		"summary",
		"width",
	]);
	reflect(
		"HTMLTableElement",
		"table",
		["bgColor", "cellPadding", "cellSpacing"],
		true,
	);
	reflect("HTMLTableCaptionElement", "caption", ["align"]);
	reflect("HTMLTableSectionElement", "thead|tbody|tfoot", [
		"align",
		"ch",
		"chOff",
		"vAlign",
	]);
	reflect("HTMLTableRowElement", "tr", ["align", "ch", "chOff", "vAlign"]);
	reflect("HTMLTableRowElement", "tr", ["bgColor"], true);
	reflect("HTMLTableCellElement", "td|th", [
		"headers",
		"align",
		"axis",
		"height",
		"width",
		"ch",
		"chOff",
		"vAlign",
		"abbr",
	]);
	reflect("HTMLTableCellElement", "td|th", ["bgColor"], true);
	reflect("HTMLTableColElement", "col|colgroup", [
		"align",
		"ch",
		"chOff",
		"vAlign",
		"width",
	]);
	property(
		"HTMLTableCellElement",
		"td|th",
		"scope",
		(node) => {
			const value = apply(lower, apply(get, node, ["scope"]) ?? "", []);
			return value === "row" ||
				value === "col" ||
				value === "rowgroup" ||
				value === "colgroup"
				? value
				: "";
		},
		(node, value) => apply(set, node, ["scope", string(value)]),
	);
	property(
		"HTMLTableCellElement",
		"td|th",
		"noWrap",
		(node) => apply(has, node, ["nowrap"]),
		(node, value) => {
			if (value) apply(set, node, ["nowrap", ""]);
			else apply(remove, node, ["nowrap"]);
		},
	);
	for (const [owner, tags, name, max, zero] of [
		["HTMLTableCellElement", "td|th", "colSpan", 1000, false],
		["HTMLTableCellElement", "td|th", "rowSpan", 65534, true],
		["HTMLTableColElement", "col|colgroup", "span", 1000, false],
	]) {
		const attribute = apply(lower, name, []);
		property(
			owner,
			tags,
			name,
			(node) => {
				const raw = apply(get, node, [attribute]),
					match =
						raw === null
							? null
							: apply(exec, /^[\t\n\f\r ]*\+?([0-9]+)/, [raw]);
				if (!match) return 1;
				const number = +match[1];
				return number === 0 && !zero ? 1 : min(number, max);
			},
			(node, value) => {
				let number = +value;
				number = finite(number)
					? ((trunc(number) % 4294967296) + 4294967296) % 4294967296
					: 0;
				if (number > 2147483647) number = 1;
				apply(set, node, [attribute, StringValue(number)]);
			},
		);
	}
})();
