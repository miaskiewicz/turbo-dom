(async function () {
	"use strict";
	const out = {};
	const attempt = (fn) => {
		try {
			return fn();
		} catch (e) {
			return e.name;
		}
	};
	out.events = ["UIEvent", "InstallResultEvent"].map((name) => ({
		name,
		parent: Object.getPrototypeOf(globalThis[name]).name,
		constants: ["NONE", "CAPTURING_PHASE", "AT_TARGET", "BUBBLING_PHASE"].map(
			(key) => globalThis[name][key] ?? null,
		),
	}));
	let reports = 0;
	const marker = {};
	const listener = (event) => {
		if (event.error === marker) {
			reports++;
			event.preventDefault();
		}
	};
	addEventListener("error", listener);
	out.reportError = {
		prototype: Object.hasOwn(reportError, "prototype"),
		construct: attempt(() => {
			new reportError(marker);
			return "constructed";
		}),
		constructReports: reports,
		call: attempt(() => {
			reportError(marker);
			return reports;
		}),
	};
	removeEventListener("error", listener);
	const sheet = new CSSStyleSheet();
	sheet.replaceSync(".a { & .b { color: blue; } color: cyan; }");
	const rule = sheet.cssRules[0];
	const nested = rule.cssRules[1];
	const style = document.createElement("style");
	style.textContent = '@import url("https://example.test/empty.css") screen;';
	document.head.appendChild(style);
	const imported = style.sheet.cssRules[0];
	out.forwarding = [
		["CSSStyleRule", rule, "style", "cssText", "color: red;"],
		["CSSNestedDeclarations", nested, "style", "cssText", "color: green;"],
		["CSSImportRule", imported, "media", "mediaText", "print"],
	].map(([name, receiver, property, targetProperty, value]) => {
		const descriptor = Object.getOwnPropertyDescriptor(
			globalThis[name].prototype,
			property,
		);
		const target = receiver[property];
		const result = {
			name,
			setter: typeof descriptor.set,
			same: receiver[property] === target,
		};
		result.set = attempt(() => {
			receiver[property] = value;
			return target[targetProperty];
		});
		result.badGet = attempt(() => descriptor.get.call({}));
		result.ruleGet = attempt(() =>
			descriptor.get.call(name === "CSSStyleRule" ? nested : rule),
		);
		result.badSet = attempt(() => descriptor.set.call({}, value));
		result.ruleSet = attempt(() =>
			descriptor.set.call(name === "CSSStyleRule" ? nested : rule, value),
		);
		const token = {
			toString() {
				throw new Error("converted early");
			},
		};
		let seen;
		Object.defineProperty(target, targetProperty, {
			configurable: true,
			set(value) {
				seen = value;
			},
		});
		result.raw = attempt(() => {
			descriptor.set.call(receiver, token);
			return seen === token;
		});
		result.symbol = attempt(() => {
			const symbol = Symbol();
			descriptor.set.call(receiver, symbol);
			return seen === symbol;
		});
		result.missing = attempt(() => {
			seen = token;
			descriptor.set.call(receiver);
			return seen === undefined;
		});
		Object.defineProperty(target, targetProperty, {
			configurable: true,
			writable: false,
			value: "",
		});
		result.readonly = attempt(() => {
			descriptor.set.call(receiver, value);
			return "set";
		});
		delete target[targetProperty];
		result.symbolNative = attempt(() => {
			descriptor.set.call(receiver, Symbol());
			return "set";
		});
		return result;
	});
	const list = rule.cssRules;
	out.ruleList = {
		own: Object.hasOwn(rule, "cssRules"),
		replace: attempt(() => {
			rule.cssRules = [];
			return "set";
		}),
		same: rule.cssRules === list,
	};
	const transitionSheet = new CSSStyleSheet();
	transitionSheet.replaceSync("@view-transition { navigation: auto; }");
	out.viewTransitionRuleType = transitionSheet.cssRules[0]?.type ?? "missing";
	style.remove();
	return JSON.stringify(out);
})();
