import { runProbe } from "./dom-wpt-shared-oracle.mjs";

await runProbe({
	url: "/dom/events/event-listener-not-fully-active-navigated.html",
});
