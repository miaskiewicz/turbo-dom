(() => {
	const channel = new MessageChannel();
	const run = (init) => {
		try {
			const event = new MessageEvent("x", init);
			return {
				data: event.data,
				length: event.ports.length,
				source:
					event.source === window
						? "window"
						: event.source === channel.port1
							? "port"
							: event.source === null
								? "null"
								: "other",
				port: event.ports[0] === channel.port1,
			};
		} catch (error) {
			return { error: error.name };
		}
	};
	const order = [];
	const bad = {
		get ports() {
			order.push("ports");
			return {
				[Symbol.iterator]() {
					order.push("iterator");
					throw new Error("stop");
				},
			};
		},
		get source() {
			order.push("source");
			return null;
		},
	};
	try {
		new MessageEvent("x", bad);
	} catch (_) {}
	const foreign = document.createElement("iframe");
	document.body.appendChild(foreign);
	const other = foreign.contentWindow
		? new foreign.contentWindow.MessageChannel()
		: null;
	const closed = new MessageChannel().port1;
	closed.close();
	const moved = new MessageChannel().port1;
	channel.port2.postMessage(null, [moved]);
	const closedResult = new MessageEvent("x", {
		ports: [closed],
		source: closed,
	});
	const movedResult = new MessageEvent("x", { ports: [moved], source: moved });
	const closeLog = [];
	const badIterable = {
		[Symbol.iterator]() {
			return {
				next() {
					return { value: 1, done: false };
				},
				return() {
					closeLog.push("return");
					return {};
				},
			};
		},
	};
	try {
		new MessageEvent("x", { ports: badIterable });
	} catch (_) {}
	const trace = [];
	let iteration = 0;
	const observed = {
		get [Symbol.iterator]() {
			trace.push("get iterator");
			return function () {
				trace.push("call iterator");
				return {
					get next() {
						trace.push("get next");
						return function () {
							trace.push("call next");
							const terminal = iteration++ > 0;
							return {
								get value() {
									trace.push("get value");
									return terminal ? 5 : channel.port1;
								},
								get done() {
									trace.push("get done");
									return terminal;
								},
							};
						};
					},
				};
			};
		},
	};
	new MessageEvent("x", { ports: observed });
	const terminalLog = [];
	const terminal = {
		[Symbol.iterator]() {
			return {
				next() {
					return {
						get value() {
							terminalLog.push("value");
							throw new Error("terminal");
						},
						get done() {
							terminalLog.push("done");
							return true;
						},
					};
				},
			};
		},
	};
	try {
		new MessageEvent("x", { ports: terminal });
	} catch (error) {
		terminalLog.push(error.message);
	}
	const primitiveResults = [null, undefined, 0, "x", false].map((value) => {
		try {
			new MessageEvent("x", {
				ports: {
					[Symbol.iterator]() {
						return {
							next() {
								return value;
							},
						};
					},
				},
			});
			return "ok";
		} catch (error) {
			return error.name;
		}
	});
	const result = {
		defaults: run({}),
		valid: run({ ports: [channel.port1], source: channel.port1 }),
		window: run({ source: window }),
		foreign: other
			? (() => {
					const event = new MessageEvent("x", {
						ports: [other.port1],
						source: other.port1,
					});
					return [event.source === other.port1, event.ports[0] === other.port1];
				})()
			: null,
		nullPorts: run({ ports: null }),
		numberPorts: run({ ports: 3 }),
		emptyStringPorts: run({ ports: "" }),
		boxedEmptyStringPorts: run({ ports: new String("") }),
		invalidPort: run({ ports: [1] }),
		fakePort: run({ ports: [Object.create(MessagePort.prototype)] }),
		proxyPort: run({ ports: [new Proxy(channel.port1, {})] }),
		numberSource: run({ source: 3 }),
		zeroSource: run({ source: 0 }),
		fakeSource: run({ source: Object.create(MessagePort.prototype) }),
		iteratorOrder: order,
		iteratorTrace: trace,
		terminalLog,
		primitiveResults,
		closed: [closedResult.ports[0] === closed, closedResult.source === closed],
		moved: [movedResult.ports[0] === moved, movedResult.source === moved],
		iteratorClose: closeLog,
	};
	const input = [channel.port1];
	const event = new MessageEvent("x", { ports: input });
	result.copy = [
		event.ports !== input,
		event.ports === event.ports,
		Object.isFrozen(event.ports),
	];
	result.proxyWindow = run({ source: new Proxy(window, {}) });
	const savedFreeze = Object.freeze,
		savedApply = Reflect.apply;
	try {
		Object.freeze = () => {
			throw new Error("freeze");
		};
		Reflect.apply = () => {
			throw new Error("apply");
		};
		result.poison = run({ ports: [channel.port1], source: channel.port1 });
	} finally {
		Object.freeze = savedFreeze;
		Reflect.apply = savedApply;
	}
	foreign.remove();
	return result;
})();
