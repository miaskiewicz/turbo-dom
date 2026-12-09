// No layout boxes exist in the bare binding. Hosts replace these configurable getters.
(() => {
	"use strict";
	const proto = Element.prototype;
	const getAttribute = proto.getAttribute;
	const apply = Reflect.apply;
	const make = __tsNs.makeNativeFunction;
	for (const name of [
		"scrollWidth",
		"scrollHeight",
		"clientWidth",
		"clientHeight",
		"clientLeft",
		"clientTop",
	]) {
		Object.defineProperty(proto, name, {
			configurable: true,
			enumerable: true,
			get: make(
				function () {
					apply(getAttribute, this, [""]);
					return 0;
				},
				"get " + name,
				0,
			),
		});
	}
})();
