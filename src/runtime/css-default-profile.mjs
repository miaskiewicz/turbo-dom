import { ensureCssState, cssStateSnapshot } from "./css-invalidation.mjs";
// Default host facts are supplied by the trusted Window owner. All CSS preference,
// initial-value, media-feature and physical-unit policy remains in shared Rust.
import { nativeDocument } from "./css-default-capture.mjs";
import { createSharedSceneProvider } from "./css-shared-scene.mjs";
import {
	sharedEncode,
	sharedDecode,
	sharedInvoke,
	sharedText,
} from "./css-shared-codec.mjs";
const NativeWeakMap = WeakMap,
	weakGet = WeakMap.prototype.get,
	weakSet = WeakMap.prototype.set,
	finite = Number.isFinite,
	descriptorOf = Object.getOwnPropertyDescriptor;
// Adopted stylesheets are an externally mutable, UNTRACKED CSS source on this
// path: reassigning `document.adoptedStyleSheets`, editing an adopted sheet's
// rules (`insertRule` / `rule.cssText`) and mutating the sequence are plain
// property/array writes with no invalidation hook, so none of them advances the
// certified render token. When an adopted sequence is present we therefore drop
// the warm token (null), which makes the shared factory skip BOTH its warm
// short-circuit and its result cache and re-capture + re-resolve on every read —
// exactly the pre-warm-cache behaviour. That keeps adopted-sheet edits,
// reassignment and hostile-sheet refusal fully live and re-observed through the
// normal CSSOM/adoptedStyleSheets APIs. The warm speedup targets the common page
// with no adopted sheets; adopted sheets are rare.
function ownDataValue(object, name) {
	// Only an own data value counts. getOwnPropertyDescriptor runs no getter, and the
	// caller never touches the value itself (not even its .length) — on a hostile proxy
	// that would run a guest trap during readContext. A missing property or an accessor
	// (a raw defineProperty poke) reads as absent; the capture still refuses an accessor
	// on its own scan.
	const field = descriptorOf(object, name);
	return !field || !("value" in field) ? undefined : field.value;
}
function adoptedStyleSheetsActive(document) {
	// The capture reads `adoptedStyleSheets` off the document AND off every shadow
	// root it discovers (css-default-sources.mjs `adoptedSources` runs for every
	// `snapshot.roots` entry), so a shadow root's adopted sequence is just as
	// externally-mutable and untracked as the document's: assigning
	// `shadowRoot.adoptedStyleSheets`, editing an adopted sheet or mutating the
	// sequence in place has no invalidation hook and never advances the render token.
	// There is no O(1) registry of shadow roots (the capture finds them only by the
	// full tree walk the warm path exists to skip), so whenever the document uses
	// shadow DOM at all (`__hasShadow`, set by attachShadow / declarative promotion)
	// we conservatively drop the warm token too — identical treatment to a document
	// adopted sequence. The warm speedup still covers the common no-adopted,
	// no-shadow page; shadow trees are almost always styled via adopted sheets, so
	// dropping the token for them is both correct and barely narrower than the
	// adopted-sheets rule already is.
	const value = ownDataValue(document, "adoptedStyleSheets");
	if (value !== undefined && value !== null) return true;
	return ownDataValue(document, "__hasShadow") === true;
}
function weakRead(map, key) {
	return sharedInvoke(weakGet, map, [key]);
}
function weakWrite(map, key, value) {
	sharedInvoke(weakSet, map, [key, value]);
}
function required(value, label) {
	if (typeof value !== "function")
		throw new TypeError(`CSS default profile missing ${label}`);
	return value;
}
function invoke(backend, name, input, decodeResult) {
	const result = decodeResult(
		sharedInvoke(required(backend[name], name), backend, [sharedEncode(input)]),
        name,
	);
	if (result.abiVersion !== 1)
		throw new TypeError(`CSS default profile ${name} ABI`);
	return result;
}
function axis(value) {
	return value === undefined
		? { status: "unknown" }
		: { status: "known", value };
}
function hostInput(facts, limits) {
	if (facts.hostPlatform !== "macos" && facts.hostPlatform !== "other")
		throw new TypeError("CSS default profile host platform unavailable");
	return {
		abiVersion: 1,
		hostPlatform: facts.hostPlatform,
		fontOverride: facts.fontOverride ?? null,
		limits,
	};
}
function contextInitial(preferences, environment, root) {
	return {
		initialColor: sharedText(preferences.initial.color),
		initialFontFamily: sharedText(preferences.initial.fontFamily),
		initialFontSize: sharedText(preferences.initial.fontSizeInput),
		unitBases: environment.valueUnitBases,
		fontSizeUnitBases: [],
		isRoot: root,
	};
}
/** Internal policy is explicit and Rust-owned by the caller. No test-fixture
 * budgets, font defaults or fallback CSS backend are installed here. */
export function createDefaultCssProfile({
	backend,
	capture,
	readWindowContext,
	resourcePolicy,
  decodeResult = sharedDecode,
  assemblyOwned,
}) {
	required(readWindowContext, "readWindowContext");
	required(capture?.capture, "capture.capture");
	required(capture?.sources, "capture.sources");
	required(capture?.selectorFacts, "capture.selectorFacts");
	if (!resourcePolicy)
		throw new TypeError("CSS default resource policy unavailable");
	const limits = resourcePolicy.adapter;
	required(resourcePolicy.preferences, "resourcePolicy.preferences");
	required(resourcePolicy.environment, "resourcePolicy.environment");
	required(resourcePolicy.snapshot, "resourcePolicy.snapshot");
	required(resourcePolicy.selectorFacts, "resourcePolicy.selectorFacts");
	required(resourcePolicy.scene, "resourcePolicy.scene");
	required(resourcePolicy.composition, "resourcePolicy.composition");
	const contexts = new NativeWeakMap(),
		snapshots = new NativeWeakMap();
	let preferenceKey = null,
		preferences = null,
		environmentKeyForBackend = null,
		cachedEnvironment = null,
		lastFactsKey = null,
		lastEnvironment = null,
		lastEnvironmentKey = null,
		lastContext = null;
	function readEnvironment(facts) {
		const input = {
			...hostInput(facts, resourcePolicy.environment(facts)),
			viewport: { width: axis(facts.width), height: axis(facts.height) },
		};
		const key = sharedEncode([input, preferences.preferenceIdentity]);
		if (key === environmentKeyForBackend) return cachedEnvironment;
		const environment = invoke(backend, "cssComputedEnvironmentV1", input, decodeResult);
		if (
			sharedEncode(preferences.preferenceIdentity) !==
			sharedEncode(environment.preferenceIdentity)
		)
			throw new Error("CSS default preference identity changed");
		environmentKeyForBackend = key;
		cachedEnvironment = environment;
		return environment;
	}
	// readContext is element-INDEPENDENT, so at one (document, token, pseudo, env)
	// the previously built context can be returned as-is. Null token (adopted/shadow)
	// always rebuilds. Extracted so readContext stays within the complexity budget.
	function contextReusable(effectiveToken, document, environmentKey, pseudoKey) {
		return effectiveToken !== null && lastContext &&
			lastContext.document === document &&
			lastContext.renderToken === effectiveToken &&
			lastContext.environmentKey === environmentKey &&
			lastContext.resultKey.pseudo === pseudoKey;
	}
	function readContext(element, pseudo) {
		const document = nativeDocument(element);
		ensureCssState(document);
		const facts = readWindowContext(document);
		// Warm-read fast path: preferences, environment and environmentKey depend ONLY
		// on the window facts (host/viewport/dpi/media/font). Gate the three encode-
		// heavy recomputes behind a cheap scalar signature of those facts so a repeat
		// read at an unchanged environment skips all three sharedEncode() calls (and
		// the backend preference/environment round-trips stay cached). A real
		// viewport/media/host/font change flips the signature and forces the full
		// recompute, so nothing is served stale across a genuine environment change.
		const factsKey =
			facts.hostPlatform + "|" + facts.width + "|" + facts.height + "|" +
			facts.devicePixelRatio + "|" + facts.mediaType + "|" + (facts.fontOverride ?? "");
		if (factsKey !== lastFactsKey) {
			const input = hostInput(facts, resourcePolicy.preferences(facts));
			const key = sharedEncode(input);
			if (key !== preferenceKey) {
				preferences = invoke(backend, "cssComputedPreferencesV1", input, decodeResult);
				preferenceKey = key;
			}
			lastEnvironment = readEnvironment(facts);
			lastEnvironmentKey = sharedEncode({
				identity: preferences.preferenceIdentity,
				viewport: [axis(facts.width), axis(facts.height)],
				devicePixelRatio: facts.devicePixelRatio,
				mediaType: facts.mediaType,
			});
			lastFactsKey = factsKey;
		}
		const environment = lastEnvironment;
		const environmentKey = lastEnvironmentKey;
		// Certified-invalidation warm cache (npm default path): supply the runtime's
		// own document-level style checkpoint as renderToken instead of the old
		// null + per-read frame counter that made the shared factory's result cache
		// never hit. cssStateSnapshot is a frozen, ===-stable token that advances on
		// every API-driven style change (DOM structure via __version, CSS source via
		// the source stamp, dirty form/focus state), and is null for a
		// disconnected/uncertified document (which keeps re-resolving). version is
		// the DOM version so the cached row/proxy are reused across reads at one
		// state and invalidated on mutation. Trade-off: a raw internal mutation that
		// bypasses the DOM APIs (e.g. poking __attrs without bumping __version) is no
		// longer re-detected on this path — that is a test-runner, not a security
		// boundary; turbo-surf's shared adapter keeps re-scanning every read.
		const renderToken = cssStateSnapshot(document);
		// Externally mutable adopted sheets have no invalidation hook, so they must
		// never ride the warm token; fall back to a per-read re-scan.
		const effectiveToken = adoptedStyleSheetsActive(document) ? null : renderToken;
		const pseudoKey = pseudo || null;
		// Return the SAME object across distinct-element reads at one
		// (document, token, pseudo, environment): css-default-profile ties each
		// snapshot to the exact context that produced it (world()/scene identity),
		// so a shared context object is what lets the adapter cache that snapshot +
		// capture across those reads (see contextReusable).
		if (contextReusable(effectiveToken, document, environmentKey, pseudoKey)) return lastContext;
		const context = {
			document,
			version: document.__version,
			renderToken: effectiveToken,
			environmentKey,
			resultKey: { pseudo: pseudoKey },
			facts,
			preferences,
			environment,
		};
		if (effectiveToken !== null) lastContext = context;
		return context;
	}
	function captureSnapshot(document, context) {
		if (document !== context.document)
			throw new Error("CSS default capture owner mismatch");
		const snapshot = capture.capture(
			document,
			resourcePolicy.snapshot(context),
		);
		weakWrite(contexts, snapshot, context);
		weakWrite(snapshots, snapshot, context.version);
		return snapshot;
	}
	function snapshotContext(snapshot) {
		const context = weakRead(contexts, snapshot);
		if (!context) throw new Error("CSS default unknown snapshot");
		return context;
	}
	const profile = {
		compactCascade: true,
		textDecoration: "declared",
		userAgentSource(selected) {
			if (selected !== backend) throw new Error("CSS default backend changed");
			if (!preferences) throw new Error("CSS default preferences unavailable");
			return preferences.userAgentSource;
		},
		environment(context) {
			return {
				mediaType: context.facts.mediaType,
				features: context.environment.features,
				unitBases: context.environment.mediaUnitBases,
				selectorSupport: {},
				stylePhase: "steady",
			};
		},
		targetContext(row, { root, snapshot }) {
			const context = snapshotContext(snapshot);
			return contextInitial(context.preferences, context.environment, root);
		},
		scopeDepth() {
			throw new Error("CSS default requires contextual routing");
		},
		backendIdentity(selected) {
			if (selected !== backend) throw new Error("CSS default backend changed");
			return 1;
		},
		world(context, snapshot) {
			if (snapshotContext(snapshot) !== context)
				throw new Error("CSS default Scene context mismatch");
			return sharedEncode({
				frame: weakRead(snapshots, snapshot),
				environment: context.environmentKey,
				viewport: {
					width: axis(context.facts.width),
					height: axis(context.facts.height),
				},
			});
		},
	};
	function measureScene(request) {
		const world = sharedDecode(request.world),
			viewport = {
				width: world.viewport.width.value,
				height: world.viewport.height.value,
			};
		if (!finite(viewport.width) || !finite(viewport.height))
			throw new TypeError("CSS default Scene viewport unavailable");
		return createSharedSceneProvider({
			selectBackend: () => backend,
			viewport,
			fonts: resourcePolicy.fonts,
			limits: resourcePolicy.scene,
			compositionLimits: resourcePolicy.composition,
		})(request);
	}
	return {
		selectBackend: () => backend,
		readContext,
		captureSnapshot,
		captureSourceFacts(snapshot) {
			return capture.sources(snapshot, resourcePolicy.adapter.compile([]));
		},
		captureSelectorFacts(snapshot) {
			return capture.selectorFacts(
				snapshot,
				resourcePolicy.selectorFacts(snapshotContext(snapshot)),
			);
		},
		profile,
		limits,
		measureScene,
		// Drop the shared per-(document,token,pseudo,env) context object on adapter
		// reset/dispose so a reused context identity can never outlive the capture
		// memo it was keyed against.
		resetContext() { lastContext = null; },
        assemblyContext: assemblyOwned ? snapshot => {
            const context = snapshotContext(snapshot);
            if (!assemblyOwned(context.preferences, context.environment)) return undefined;
            return contextInitial(context.preferences, context.environment, false);
        } : undefined,
	};
}
