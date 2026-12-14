// Bounded SMIL sampling for explicitly paused and seeked SVG length animations.
(() => {
	"use strict";
	const ns = __tsNs,
		make = ns.makeNativeFunction;
	const getRecord = globalThis.__getCollectionRecord,
		setRecord = globalThis.__setCollectionRecord;
	const apply = Reflect.apply,
		define = Object.defineProperty,
		create = Object.create,
		own = Object.hasOwn;
	const getAttr = Element.prototype.getAttribute,
		getAttrNS = Element.prototype.getAttributeNS;
	const brand = ns.domAccessor("nodeType", false, "SVGElement");
	const local = ns.domAccessor("localName", false, "Element");
	const namespace = ns.domAccessor("namespaceURI", false, "Element");
	const parent = ns.domAccessor("parentElement", false, "Node");
	const first = ns.domAccessor("firstElementChild", false, "Element");
	const next = ns.domAccessor("nextElementSibling", false, "Element");
	const connected = ns.domAccessor("isConnected", false, "Node");
	const ownerDocument = ns.domAccessor("ownerDocument", false, "Node");
	const WeakMapValue = WeakMap,
		WeakRefValue = WeakRef,
		deref = WeakRef.prototype.deref;
	const abs = Math.abs;
	const fround = Math.fround,
		finite = Number.isFinite,
		max = Math.max,
		min = Math.min,
		trunc = Math.trunc;
	const ErrorType = TypeError,
		Exception = ns.DOMException,
		toString = String;
	const svgNS = "http://www.w3.org/2000/svg";
	const numberPattern =
		/^[\t\n\f\r ]*[+-]?(?:\d+(?:\.\d+)?|\.\d+)(?:[eE][+-]?\d+)?[\t\n\f\r ]*$/;
	const durationPattern =
		/^[\t\n\f\r ]*((?:\d+(?:\.\d+)?|\.\d+)(?:[eE][+-]?\d+)?)(ms|min|h|s)?[\t\n\f\r ]*$/;
	const exec = RegExp.prototype.exec,
		split = String.prototype.split;
	let Observer, observe, take, removedNodes, item, weakSet, weakGet;
	const beginPattern =
		/^[\t\n\f\r ]*([+-]?(?:\d+(?:\.\d+)?|\.\d+)(?:[eE][+-]?\d+)?)(ms|min|h|s)?[\t\n\f\r ]*$/;
	function clockScale(unit) {
		return unit === "ms"
			? 1000
			: unit === "min"
				? 60000000
				: unit === "h"
					? 3600000000
					: 1000000;
	}
	const fullClockPattern =
		/^[\t\n\f\r ]*([+-]?)(\d+):([0-5]\d):([0-5]\d(?:\.\d+)?)[\t\n\f\r ]*$/;
	const partialClockPattern =
		/^[\t\n\f\r ]*([+-]?)([0-5]\d):([0-5]\d(?:\.\d+)?)[\t\n\f\r ]*$/;
	function clockMicros(text, signed) {
		let match = apply(exec, signed ? beginPattern : durationPattern, [text]);
		if (match) return trunc(+match[1] * clockScale(match[2]));
		match = apply(exec, fullClockPattern, [text]);
		if (match) {
			if (!signed && match[1]) return null;
			const value = trunc(
				(+match[2] * 3600 + +match[3] * 60 + +match[4]) * 1000000,
			);
			return match[1] === "-" ? -value : value;
		}
		match = apply(exec, partialClockPattern, [text]);
		if (match) {
			if (!signed && match[1]) return null;
			const value = trunc((+match[2] * 60 + +match[3]) * 1000000);
			return match[1] === "-" ? -value : value;
		}
		return null;
	}
	const repeatPattern = /^[\t\n\f\r ]*(?:\d+(?:\.\d+)?|\.\d+)[\t\n\f\r ]*$/;
	const attrs = [
		"x",
		"y",
		"width",
		"height",
		"cx",
		"cy",
		"r",
		"rx",
		"ry",
		"x1",
		"y1",
		"x2",
		"y2",
	];
	const geometry = {
		__proto__: null,
		rect: ["x", "y", "width", "height", "rx", "ry"],
		circle: ["cx", "cy", "r"],
		ellipse: ["cx", "cy", "rx", "ry"],
		line: ["x1", "y1", "x2", "y2"],
	};
	function known(name) {
		for (let i = 0; i < attrs.length; i++) if (attrs[i] === name) return true;
		return false;
	}
	function read(element, name) {
		return apply(getAttr, element, [name]);
	}
	function rootState(root) {
		let record = getRecord(root);
		if (!record) {
			record = create(null);
			setRecord(root, record);
		}
		if (!own(record, "svgSmilTimeline"))
			define(record, "svgSmilTimeline", {
				value: {
					__proto__: null,
					paused: false,
					time: null,
					generation: 0,
					removed: null,
					observer: null,
				},
				configurable: true,
			});
		return record.svgSmilTimeline;
	}
	function checkedRoot(root) {
		apply(brand, root, []);
		if (
			apply(local, root, []) !== "svg" ||
			apply(namespace, root, []) !== svgNS
		)
			throw new ErrorType("Illegal invocation");
		return rootState(root);
	}
	function unsupported() {
		throw new Exception(
			"A live SVG animation clock is unavailable.",
			"NotSupportedError",
		);
	}
	function invalidate() {
		if (typeof ns.invalidateComputedStyles === "function")
			ns.invalidateComputedStyles();
	}
	function method(name, length, fn) {
		define(SVGSVGElement.prototype, name, {
			configurable: true,
			enumerable: true,
			writable: true,
			value: make(fn, name, length),
		});
	}
	method("animationsPaused", 0, function () {
		return checkedRoot(this).paused;
	});
	method("pauseAnimations", 0, function () {
		const state = checkedRoot(this);
		if (!state.paused) {
			state.paused = true;
			state.time = null;
			invalidate();
		}
	});
	method("unpauseAnimations", 0, function () {
		const state = checkedRoot(this);
		if (state.paused) {
			state.paused = false;
			state.time = null;
			invalidate();
		}
	});
	method("getCurrentTime", 0, function () {
		const state = checkedRoot(this);
		if (!state.paused || state.time === null) return unsupported();
		return state.time;
	});
	method("setCurrentTime", 1, function (value) {
		const state = checkedRoot(this);
		if (!arguments.length) throw new ErrorType("1 argument required");
		const time = fround(+value);
		if (!finite(time))
			throw new ErrorType("The provided float value is non-finite");
		if (!state.paused) return unsupported();
		state.micros = min(9223372036854775807, trunc(max(0, time) * 1000000));
		state.time = fround(state.micros / 1000000);
		activate(this, state);
		invalidate();
	});
	function consume(shared, records) {
		for (let i = 0; i < records.length; i++) {
			const nodes = apply(removedNodes, records[i], []);
			for (let j = 0; j < nodes.length; j++) {
				const node = apply(item, nodes, [j]);
				if (node) {
					if (shared.revision >= 9007199254740991) {
						shared.overflow = true;
						return;
					}
					apply(weakSet, shared.removed, [node, ++shared.revision]);
				}
			}
		}
	}
	function documentObserver(document) {
		let record = getRecord(document);
		if (!record) {
			record = create(null);
			setRecord(document, record);
		}
		if (record.svgSmilObserver) return record.svgSmilObserver;
		const shared = {
			__proto__: null,
			removed: new WeakMapValue(),
			revision: 0,
			overflow: false,
		};
		const observer = new Observer(function (records) {
			consume(shared, records);
		});
		apply(observe, observer, [
			document,
			{ __proto__: null, childList: true, subtree: true },
		]);
		shared.drain = function () {
			consume(shared, apply(take, observer, []));
		};
		define(record, "svgSmilObserver", { value: shared, configurable: true });
		return shared;
	}
	function activate(root, state) {
		if (!Observer) {
			state.generation++;
			return;
		}
		const shared = documentObserver(apply(ownerDocument, root, []));
		shared.drain();
		state.shared = shared;
		state.generation++;
		const generation = state.generation,
			revision = shared.revision,
			stack = create(null);
		if (shared.overflow) return;
		let ancestors = null,
			ancestor = apply(parent, root, []),
			depth = 0;
		while (ancestor && depth++ < 512) {
			ancestors = {
				__proto__: null,
				node: new WeakRefValue(ancestor),
				previous: ancestors,
			};
			ancestor = apply(parent, ancestor, []);
		}
		if (ancestor) {
			state.generation++;
			return;
		}
		stack.length = 1;
		stack[0] = { __proto__: null, node: root, path: ancestors, depth: 0 };
		let count = 0;
		while (stack.length && count++ < 8192) {
			const entry = stack[--stack.length],
				node = entry.node;
			if (entry.depth > 512) {
				state.generation++;
				return;
			}
			if (
				node !== root &&
				apply(local, node, []) === "svg" &&
				apply(namespace, node, []) === svgNS
			)
				continue;
			const path = {
				__proto__: null,
				node: new WeakRefValue(node),
				previous: entry.path,
			};
			if (
				apply(local, node, []) === "animate" &&
				apply(namespace, node, []) === svgNS
			) {
				let record = getRecord(node);
				if (!record) {
					record = create(null);
					setRecord(node, record);
				}
				const values = create(null),
					names = [
						"attributeName",
						"href",
						"begin",
						"end",
						"repeatCount",
						"repeatDur",
						"values",
						"keyTimes",
						"keySplines",
						"additive",
						"accumulate",
						"calcMode",
						"attributeType",
						"fill",
						"from",
						"to",
						"dur",
					];
				for (let i = 0; i < names.length; i++)
					values[names[i]] = read(node, names[i]);
				values.xlink = apply(getAttrNS, node, [
					"http://www.w3.org/1999/xlink",
					"href",
				]);
				define(record, "svgSmilActivation", {
					value: {
						__proto__: null,
						state,
						generation,
						shared,
						revision,
						path,
						values,
					},
					configurable: true,
				});
			}
			let child = apply(first, node, []);
			while (child) {
				if (stack.length >= 8192) {
					state.generation++;
					return;
				}
				stack[stack.length++] = {
					__proto__: null,
					node: child,
					path,
					depth: entry.depth + 1,
				};
				child = apply(next, child, []);
			}
		}
		if (stack.length) state.generation++;
	}
	function active(node, state) {
		const record = getRecord(node),
			value = record && record.svgSmilActivation;
		if (
			!value ||
			value.state !== state ||
			value.generation !== state.generation ||
			value.shared !== state.shared
		)
			return false;
		value.shared.drain();
		if (value.shared.overflow) return false;
		for (let path = value.path; path; path = path.previous) {
			const node = apply(deref, path.node, []);
			if (
				!node ||
				(apply(weakGet, value.shared.removed, [node]) || 0) > value.revision
			)
				return false;
		}
		return value;
	}
	define(ns, "initSmilObserver", {
		configurable: true,
		value: function () {
			Observer = MutationObserver;
			observe = Observer.prototype.observe;
			take = Observer.prototype.takeRecords;
			removedNodes = Object.getOwnPropertyDescriptor(
				MutationRecord.prototype,
				"removedNodes",
			).get;
			item = NodeList.prototype.item;
			weakSet = WeakMap.prototype.set;
			weakGet = WeakMap.prototype.get;
		},
	});
	function svgRoot(element) {
		if (!apply(connected, element, [])) return null;
		let node = element,
			depth = 0;
		while (node && depth++ < 512) {
			if (
				apply(local, node, []) === "svg" &&
				apply(namespace, node, []) === svgNS
			)
				return node;
			node = apply(parent, node, []);
		}
		return null;
	}
	function numericFrames(values, progress, mode) {
		let parts;
		if (values.values !== null) {
			if (values.values.length > 8192) return null;
			parts = apply(split, values.values, [";"]);
		} else {
			if (values.from === null || values.to === null) return null;
			parts = [values.from, values.to];
		}
		if (parts.length < 2 || parts.length > 64) return null;
		const numbers = create(null),
			count = parts.length;
		for (let i = 0; i < count; i++) {
			if (!apply(exec, numberPattern, [parts[i]])) return null;
			const number = fround(+parts[i]);
			if (!finite(number)) return null;
			numbers[i] = number;
		}
		let times = null;
		if (values.keyTimes !== null) {
			if (values.keyTimes.length > 8192) return null;
			const raw = apply(split, values.keyTimes, [";"]);
			if (raw.length !== count) return null;
			times = create(null);
			for (let i = 0; i < count; i++) {
				if (!apply(exec, numberPattern, [raw[i]])) return null;
				const time = fround(+raw[i]);
				if (
					!finite(time) ||
					time < 0 ||
					time > 1 ||
					(i > 0 && time <= times[i - 1])
				)
					return null;
				times[i] = time;
			}
			if (times[0] !== 0 || times[count - 1] !== 1) return null;
		}
		if (progress >= 1) return numbers[count - 1];
		const discrete = mode === "discrete";
		let index = 0;
		while (
			index + 1 < count &&
			progress >=
				(times
					? times[index + 1]
					: fround((index + 1) / (discrete ? count : count - 1)))
		)
			index++;
		if (discrete || index === count - 1) return numbers[index];
		const start = times ? times[index] : fround(index / (count - 1)),
			end = times ? times[index + 1] : fround((index + 1) / (count - 1));
		const fraction = fround(fround(progress - start) / fround(end - start));
		return fround(
			numbers[index] +
				fround(fround(numbers[index + 1] - numbers[index]) * fraction),
		);
	}
	function sample(element, name) {
		if (
			!known(name) ||
			apply(namespace, element, []) !== svgNS ||
			!apply(first, element, [])
		)
			return null;
		const root = svgRoot(element);
		if (!root) return null;
		const timeline = rootState(root);
		if (!timeline.paused || timeline.time === null) return null;
		let child = apply(first, element, []),
			count = 0,
			result = null,
			matches = 0;
		while (child && count++ < 1024) {
			const activation =
				apply(namespace, child, []) === svgNS &&
				apply(local, child, []) === "animate"
					? active(child, timeline)
					: null;
			const values = activation && activation.values;
			if (values && values.attributeName === name) {
				matches++;
				if (
					matches > 1 ||
					values.href !== null ||
					values.xlink !== null ||
					values.end !== null ||
					values.keySplines !== null ||
					values.additive !== null ||
					values.accumulate !== null
				)
					return null;
				const mode = values.calcMode,
					type = values.attributeType,
					fill = values.fill;
				if (
					(mode !== null && mode !== "linear" && mode !== "discrete") ||
					(type !== null &&
						type !== "auto" &&
						type !== "CSS" &&
						type !== "XML") ||
					(fill !== null && fill !== "remove" && fill !== "freeze")
				)
					return null;
				const duration = values.dur;
				const micros = duration === null ? null : clockMicros(duration, false);
				if (micros === null || !finite(micros) || micros <= 0) return null;
				if (micros > 9007199254740991) return null;
				const begin =
					values.begin === null ? 0 : clockMicros(values.begin, true);
				if (begin === null) return null;
				if (!finite(begin) || abs(begin) > 9007199254740991) return null;
				const countText = values.repeatCount;
				if (
					countText !== null &&
					countText !== "indefinite" &&
					!apply(exec, repeatPattern, [countText])
				)
					return null;
				const durText = values.repeatDur;
				const repeatMicros =
					durText === null || durText === "indefinite"
						? null
						: clockMicros(durText, false);
				if (
					durText !== null &&
					durText !== "indefinite" &&
					(repeatMicros === null || !finite(repeatMicros))
				)
					return null;
				let limit = repeatMicros === null ? Infinity : repeatMicros;
				const repeatDurationActive = durText !== null && limit > 0;
				if (limit <= 0) limit = Infinity;
				let repeats =
					countText === "indefinite"
						? Infinity
						: countText === null
							? repeatDurationActive
								? Infinity
								: 1
							: +countText;
				if (repeats === 0) repeats = repeatDurationActive ? Infinity : 1;
				if (
					countText !== "indefinite" &&
					countText !== null &&
					!finite(+countText)
				)
					return null;
				if (repeats !== Infinity && (!finite(repeats) || repeats < 0))
					return null;
				const countDuration = trunc(repeats * micros);
				if (
					repeats !== Infinity &&
					!finite(countDuration) &&
					limit === Infinity
				)
					return null;
				const activeDuration = min(limit, countDuration);
				if (
					activeDuration !== Infinity &&
					(!finite(activeDuration) ||
						activeDuration <= 0 ||
						activeDuration > 9007199254740991)
				)
					return null;
				const elapsed = timeline.micros - begin;
				if (elapsed < 0 || elapsed > 9007199254740991) return null;
				const ended = activeDuration !== Infinity && elapsed >= activeDuration;
				if (ended && fill !== "freeze") return null;
				const finalWholeIteration = ended && activeDuration % micros === 0;
				const position = ended ? max(0, activeDuration - 1) : elapsed;
				const progress = finalWholeIteration
					? 1
					: fround((position % micros) / micros);
				const value = numericFrames(values, progress, mode);
				if (value === null || !finite(value)) return null;
				result = toString(value);
			}
			child = apply(next, child, []);
		}
		if (child) return null;
		return result;
	}
	define(ns, "smilLengthSample", { configurable: true, value: sample });
	define(ns, "smilGeometryPairs", {
		configurable: true,
		value: function (element) {
			if (apply(namespace, element, []) !== svgNS || !apply(first, element, []))
				return null;
			const tag = apply(local, element, []),
				names = own(geometry, tag) ? geometry[tag] : null;
			if (!names) return null;
			const result = create(null);
			result.length = 0;
			for (let i = 0; i < names.length; i++) {
				const value = sample(element, names[i]);
				if (value !== null) {
					const pair = create(null);
					pair[0] = names[i];
					pair[1] = value + "px";
					result[result.length++] = pair;
				}
			}
			return result.length ? result : null;
		},
	});
})();
