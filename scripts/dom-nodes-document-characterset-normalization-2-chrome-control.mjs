import { runProbe } from "./dom-wpt-shared-oracle.mjs";

await runProbe({
	url: "/dom/nodes/Document-characterSet-normalization-2.html",
});
