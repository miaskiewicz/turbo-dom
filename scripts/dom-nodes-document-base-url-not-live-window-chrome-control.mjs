import { runProbe } from "./dom-wpt-shared-oracle.mjs";

await runProbe({ url: "/dom/nodes/Document-base-url-not-live.window.html" });
