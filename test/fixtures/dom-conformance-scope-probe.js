(window, destination) => {
	const {
		document,
		Event,
		EventTarget,
		AbortController,
		AbortSignal,
		MessageChannel,
	} = window;
	const controller = new AbortController(),
		channel = new MessageChannel();
	const targets = [
		["EventTarget", new EventTarget()],
		["Window", window],
		["ControllerSignal", controller.signal],
		["AbortSignal.abort", AbortSignal.abort()],
		["AbortSignal.any", AbortSignal.any([])],
		["AbortSignal.timeout", AbortSignal.timeout(0)],
		["MessagePort", channel.port1],
	];
	const orders = targets.map(([name, target]) => {
		const order = [],
			bubble = () => order.push("bubbling"),
			capture = () => order.push("capturing");
		target.addEventListener("turbo-mode-review", bubble);
		target.addEventListener("turbo-mode-review", capture, true);
		target.dispatchEvent(new Event("turbo-mode-review"));
		target.removeEventListener("turbo-mode-review", bubble);
		target.removeEventListener("turbo-mode-review", capture, true);
		return [name, order];
	});
	channel.port1.close();
	channel.port2.close();
	const other = destination || document.implementation.createHTMLDocument("");
	const template = document.createElement("template");
	template.innerHTML = "<i>text</i><template><b>nested</b></template>";
	const content = template.content,
		old = content.ownerDocument,
		nested = content.querySelector("template").content;
	other.adoptNode(template);
	return {
		orders,
		template: [
			template.content === content,
			content.ownerDocument !== old,
			content.ownerDocument !== other,
			content.firstChild.ownerDocument === content.ownerDocument,
			nested.ownerDocument === content.ownerDocument,
		],
	};
};
