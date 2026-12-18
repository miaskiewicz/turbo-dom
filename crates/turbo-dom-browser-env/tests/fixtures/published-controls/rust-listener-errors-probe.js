(() => {
	const rows = [];
	for (const kind of [
		"getter-caught",
		"previous-caught",
		"null",
		"missing",
		"getter-throws",
		"callable",
		"noncallable-object",
	]) {
		const errors = [],
			caught = new Error("caught"),
			target = new EventTarget();
		let gets = 0,
			calls = 0,
			coerces = 0,
			receiver = false,
			eventArgument = false;
		const onerror = (event) => {
			errors.push([
				event.error.name,
				event.error instanceof TypeError,
				event.error === caught,
				event.isTrusted,
			]);
			event.preventDefault();
		};
		window.addEventListener("error", onerror);
		let listener;
		if (kind === "getter-caught")
			listener = {
				get handleEvent() {
					gets++;
					try {
						throw caught;
					} catch {}
					return "not callable";
				},
			};
		if (kind === "previous-caught") {
			target.addEventListener("test", () => {
				try {
					throw caught;
				} catch {}
			});
			listener = { handleEvent: "not callable" };
		}
		if (kind === "null") listener = { handleEvent: null };
		if (kind === "missing") listener = {};
		if (kind === "getter-throws")
			listener = {
				get handleEvent() {
					gets++;
					throw caught;
				},
			};
		if (kind === "callable")
			listener = {
				handleEvent(event) {
					calls++;
					receiver = this === listener;
					eventArgument = event === dispatched;
				},
			};
		if (kind === "noncallable-object")
			listener = {
				get handleEvent() {
					gets++;
					return {
						[Symbol.toPrimitive]() {
							coerces++;
							return "function";
						},
					};
				},
			};
		const dispatched = new Event("test");
		target.addEventListener("test", listener);
		const returned = target.dispatchEvent(dispatched);
		window.removeEventListener("error", onerror);
		rows.push({
			kind,
			errors,
			gets,
			calls,
			coerces,
			receiver,
			eventArgument,
			returned,
			restored: window.event === undefined,
		});
	}
	return rows;
})();
