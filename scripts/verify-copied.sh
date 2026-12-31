#!/bin/sh
# Verify the ONE-TIME MOVE of turbo-test's rtdom<->V8 browser binding into
# crates/turbo-dom-browser-env/src.
#
# This is a review aid, NOT a sync tool: it never writes into the repository and
# nothing re-copies turbo-test sources after the move. turbo-test deletes its
# copy when it switches to the `turbo-dom-browser-env` crate; from then on this
# crate is the only home of the binding and is edited here directly.
#
# Source of the move: miaskiewicz/turbo-test@cb5c64ee7cb6 (v0.4.8), `src/`
# minus the runner-only files listed in EXCLUDES below (398 files).
#
# Modes
#   verbatim [REV]  REV's crates/turbo-dom-browser-env/src must equal the source
#                   byte-for-byte with the identical file set. REV defaults to
#                   the commit whose message records
#                   "from miaskiewicz/turbo-test@cb5c64e".
#   current  [REV]  (default; REV defaults to HEAD) re-derives the moved files as
#                   rustfmt(rewrite(source)) and compares them with REV:
#                     - every moved file must exist in REV;
#                     - a moved file that differs must be listed in
#                       SEMANTIC_EDITS (its diff is printed for review);
#                     - every other file under src/ must be listed in OWNED
#                       (crate files that were never part of the move).
#
# Allow-list of mechanical rewrites (applied, not diffed):
#   1. scripts/browser-env-rewrite.sh: appends the crate-surface hook
#      (`#[path = "crate_surface.rs"] mod crate_surface; pub use crate_surface::*;`)
#      to browser_env.rs. It is the ONLY scripted rewrite.
#   2. rustfmt (edition 2021, toolchain $RUSTFMT_TOOLCHAIN, default 1.98.0),
#      i.e. the "cargo fmt" commit.
# Anything else that differs from the source is a semantic edit and must be in
# SEMANTIC_EDITS with the commit that explains it.
#
# Usage: scripts/verify-copied.sh [--turbo-test DIR] [verbatim|current] [REV]
#   DIR: a turbo-test clone containing cb5c64e (default: $TURBO_TEST_REPO, else
#   ../turbo-test next to this repository). Or set TURBO_TEST_FETCH=1 to fetch
#   the commit from https://github.com/miaskiewicz/turbo-test into a temp clone.
set -eu

SOURCE_SHA=cb5c64ee7cb678690679e9d9c58960f929178ee0
CRATE_SRC=crates/turbo-dom-browser-env/src
# turbo-test runner files that stay in turbo-test (paths relative to src/).
EXCLUDES="bin bundler.rs coverage.rs coverage_branch.rs esm_cjs.rs graph.rs launcher.rs napi_host.rs runner.rs transform.rs runtime.js lib.rs"
# Moved files edited semantically after the move (path: reason).
SEMANTIC_EDITS="
interest_invokers_tests.rs: SVG anchor interface is exposed while interestForElement remains absent (a019e4e7a)
dom_implementation.rs: 0.8.0 turbo-dom#297 cc <= 15 helper extraction (behaviour-preserving)
xpath_provider/README.md: 0.7.0 turbo-dom#185 documents fragment/shadow-root contexts and the empty namespace axis
cssom_parser.rs: zoom_value + helpers moved to turbo_dom::rtdom::css_values (re-exported here)
interceptor_mode.rs: frame read placed behind the native-sdk-frame-read feature scaffolding
browser_env.rs: host callback exception reporting is exposed to the bounded WPT timer adapter
browser_env.rs: checked host event dispatch and guarded host parser lifecycle support the bounded classic WPT adapter
browser_env.rs: queueMicrotask uses the V8 microtask queue, checks Window receivers, and reports callback errors to the callback realm
custom_elements.rs: missing source columns in error messages map to zero without overflow
browser_env.rs: module docs name the turbo-dom crate and drop the retired TURBO_RUST_DOM gate; P5b turbo-dom#20 native functions take a call-without-new message, named definers pass V8's should-throw mode; P5b turbo-surf#32 installs html_image.js + its tests; P5b-X2 turbo-dom#24 clones keep the custom element state; P5b-X3 turbo-surf#36 computed-defaults control test module; P5b-X5 turbo-dom#43 setters are [CEReactions] scopes and fragment-parser setters report their parsed elements; P5b-X5 turbo-dom#44 validate_namespace_name splits strictly on ':'; P5b-X6 turbo-dom#66 shadow-events and turbo-dom#74 html-track control test modules; P5b-X6 turbo-dom#66 dispatchEvent builds the shadow-crossing event path; P5b-X6 turbo-dom#74 <track> wraps as HTMLTrackElement and installs html_track.js
custom_elements.js: P5b-X2 turbo-dom#24 reports custom element states to the tree (:defined); P5b-X5 turbo-dom#42/#43 queued upgrades, parsed-element upgrades, connected-only insertion upgrades, upgrade(root) per registry; P5b-X6 turbo-dom#74 constructors keep their interface constants and throw Chrome's Failed to construct message
custom_elements.rs: P5b-X2 turbo-dom#24 __customElementState native + the :defined Chrome 156 control test; P5b-X5 turbo-dom#43 parser_inserted / event_mark (parsed elements' upgrades ahead of a setter's removals)
document_basics.rs: P5b-X2 turbo-dom#24 adoption moves the custom element state with the node
css_admission_tests.rs: comment no longer names turbo-test as the standalone host; P5b-X3 turbo-surf#36 a rule-less visibility is the initial visible
css_selector_syntax.rs: doc comment no longer names turbo-test as the standalone host
editing_tests.rs: deviation notes say \"standalone binding\" instead of turbo-test
view_transitions_tests.rs: comment no longer calls the binding vendored
select_element.js: P5b turbo-dom#20 Option() legacy factory function; quiet accessor definitions on HTMLOptionsCollection
select_element_tests.rs: P5b turbo-dom#20 Option() factory + options-collection definer vs their Chrome 156 control
browser_env.js: P5b-X2 turbo-dom#23 drops the JS Image() fallback (own src + fake onload); Image() is native in html_image.js; P5b-X3 turbo-surf#36 getComputedStyle UA display / position / visibility defaults, no eager <title>; P5b-X5 turbo-dom#30 dialog:modal / top layer / ::backdrop, turbo-dom#47 pseudoElt parsing and ::before / ::after; P5b-X6 turbo-dom#61 form control UA fonts, turbo-dom#47 UA-styled pseudo-elements, turbo-dom#58 fullscreen UA values, viewport-sized width / height and backdrop, turbo-dom#67 disconnected elements compute no style, turbo-dom#68 document sheets do not select shadow-tree elements, turbo-dom#66 relatedTarget retargeting through the event record, turbo-dom#74 TRACK in htmlByTag
document_basics.js: P5b turbo-dom#20 live collections pass the definer's should-throw mode to setIndex
html_popover.rs: P5b turbo-dom#18 internal selector paths anchor with :not(* > *) instead of :root (6a23551)
shadow_html.rs: P5b-X5 turbo-dom#43 setHTMLUnsafe queues the parsed elements' custom element upgrades before its removals; P5b-X6 turbo-dom#66 tree_root for the event path
shadow_slots.rs: P5b-X6 turbo-dom#66 event_slot (a slotted node's event-path parent)
reference_target_tests.rs: P5b-X6 turbo-dom#66 composed invoker events reach the host (the known gap is gone)
dom_implementation.js: P5b-X5 turbo-dom#57 createDocument validates and extracts its qualified name like createElementNS
mutation_observers.rs: P5b-X5 turbo-dom#54 flush delivers an independently installed document's recorded mutations when the call returns
dom_implementation_tests.rs: P5b the dom-implementation collector must label its control like the committed one
html_dialog.rs: P5b-X6 turbo-dom#58 :fullscreen matches in the selector engine (no rewrite); :modal also matches the fullscreen element
user_activation_gates.rs: P5b-X6 turbo-dom#58 the fullscreen stack is reported to the tree (Tree::set_fullscreen_stack)
browser_env.js: P5b-X7 turbo-surf#42/turbo-dom#72 ts.DOMException / ts.realmDOMException (the realm's registered DOMException, resolved when raised) for every site; turbo-dom#73 reflected src/href getters through ts.resolveDocumentURL
browser_env.rs: P5b-X7 __nativeRealmDOMException (turbo-surf#42) and __nativeResolveDocumentURL (turbo-dom#71/#73) natives; test modules dom_exception_realm_tests, custom_elements_collect_tests, html_image_srcset_tests, reflected_urls_tests
event_listeners.rs: P5b-X7 turbo-surf#42 capture_window_event_interfaces registers the host's installed DOMException
custom_elements.js: P5b-X7 turbo-surf#42 exceptions from ts.DOMException
dom_implementation.js: P5b-X7 turbo-surf#42 exceptions from ts.DOMException
document_basics.js: P5b-X7 turbo-dom#72 exceptions from ts.DOMException
event_listeners.js: P5b-X7 turbo-surf#42 exceptions from ts.DOMException (the capture hook no longer swaps it)
range_contents.js: P5b-X7 turbo-surf#42 exceptions from ts.DOMException (the capture hook no longer swaps it)
animations.js: P5b-X7 turbo-surf#42 exceptions from ts.DOMException instead of a constructor captured at install
document_legacy.js: P5b-X7 turbo-surf#42 exceptions from ts.DOMException instead of a constructor captured at install
document_xpath.js: P5b-X7 turbo-surf#42 exceptions from ts.DOMException instead of a constructor captured at install; 0.7.0 turbo-dom#185 fragment/shadow-root contexts, topmost-ancestor root, empty namespace axis
edit_context.js: P5b-X7 turbo-surf#42 exceptions from ts.DOMException instead of a constructor captured at install
element_internals.js: P5b-X7 turbo-surf#42 exceptions from ts.DOMException instead of a constructor captured at install
file_inputs.js: P5b-X7 turbo-surf#42 exceptions from ts.DOMException instead of a constructor captured at install
form_controls.js: P5b-X7 turbo-surf#42 exceptions from ts.DOMException instead of a constructor captured at install
html_dialog.js: P5b-X7 turbo-surf#42 exceptions from ts.DOMException instead of a constructor captured at install
html_text.js: P5b-X7 turbo-surf#42 exceptions from ts.DOMException instead of a constructor captured at install
input_members.js: P5b-X7 turbo-surf#42 exceptions from ts.DOMException instead of a constructor captured at install
pointer_events.js: P5b-X7 turbo-surf#42 exceptions from ts.DOMException instead of a constructor captured at install
selection.js: P5b-X7 turbo-surf#42 exceptions from ts.DOMException instead of a constructor captured at install
typed_om.js: P5b-X7 turbo-surf#42 exceptions from ts.DOMException instead of a constructor captured at install
user_activation_gates.js: P5b-X7 turbo-surf#42 exceptions from ts.DOMException instead of a constructor captured at install
editing.js: P5b-X7 turbo-dom#72 exceptions from ts.DOMException
element_tokens.js: P5b-X7 turbo-dom#72 exceptions from ts.DOMException
browser_env.js: P5b-X8 turbo-dom#87 MathMLElement interface; style / autofocus / focus() / blur() / on* on SVGElement and MathMLElement with per-interface brand checks; ts.focusElement for internal focusing steps
browser_env.rs: P5b-X8 turbo-dom#87 SVGElement / MathMLElement accessor brands; svg_mathml_element control test module
document_basics.js: P5b-X8 turbo-dom#87 dataset / nonce / tabIndex on HTMLElement, SVGElement and MathMLElement, each brand-checked
element_tokens.js: P5b-X8 turbo-dom#87 focusGroup on MathMLElement
focus_group.js: P5b-X8 turbo-dom#87 focusGroupStart on MathMLElement; navigation focuses through ts.focusElement
focus_group_tests.rs: P5b-X8 turbo-dom#87 the MathMLElement known gap is gone
html_dialog.js: P5b-X8 turbo-dom#87 dialog focusing steps focus through ts.focusElement
browser_env.js: P5b-X8 turbo-dom#90 CSSStyleDeclaration expands / serializes shorthands with rtdom::css_shorthand (__cssShorthandNative), cssText parsing moves repeated properties to the end, longhand aliases resolve; the computed cascade expands UA / animation shorthands natively and drops shorthand entries a later longhand outdates
browser_env.rs: P5b-X8 turbo-dom#90 registers __cssShorthandNative (css_shorthand.rs); css_shorthand control test module
browser_env.js: P5b-X8 turbo-dom#97 longhands take rtdom::css_shorthand::longhand_value spelling / admission; the computed cascade reads the stylesheet grammar text
browser_env.rs: P5b-X8 turbo-dom#97 css_longhand control test module
key_order_tests.rs: P5b-X8 turbo-dom#99 deferred key order moves HTMLTrackElement constants installed before their attributes
browser_env.js: P5b-H1 turbo-dom#110/#111 the 2D context's save() / restore() keep a drawing-state stack, setLineDash stores the dash, the initial direction is inherit
key_order_tests.rs: P5b-H1 turbo-dom#99 a second install into an arranged realm keeps HTMLTrackElement's key order
css_live_tests.rs: P5b-K1 turbo-test#125 getComputedStyle reuse invalidation tests (tree version, CSSOM epoch, top layer, font context, ancestor styles); P5b-L1 turbo-dom#113 cross-realm CSSOM edits
dom_ownership.rs: P5b-K3 turbo-dom#112 deferred ownership reconcile above 256 wrappers + flush_ownership, GC tracking in install, reconcile_all in its own handle scope (from turbo-test PR #105); turbo-test#127 pin_callback_owners without per-call allocation; test modules dom_ownership_alloc_tests, dom_ownership_scale_tests
document_basics.rs: P5-cov-browser-env turbo-dom#137 adoptNode(shadowRoot) throws HierarchyRequestError
view_transitions.rs: P5-cov-browser-env turbo-dom#136 :active-view-transition-type() admits keyword identifiers
browser_env.rs: P5-cov-browser-env removes the element template's unreachable constructor / dataset getters and containsNode method (wrappers are projected before page script runs and JS owns those members: the interface prototypes, document_basics.js dataset, selection.js containsNode)
event_brands.rs: P5-cov-browser-env literal v8::String::new keys unwrap (a short literal cannot exceed v8::String::kMaxLength, so the else-return arms were unreachable)
range_contents.rs: P5-cov-browser-env literal v8::String::new keys unwrap (a short literal cannot exceed v8::String::kMaxLength, so the else-return arms were unreachable)
reference_target.rs: P5-cov-browser-env literal v8::String::new keys unwrap (a short literal cannot exceed v8::String::kMaxLength, so the else-return arms were unreachable)
shadow_html.rs: P5-cov-browser-env literal v8::String::new keys unwrap (a short literal cannot exceed v8::String::kMaxLength, so the else-return arms were unreachable)
shadow_slots.rs: P5-cov-browser-env literal v8::String::new keys unwrap (a short literal cannot exceed v8::String::kMaxLength, so the else-return arms were unreachable)
animations_tests.rs: P5-cov-browser-env harness failure messages via crate_surface::harness_tests::thrown on the line that runs; compare helpers return their differences and have their own tests
control_interfaces_tests.rs: P5-cov-browser-env harness failure messages via crate_surface::harness_tests::thrown on the line that runs; compare helpers return their differences and have their own tests
css_admission_tests.rs: P5-cov-browser-env harness failure messages via crate_surface::harness_tests::thrown on the line that runs; compare helpers return their differences and have their own tests
css_adoption_tests.rs: P5-cov-browser-env harness failure messages via crate_surface::harness_tests::thrown on the line that runs; compare helpers return their differences and have their own tests
dom_implementation_tests.rs: P5-cov-browser-env harness failure messages via crate_surface::harness_tests::thrown on the line that runs; compare helpers return their differences and have their own tests
dom_projection_tests.rs: P5-cov-browser-env harness failure messages via crate_surface::harness_tests::thrown on the line that runs; compare helpers return their differences and have their own tests
editing_tests.rs: P5-cov-browser-env harness failure messages via crate_surface::harness_tests::thrown on the line that runs; compare helpers return their differences and have their own tests
file_inputs_tests.rs: P5-cov-browser-env harness failure messages via crate_surface::harness_tests::thrown on the line that runs; compare helpers return their differences and have their own tests
form_outputs_tests.rs: P5-cov-browser-env harness failure messages via crate_surface::harness_tests::thrown on the line that runs; compare helpers return their differences and have their own tests
form_pseudo_tests.rs: P5-cov-browser-env harness failure messages via crate_surface::harness_tests::thrown on the line that runs; compare helpers return their differences and have their own tests
html_dialog_tests.rs: P5-cov-browser-env harness failure messages via crate_surface::harness_tests::thrown on the line that runs; compare helpers return their differences and have their own tests
key_order_tests.rs: P5-cov-browser-env harness failure messages via crate_surface::harness_tests::thrown on the line that runs; compare helpers return their differences and have their own tests
pointer_events_tests.rs: P5-cov-browser-env harness failure messages via crate_surface::harness_tests::thrown on the line that runs; compare helpers return their differences and have their own tests
sanitizer_tests.rs: P5-cov-browser-env harness failure messages via crate_surface::harness_tests::thrown on the line that runs; compare helpers return their differences and have their own tests
select_element_tests.rs: P5-cov-browser-env harness failure messages via crate_surface::harness_tests::thrown on the line that runs; compare helpers return their differences and have their own tests
utf16_contract_tests.rs: P5-cov-browser-env harness failure messages via crate_surface::harness_tests::thrown on the line that runs; compare helpers return their differences and have their own tests
view_transitions_tests.rs: P5-cov-browser-env harness failure messages via crate_surface::harness_tests::thrown on the line that runs; compare helpers return their differences and have their own tests
probe_harness_tests.rs: P5-cov-browser-env harness failure messages via crate_surface::harness_tests::thrown on the line that runs; compare helpers return their differences and have their own tests
shadow_slots.rs: P5-cov-browser-env native receiver / argument guards the JS caller makes unreachable become expect() (brand-checked receivers, the arguments object, converted markup; the last operation is the catch-all)
shadow_html.rs: P5-cov-browser-env native receiver / argument guards the JS caller makes unreachable become expect() (brand-checked receivers, the arguments object, converted markup; the last operation is the catch-all)
user_activation_gates.js: P5-cov-browser-env turbo-dom#129/#130 a fullscreen request's change task unfocuses outside the element just before firing, and targets the document once the element left it
user_activation_gates.rs: P5-cov-browser-env the hook dispatcher's unreachable guards become expects with their proof (the JS hook passes nodes and events, never asks the history-action queries, never sends dialog-opened / dialog-closed); the dialog light dismiss reads the topmost open dialog once; sweep_storage unit test
user_activation_gates.js: P5-cov-browser-env the query constants are the native's QUERIES indices (0-3)
html_dialog.rs: P5-cov-browser-env the hook dispatcher's and the DOM-scope paths' unreachable guards become expects with their proof
html_popover.rs: P5-cov-browser-env the hook dispatcher's, flush's and the DOM-scope paths' unreachable guards become expects with their proof
custom_elements.rs: P5-cov-browser-env argument guards of the natives only custom_elements.js calls become expects with their proof
selection.rs: P5-cov-browser-env turbo-dom#145 a visibility:hidden <br> still breaks the line in the visible-text model
selection.rs: P5-cov-browser-env the hook dispatcher's unreachable guards (target, unknown operation) and the selection.js source allocation become expects with their proof
browser_env.rs: P5-cov-browser-env removes the unreachable native CharacterData data methods (document_basics.js owns them) and the item / namedItem methods bound on raw node arrays (every public collection copies the rows into its own live collection)
browser_env.js: P5-cov-browser-env no longer copies the removed native CharacterData data methods onto CharacterData.prototype
browser_env.rs: P5-cov-browser-env element-template accessors read their holder's handle through holder_handle (template instances always carry one); the unreachable DocumentType publicId / systemId / __nodeName template getters are gone (document_basics.js defines DocumentType)
browser_env.js: P5-cov-browser-env drops the DocumentType accessors of the replaced interface (document_basics.js defines DocumentType)
browser_env.rs: P5-cov-browser-env drops the template's checkValidity / reportValidity natives and contentEditable setter (form_controls.js and editing.js own them); nodeName's string fallback names only the constant-named kinds
browser_env.js: P5-cov-browser-env stops copying the removed checkValidity / reportValidity natives and the contentEditable setter
browser_env.rs: P5-cov-browser-env attachShadow's native states the ShadowRootInit object literal its custom_elements.js wrapper built and validated (mode, slotAssignment) instead of re-validating it
browser_env.rs: P5-cov turbo-dom#149 a listener ended by execution termination ends the dispatch (rethrown, no later listener or default action)
browser_env.rs: P5-cov turbo-dom#157 a stop set in the target's capture listeners also skips its bubble listeners (Chrome 156)
browser_env.rs: P5-cov-browser-env round 3: the remaining element-template accessors (mode, __attrValue, outerHTML, ownerDocument, isContentEditable) take holder_handle; hide_node_nonce states nonce_units' handle
browser_env.rs: P5-cov-browser-env drops the template isContentEditable getter (editing.js defines it and only brand-checked through the old getter, discarding its value)
browser_env.rs: P5-cov turbo-dom#159 an invalid special form action canonicalizes its host (lowercase, unreserved escapes decoded, other escapes uppercase)
browser_env.rs: P5-cov-browser-env the inline style accessor takes holder_handle (an element-template accessor)
browser_env.rs: P5-cov-browser-env test-only termination checkpoints (cfg(test) watchdog; a no-op otherwise) in wrap_inner and the ownership method / setter guards
browser_env.js: P5-cov-browser-env no longer defines the replaced isContentEditable accessor (editing.js brand-checks through contentEditable)
event_listeners.rs: P5-cov turbo-dom#157 the stop contract test expects Chrome 156's target stop (native_guards_chrome156.json events.stopAtTarget)
sanitizer.rs: P5-cov-browser-env natives called only by their JS shim drop the termination check (script cannot run while terminating) and state the shim's guarantees with expect() (object receivers, converted markup, canonical records, private records the module writes, wrapper creation contexts); the last named operation is the catch-all arm
shadow_slots.rs: P5-cov-browser-env natives called only by their JS shim drop the termination check (script cannot run while terminating) and state the shim's guarantees with expect() (object receivers, converted markup, canonical records, private records the module writes, wrapper creation contexts); the last named operation is the catch-all arm
shadow_html.rs: P5-cov-browser-env natives called only by their JS shim drop the termination check (script cannot run while terminating) and state the shim's guarantees with expect() (object receivers, converted markup, canonical records, private records the module writes, wrapper creation contexts); the last named operation is the catch-all arm
template_contents.rs: P5-cov-browser-env template walks state their guarantees with expect() (wrapped nodes, the installed document, importable template children); serialize drops the doctype / document / fragment arms no queued node can take
event_listeners.js: P5-cov-browser-env turbo-dom#156 addEventListener's {signal: null} is a TypeError (its option-order test's signal getter returns undefined)
event_listeners.rs: P5-cov-browser-env turbo-dom#156 addEventListener's {signal: null} is a TypeError (its option-order test's signal getter returns undefined)
document_basics.rs: P5-cov-browser-env the dispatch native's converted arguments (uint() offsets / counts, string() data / targets / nonces) are expect()s
dom_mutations.rs: P5-cov-browser-env natives / mutation planning state their callers' guarantees with expect() (wrapped targets, an installed document, adopted planned nodes); the last named operation is the catch-all arm
view_transitions.rs: P5-cov-browser-env natives / mutation planning state their callers' guarantees with expect() (wrapped targets, an installed document, adopted planned nodes); the last named operation is the catch-all arm
user_activation_gates.rs: P5-cov-browser-env turbo-dom#150 each established close watcher has an identity; a request stops when its cancel action closed and reopened the dialog
html_dialog.rs: P5-cov-browser-env drops close_blocks (valid_selector already closes blocks left open at EOF; its every mutant survived the EOF selector control)
mutation_observers.rs: P5-cov-browser-env the observer native states mutation_observers.js's object arguments with expect() (schedule is the catch-all); a document wrapper's creation context is an expect()
document_legacy.rs: P5-cov-browser-env canonical_host's bracketed and ends-in-a-number parses map Ok(host) directly (the WHATWG parser yields only IPv6 / IPv4 there)
range_contents.rs: P5-cov-browser-env the contextual-fragment native states its caller's guarantees (a node start container, an installed document, fragment adoption) and install reads the ts namespace / makeNativeFunction browser_env.js defined, with expect()
event_handlers.rs: P5-cov-browser-env turbo-dom#152 an inline handler's form owner is found by HTML local name (tag_name is the uppercase tagName)
html_text.rs: P5-cov-browser-env turbo-dom#154 content of a closed <details> has an empty innerText (rendered with its contents skipped)
html_text.rs: P5-cov-browser-env native argument / receiver guards the JS caller makes unreachable become expect() and the last operation it calls is the match's wildcard arm (C3d)
animations.rs: P5-cov-browser-env native argument / receiver guards the JS caller makes unreachable become expect() and the last operation it calls is the match's wildcard arm (C3d)
document_xpath.rs: P5-cov-browser-env native argument / receiver guards the JS caller makes unreachable become expect() and the last operation it calls is the match's wildcard arm (C3d); 0.7.0 turbo-dom#185 snapshots fragment/shadow-root/detached roots and doctypes
html_invokers.rs: P5-cov-browser-env native argument / receiver guards the JS caller makes unreachable become expect() and the last operation it calls is the match's wildcard arm (C3d)
interest_invokers.rs: P5-cov-browser-env native argument / receiver guards the JS caller makes unreachable become expect() and the last operation it calls is the match's wildcard arm (C3d)
pointer_events.rs: P5-cov-browser-env native argument / receiver guards the JS caller makes unreachable become expect() and the last operation it calls is the match's wildcard arm (C3d)
element_internals.rs: P5-cov-browser-env native argument / receiver guards the JS caller makes unreachable become expect() and the last operation it calls is the match's wildcard arm (C3d)
input_members.rs: P5-cov-browser-env native argument / receiver guards the JS caller makes unreachable become expect() and the last operation it calls is the match's wildcard arm (C3d)
hyperlink_utils.rs: P5-cov-browser-env native argument / receiver guards the JS caller makes unreachable become expect() and the last operation it calls is the match's wildcard arm (C3d)
editing.rs: P5-cov-browser-env native argument / receiver guards the JS caller makes unreachable become expect() and the last operation it calls is the match's wildcard arm (C3d)
focus_group.rs: P5-cov-browser-env native argument / receiver guards the JS caller makes unreachable become expect() and the last operation it calls is the match's wildcard arm (C3d)
reference_target.rs: P5-cov-browser-env native argument / receiver guards the JS caller makes unreachable become expect() and the last operation it calls is the match's wildcard arm (C3d)
element_members.rs: P5-cov-browser-env native argument / receiver guards the JS caller makes unreachable become expect() and the last operation it calls is the match's wildcard arm (C3d)
file_inputs.rs: P5-cov-browser-env native argument / receiver guards the JS caller makes unreachable become expect() and the last operation it calls is the match's wildcard arm (C3d)
event_handlers.rs: P5-cov-browser-env native argument / receiver guards the JS caller makes unreachable become expect() and the last operation it calls is the match's wildcard arm (C3d)
script_state.rs: P5-cov-browser-env (C3d) the text setter's Trusted Types conversion binds its result before the let-else
script_state.rs: P5-cov-browser-env (C3d) copy takes the cloneNode / importNode source and clone nodes (their handles always exist)
input_members.rs: P5-cov-browser-env (C3d) copy takes the cloneNode / importNode source and clone nodes (their handles always exist)
editing_tests.rs: P5-cov-browser-env (C3d) harness failure branches run on their passing line (eager messages, unwrap_or_else(thrown), one drain checkpoint after the task loop); stand-in hooks and compare helpers have their own tests
file_inputs_tests.rs: P5-cov-browser-env (C3d) harness failure branches run on their passing line (eager messages, unwrap_or_else(thrown), one drain checkpoint after the task loop); stand-in hooks and compare helpers have their own tests
computed_defaults_tests.rs: P5-cov-browser-env (C3d) harness failure branches run on their passing line (eager messages, unwrap_or_else(thrown), one drain checkpoint after the task loop); stand-in hooks and compare helpers have their own tests
typed_om_tests.rs: P5-cov-browser-env (C3d) harness failure branches run on their passing line (eager messages, unwrap_or_else(thrown), one drain checkpoint after the task loop); stand-in hooks and compare helpers have their own tests
animations_tests.rs: P5-cov-browser-env (C3d) harness failure branches run on their passing line (eager messages, unwrap_or_else(thrown), one drain checkpoint after the task loop); stand-in hooks and compare helpers have their own tests
probe_harness_tests.rs: P5-cov-browser-env (C3d) harness failure branches run on their passing line (eager messages, unwrap_or_else(thrown), one drain checkpoint after the task loop); stand-in hooks and compare helpers have their own tests
document_legacy_tests.rs: P5-cov-browser-env (C3d) harness failure branches run on their passing line (eager messages, unwrap_or_else(thrown), one drain checkpoint after the task loop); stand-in hooks and compare helpers have their own tests
ownership_guard_tests.rs: P5-cov-browser-env (C3d) harness failure branches run on their passing line (eager messages, unwrap_or_else(thrown), one drain checkpoint after the task loop); stand-in hooks and compare helpers have their own tests
html_popover.rs: P5-cov-browser-env (C3e) turbo-dom#160 forgiving :is()/:where() lists drop an invalid :popover-open() branch
view_transitions.rs: P5-cov-browser-env (C3e) turbo-dom#161 MathML roots get the UA math / block math box, unsupported internal ruby displays are invalid, only SVG-namespace <svg> is replaced
document_legacy_probe.js: P5-cov-browser-env (C3e) document.domain fullwidth-digit IPv4 inputs (non-ASCII IP canonicalization)
document_legacy_chrome156.json: P5-cov-browser-env (C3e) recaptured with the fullwidth-digit IPv4 domain inputs
css_selector_syntax.rs: P5-cov-browser-env (C3e) selector lists drop their unreachable non-comma and empty-unforgiving branches
dom_ownership.rs: P5-cov-browser-env (C3e) test-only counted watchdog in retain_helper (cfg(test))
cssom_parser.rs: P5-cov-browser-env (C3e) the declaration parsers share important() for the !important suffix and the end of the value
trusted_types.rs: P5-cov-browser-env (C3e) the sink mapping's OnceLock is a module-level static
cssom_parser.rs: P5-cov-browser-env (C3e) turbo-dom#164 keyframe selectors outside 0%..100% drop their rule
document_legacy.rs: P5-cov-browser-env (C3e) set_domain's IP test reads as 'parses to a non-domain host'
browser_env.rs: P5-cov-browser-env (D1) turbo-dom#114 arg_handle removed (its only caller, contains(), checks its Node argument itself); required-argument counts, contains() / removeAttributeNode() parameter types, setAttribute / toggleAttribute name validation, document / doctype textContent is null
browser_env.js: P5-cov-browser-env (D1) turbo-dom#114 Element / CharacterData ChildNode copies brand-check their interface; scrollIntoView / scrollTo / scrollBy return a ScrollResult promise and convert their dictionaries
document_basics.js: P5-cov-browser-env (D1) turbo-dom#114 DocumentType ChildNode copies brand-check a doctype
css_policy.rs: P5-cov-browser-env (D1) turbo-dom#163 a <style> in a document without a browsing context is allowed a sheet (no policy, nothing cached)
interface_members.js: P5-cov-browser-env (D1) turbo-dom#165 HTMLMediaElement constants are created configurable so key_order.js can place the reflected attributes first
template_contents.rs: P5-cov-browser-env (D2) turbo-dom#151 serialize leaves a pending termination pending (returns nothing)
browser_env.rs: P5-cov-browser-env (D2) turbo-dom#151 dispatch_host_event delivers nothing while a termination is pending
custom_elements.rs: P5-cov-browser-env (D2) turbo-dom#140 no per-call cap on custom element reactions or queued mutation events (Chrome 156 has none; the 4096 caps terminated real pages)
animations.rs: P5-cov-browser-env (D2) turbo-dom#155 keyframe values: %g number text from the token source, var() / env() values keep their specified text, length-only properties Lightning CSS lacks, bare-zero spelling per property grammar, no negative line-height
user_activation_gates.rs: P5-cov-browser-env (D2) turbo-dom#131 created_details: parser-created / cloned open details run the attribute changed steps from closed
custom_elements.rs: P5-cov-browser-env (D2) turbo-dom#131 parser_inserted reports the parsed subtrees' open details
browser_env.rs: P5-cov-browser-env (D2) turbo-dom#131 cloneNode reports the clone's open details
html_popover.rs: P5-cov-browser-env (D2) turbo-dom#139 Chrome 156 exception messages; show / toggle during a show (or a nested hide) throw; a nested hide runs without events; busy is tracked by show / hide themselves
browser_env.js: P5-cov-browser-env (D2) turbo-dom#170 an unchecked longhand the native parser rejects is accepted when its rtdom spelling (math simplified) parses
event_handlers.rs: P5-cov-browser-env (D2) turbo-dom#153 a failed handler compile is kept and reported when the handler is read or its event dispatched
browser_env.rs: P5-cov-browser-env (D2) turbo-dom#153 dispatch reports the path's pending handler compile errors
browser_env.rs: P5-cov-browser-env (D2) turbo-dom#119 the event record keeps the pre-retargeting hitTarget
user_activation_gates.rs: P5-cov-browser-env (D2) turbo-dom#119 light dismiss reads the record's hitTarget
selection.rs: P5-cov-browser-env (D2) turbo-dom#144 text model: default-slot text children, tabs before any rendered table cell, a row / table end's newline only before more content, length-changing and capitalize text-transform in toString
html_invokers.js: D5 turbo-dom#172 activation helpers call captured accessors through a captured Reflect.apply
browser_env.js: D5 turbo-dom#172 the insertion / event / handler paths and turbo-dom#175 the CSSOM use intrinsics captured at install
document_basics.js: D5 turbo-dom#172 check / collection / document element helpers use intrinsics captured at install
selection.js: D5 turbo-dom#144 both table edges keep their caret edge flag
browser_env.rs: D5 turbo-dom#173 Blink's call-without-new messages; turbo-dom#172 captured_intrinsics.js + InlineHandlerSetter
event_handlers.rs: D5 turbo-dom#172 inline handlers set on* through the setter captured at install
html_popover.rs: D5 turbo-dom#171 an inert document schedules on its realm's scheduler
element_relations.rs: A1 safety audit (turbo-dom#183) invariant / page-reachable notes above unwraps
form_pseudo.rs: A1 safety audit (turbo-dom#183) invariant / page-reachable notes above unwraps
key_order.rs: A1 safety audit (turbo-dom#183) invariant / page-reachable notes above unwraps
select_element.rs: A1 safety audit (turbo-dom#183) invariant / page-reachable notes above unwraps
storage_ownership.rs: A1 safety audit (turbo-dom#183) invariant / page-reachable notes above unwraps
typed_om.rs: A1 safety audit (turbo-dom#183) invariant / page-reachable notes above unwraps
shadow_html.js: turbo-dom#199 engine member paths use captured intrinsics
view_transitions.js: turbo-dom#199 engine member paths use captured intrinsics
element_members.js: turbo-dom#199/#222 engine member paths use captured intrinsics and the private engine namespace
form_collections.js: turbo-dom#199/#222 engine member paths use captured intrinsics and the private engine namespace
form_pseudo.js: turbo-dom#222 engine code reads the private engine namespace (no page-reachable Symbol.for key)
hyperlink_utils.js: turbo-dom#222 engine code reads the private engine namespace (no page-reachable Symbol.for key)
mutation_observers.js: turbo-dom#222 engine code reads the private engine namespace (no page-reachable Symbol.for key)
sanitizer.js: turbo-dom#222 engine code reads the private engine namespace (no page-reachable Symbol.for key)
script_text.js: turbo-dom#222 engine code reads the private engine namespace (no page-reachable Symbol.for key)
shadow_slots.js: turbo-dom#222 engine code reads the private engine namespace (no page-reachable Symbol.for key)
template_contents.js: turbo-dom#222 engine code reads the private engine namespace (no page-reachable Symbol.for key)
trusted_types.js: turbo-dom#222 engine code reads the private engine namespace (no page-reachable Symbol.for key)
html_popover.js: benv-js r1 popover members call captured intrinsics through Reflect.apply (turbo-dom#194)
element_relations.js: benv-js r2 member paths call captured intrinsics, not page-replaceable builtins (turbo-dom#194)
element_tokens.js: benv-js r2 member paths call captured intrinsics, not page-replaceable builtins (turbo-dom#194)
interest_invokers.js: benv-js r2 member paths call captured intrinsics, not page-replaceable builtins (turbo-dom#194)
focus_group.js: benv-js r2 member paths call captured intrinsics, not page-replaceable builtins (turbo-dom#194)
form_outputs.js: benv r4 meter / progress number parsing slices through a captured String.prototype.slice (turbo-dom#199)
reference_target.js: benv-js r2 member paths call captured intrinsics, not page-replaceable builtins (turbo-dom#194)
browser_env.js: benv-js r2 member paths call captured intrinsics, not page-replaceable builtins (turbo-dom#194)
form_controls.js: benv-js r2 member paths call captured intrinsics, not page-replaceable builtins (turbo-dom#194)
typed_om.js: benv-js r2 member paths call captured intrinsics, not page-replaceable builtins (turbo-dom#194)
file_inputs.js: benv-js r2 member paths call captured intrinsics, not page-replaceable builtins (turbo-dom#194)
input_members.js: benv-js r2 member paths call captured intrinsics, not page-replaceable builtins (turbo-dom#194)
html_invokers.js: benv-js r2 member paths call captured intrinsics, not page-replaceable builtins (turbo-dom#194)
user_activation_gates.js: benv-js r2 member paths call captured intrinsics, not page-replaceable builtins (turbo-dom#194)
focus_group_tests.rs: benv-js r2 member paths call captured intrinsics, not page-replaceable builtins (turbo-dom#194)
browser_env.js: D15 captureNodeIntrinsics re-captures members defined after bootstrap (Document#documentElement) and fails install on any non-function entry (turbo-dom#199 regression)
browser_env.rs: D15 namespace_lookup_on_non_element_nodes_matches_chrome156 control test
browser_env.rs: turbo-test#204 wrappers carry a tree generation next to their DOM id (owner_tag/tagged_owner); handle_of refuses a wrapper of a discarded tree or a handle its tree never minted
document_basics.rs: turbo-test#204 adoption tags moved wrappers with the target tree's generation
dom_ownership.rs: turbo-test#204 ownership grouping skips wrappers of a discarded tree
browser_env.rs: turbo-dom#186 XML documents (xml_documents module, parse_xml_document_units, XMLSerializer install; innerHTML / outerHTML of XML documents serialize and parse XML); CDATA sections are named #cdata-section, cloned / imported and read as character data
document_basics.rs: turbo-dom#186 createCDATASection natives (isXML, createCDATA); adoption copies CDATA sections
document_basics.js: turbo-dom#186 createCDATASection creates CDATA sections in XML documents (Chrome's NotSupportedError / InvalidCharacterError messages otherwise)
template_contents.rs: turbo-dom#186 HTML serialization writes a CDATA section as escaped text
animations.js: 0.7.0 turbo-dom#187 CSSAnimation / CSSTransition for declarative animations and transitions, created on style resolution; composite order transitions, CSS animations, script; transition-property all, none under display:none ancestors; 0.7.0 turbo-dom#233 getKeyframes() property order = Blink's hash-map bucket order over Chrome 156 CSSPropertyIDs (scripts/blink-property-ids.py), boundary keyframes per GetComputedKeyframes
browser_env.js: 0.7.0 turbo-dom#187 private ns.cssKeyframes export of @keyframes rule records for CSS animations
animations_tests.rs: 0.7.0 turbo-dom#187 css_animations Chrome 156 control test; control() accepts the frozen headless shell's HeadlessChrome product name; turbo-dom#233 the keyframe order matches Chrome exactly (KNOWN_GAP removed)
browser_env.rs: 0.7.0 turbo-dom#135 installed (page loads and source-position installs included) and parsed documents parse HTML processing instructions like Chrome 156 (Tree::set_processing_instructions / parse_utf16_with_processing_instructions)
sanitizer.rs: 0.7.0 turbo-dom#135 parseHTML documents parse processing instructions like Chrome; Document-level processing instructions are kept, like comments
sanitizer.js: 0.7.0 turbo-dom#135 a safe setHTML dictionary without processing-instruction lists allows none (Chrome 156)
edge_probes_tests.rs: 0.7.0 turbo-dom#135 html_processing_instructions and page_processing_instructions Chrome 156 control tests; the sanitizer probe's processing-instruction KNOWN_GAP rows are gone
browser_env.rs: 0.7.0 turbo-dom#249 the install splits into bootstrap_engine + attach_document (TURBO_DOM_ATTACH_PATH), install scripts are counted for the test gate, and turbo-dom#249 native callbacks are registered as V8 external references through ext! (startup snapshot)
realm_ownership.rs: 0.7.0 turbo-dom#249 DocumentGraph::retire_nodes drops a replaced tree's node records when a document is attached
custom_elements.rs: 0.7.0 turbo-dom#249 native callbacks are registered as V8 external references through ext! (startup snapshot)
document_legacy.rs: 0.7.0 turbo-dom#249 native callbacks are registered as V8 external references through ext! (startup snapshot)
event_listeners.rs: 0.7.0 turbo-dom#249 native callbacks are registered as V8 external references through ext! (startup snapshot)
html_popover.rs: 0.7.0 turbo-dom#249 native callbacks are registered as V8 external references through ext! (startup snapshot)
mutation_observers.rs: 0.7.0 turbo-dom#249 native callbacks are registered as V8 external references through ext! (startup snapshot)
range_contents.rs: 0.7.0 turbo-dom#249 native callbacks are registered as V8 external references through ext! (startup snapshot)
script_state.rs: 0.7.0 turbo-dom#249 native callbacks are registered as V8 external references through ext! (startup snapshot)
select_element.rs: 0.7.0 turbo-dom#249 native callbacks are registered as V8 external references through ext! (startup snapshot)
selection.rs: 0.7.0 turbo-dom#249 native callbacks are registered as V8 external references through ext! (startup snapshot)
trusted_types.rs: 0.7.0 turbo-dom#249 native callbacks are registered as V8 external references through ext! (startup snapshot)
browser_env.rs: 0.7.0 turbo-dom#249 function-holding context slots register with the rehydrate registry (fn_slots!) and are captured through context_rehydrate::capture/store (startup snapshot)
custom_elements.rs: 0.7.0 turbo-dom#249 function-holding context slots register with the rehydrate registry (fn_slots!) and are captured through context_rehydrate::capture/store (startup snapshot)
document_legacy.rs: 0.7.0 turbo-dom#249 function-holding context slots register with the rehydrate registry (fn_slots!) and are captured through context_rehydrate::capture/store (startup snapshot)
editing.rs: 0.7.0 turbo-dom#249 function-holding context slots register with the rehydrate registry (fn_slots!) and are captured through context_rehydrate::capture/store (startup snapshot)
element_internals.rs: 0.7.0 turbo-dom#249 function-holding context slots register with the rehydrate registry (fn_slots!) and are captured through context_rehydrate::capture/store (startup snapshot)
event_listeners.rs: 0.7.0 turbo-dom#249 function-holding context slots register with the rehydrate registry (fn_slots!) and are captured through context_rehydrate::capture/store (startup snapshot)
file_inputs.rs: 0.7.0 turbo-dom#249 function-holding context slots register with the rehydrate registry (fn_slots!) and are captured through context_rehydrate::capture/store (startup snapshot)
focus_group.rs: 0.7.0 turbo-dom#249 function-holding context slots register with the rehydrate registry (fn_slots!) and are captured through context_rehydrate::capture/store (startup snapshot)
form_pseudo.rs: 0.7.0 turbo-dom#249 function-holding context slots register with the rehydrate registry (fn_slots!) and are captured through context_rehydrate::capture/store (startup snapshot)
html_invokers.rs: 0.7.0 turbo-dom#249 function-holding context slots register with the rehydrate registry (fn_slots!) and are captured through context_rehydrate::capture/store (startup snapshot)
interest_invokers.rs: 0.7.0 turbo-dom#249 function-holding context slots register with the rehydrate registry (fn_slots!) and are captured through context_rehydrate::capture/store (startup snapshot)
pointer_events.rs: 0.7.0 turbo-dom#249 function-holding context slots register with the rehydrate registry (fn_slots!) and are captured through context_rehydrate::capture/store (startup snapshot)
range_contents.rs: 0.7.0 turbo-dom#249 function-holding context slots register with the rehydrate registry (fn_slots!) and are captured through context_rehydrate::capture/store (startup snapshot)
select_element.rs: 0.7.0 turbo-dom#249 function-holding context slots register with the rehydrate registry (fn_slots!) and are captured through context_rehydrate::capture/store (startup snapshot)
selection.rs: 0.7.0 turbo-dom#249 function-holding context slots register with the rehydrate registry (fn_slots!) and are captured through context_rehydrate::capture/store (startup snapshot)
user_activation_gates.rs: 0.7.0 turbo-dom#249 function-holding context slots register with the rehydrate registry (fn_slots!) and are captured through context_rehydrate::capture/store (startup snapshot)
browser_env.rs: 0.7.0 turbo-dom#249 snapshot rehydrate: native install halves split out for startup_snapshot::rehydrate, template data keyed through template_data while a snapshot is built
collection_records.rs: 0.7.0 turbo-dom#249 snapshot rehydrate: native install halves split out for startup_snapshot::rehydrate, template data keyed through template_data while a snapshot is built
document_legacy.rs: 0.7.0 turbo-dom#249 snapshot rehydrate: native install halves split out for startup_snapshot::rehydrate, template data keyed through template_data while a snapshot is built
html_popover.rs: 0.7.0 turbo-dom#249 snapshot rehydrate: native install halves split out for startup_snapshot::rehydrate, template data keyed through template_data while a snapshot is built
realm_ownership.rs: 0.7.0 turbo-dom#249 snapshot rehydrate: native install halves split out for startup_snapshot::rehydrate, template data keyed through template_data while a snapshot is built
template_contents.rs: 0.7.0 turbo-dom#249 snapshot rehydrate: native install halves split out for startup_snapshot::rehydrate, template data keyed through template_data while a snapshot is built
dom_isolation.rs: 0.7.0 turbo-dom#249 step 5: test isolates come from tests::new_isolate (the startup snapshot under TURBO_DOM_SNAPSHOT_PATH) or tests::plain_isolate for bootstrap-configuring tests
frame_tokens_tests.rs: 0.7.0 turbo-dom#249 step 5: test isolates come from tests::new_isolate (the startup snapshot under TURBO_DOM_SNAPSHOT_PATH) or tests::plain_isolate for bootstrap-configuring tests
html_meta_tests.rs: 0.7.0 turbo-dom#249 step 5: test isolates come from tests::new_isolate (the startup snapshot under TURBO_DOM_SNAPSHOT_PATH) or tests::plain_isolate for bootstrap-configuring tests
iframe_credentialless_tests.rs: 0.7.0 turbo-dom#249 step 5: test isolates come from tests::new_isolate (the startup snapshot under TURBO_DOM_SNAPSHOT_PATH) or tests::plain_isolate for bootstrap-configuring tests
mutation_observers_tests.rs: 0.7.0 turbo-dom#249 step 5: test isolates come from tests::new_isolate (the startup snapshot under TURBO_DOM_SNAPSHOT_PATH) or tests::plain_isolate for bootstrap-configuring tests
shadow_slots_tests.rs: 0.7.0 turbo-dom#249 step 5: test isolates come from tests::new_isolate (the startup snapshot under TURBO_DOM_SNAPSHOT_PATH) or tests::plain_isolate for bootstrap-configuring tests
range_live.rs: 0.7.0 turbo-dom#249 step 5: the live-range registry is persisted into a snapshot and re-registered on rehydrate
browser_env.rs: 0.7.0 turbo-dom#249 step 5: snapshot_blob / install_from_snapshot / TURBO_DOM_SNAPSHOT_PATH install path; 0.7.0 turbo-dom#249 step 5: test isolates come from tests::new_isolate (the startup snapshot under TURBO_DOM_SNAPSHOT_PATH) or tests::plain_isolate for bootstrap-configuring tests
custom_elements.rs: 0.7.0 turbo-dom#249 step 5: constructor delegates are template_data keys while a snapshot is built
mutation_observers.rs: 0.7.0 turbo-dom#249 step 5: the delivery function's pending array is template data via template_data
html_popover.rs: 0.7.0 turbo-dom#249 step 5: the flush function's data is template data via template_data
collection_records.rs: 0.7.0 turbo-dom#249 step 5: a snapshot isolate adopts the snapshot's record key in whichever context first needs it
reference_target.rs: 0.7.0 turbo-dom#249 step 5: ensure_key for snapshot rehydrate
dom_ownership.rs: 0.7.0 turbo-dom#249 step 5: GC_EPOCH visible to the sweep test
browser_env.js: turbo-dom#254 CSSGroupingRule / CSSConditionRule and the @container / @media / @supports / @layer / @scope / @starting-style rule interfaces (attributes, insertRule / deleteRule, normalized container query)
css_admission_tests.rs: turbo-dom#254 grouping / condition rules vs their Chrome 156 control
browser_env.rs: 0.7.0 R1 #13 run_js compiles through run_engine_script_cached (only fixed engine scripts reach the bytecode cache); R1 #14 the selector memo skips selectors over 512 units and is cleared by each install and reset
browser_env.js: 0.7.0 R1 #15 the node-intrinsics probe div is released after use, so no closure carries it into a startup snapshot
realm_ownership.rs: 0.7.0 R1 #15 retire_nodes leaves only the document in its own ownership component
browser_env.js: 0.7.0 turbo-dom#273 getComputedStyle applies style rules nested in @supports / @layer / @media / @scope (condition evaluation, cascade-layer order), never @container / @starting-style
css_admission_tests.rs: 0.7.0 turbo-dom#273 grouping-rule cascade vs its Chrome 156 control
browser_env.js: 0.7.0 turbo-dom#275 the computed-style cascade orders rules by Selectors 4 specificity; turbo-dom#276 @scope proximity, :scope bound to the scoping root, & as :where(:scope)
browser_env.rs: 0.7.0 turbo-dom#275 __parseCssNative 'specificity' mode (the cascade parser's complex selectors with their specificity)
browser_env.js: 0.7.1 turbo-dom#279 subtree-scoped style invalidation: reused computed styles key on Tree::style_generation by the sheets' selector scope, the style filter, rule-set invalidation of added sheets, animation targets' generations
browser_env.rs: 0.7.1 turbo-dom#279 __computedStyleGeneration / __computedStyleFilter / __computedStyleTouch natives
animations.js: 0.7.1 turbo-dom#279 the effect-target index reports the targets it left and joined to invalidateAnimatedStyles
css_live_tests.rs: 0.7.1 turbo-dom#279 style_invalidation_tests submodule; the reuse test mutates an attribute no style filter skips
browser_env.js: 0.7.1 turbo-dom#307 rule buckets: a cascade skips style rules whose rightmost compound names no class or id the element carries; test-only __noteRuleProbe hook
browser_env.rs: 0.7.1 turbo-dom#307 test-only __noteRuleProbe native (RULE_PROBES counter)
css_live_tests.rs: 0.7.1 turbo-dom#307 __cssTestRuleProbes getter and the rule_bucket_tests submodule
browser_env.js: 0.7.1 turbo-dom#307 part 2 style sharing between same-signature siblings, kept per-sheet rule entries, an unchanged sheet list keeps its identity, the last bucket index extended; turbo-test#227 part 2 cascaded declarations reused under a volatile (animated) style; test-only __noteStyleShare / __styleShareOff hooks
browser_env.rs: 0.7.1 turbo-dom#307 part 2 CSSOM structure epoch natives (__cssomStructureEpoch / __bumpCssomStructure); test-only STYLE_SHARES counter and STYLE_SHARE_OFF switch
css_live_tests.rs: 0.7.1 turbo-dom#307 part 2 __cssTestStyleShares / __cssTestStyleShareOff and the style_sharing_tests submodule
form_checked_state.rs: 0.7.1 perf the checked-radio owner scan runs once per (document, tree version); test-only OWNER_SCANS counter
browser_env.js: 0.7.1 perf the internal-call dispatcher passes arguments as array literals; stable computed styles reused at an unchanged world stamp; the owner's sheet list holds while either tree version does; test-only __noteSheetRead hook
browser_env.rs: 0.7.1 perf test-only STYLE_GENERATION_READS / SHEET_READS counters; the snapshot fingerprint folds in the engine scripts' hash (fingerprint_of)
css_admission_tests.rs: 0.7.0 turbo-dom#275/#276 specificity and @scope proximity vs their Chrome 156 control
control_labels.rs: 0.7.0 perf turbo-dom#271 label lookups read a per-tree-version index (first element per id, label candidates per host chain) + a test-only walk counter
browser_env.js: 0.8.0 turbo-dom#341 the document.createEvent stub moves to html_reflections.js (Chrome's createEvent table)
browser_env.js: 0.8.0 turbo-dom#322 ns.cssSupports / cssSupportsProperty (CSS.supports from the engine grammar), if() is a substitution function, a supports declaration followed by ';' is false
browser_env.rs: 0.8.0 turbo-dom#323 installs html_reflections.js and html_media (html_media.rs/.js) after interface_members.js; interface_parity and css_supports control test modules
element_tokens.js: 0.8.0 turbo-dom#323 ns.defineTokenList and per-list supported tokens (relList / sizes / blocking / controlsList)
element_relations.rs: 0.8.0 turbo-dom#323 a src attribute change runs the media element load algorithm (html_media::attribute_changed)
form_collections.js: 0.8.0 turbo-dom#323 fieldset.elements and datalist.options live collections
cssom_parser.rs: 0.8.0 turbo-dom#322 if() as an arbitrary substitution function with its condition grammar
typed_om.js: 0.8.0 turbo-dom#322 anchor-name / anchor-scope / timeline-scope / position-anchor dashed-ident grammars (fixedGrammar)
user_activation_gates.rs: 0.8.0 turbo-dom#323 ActivationQuery::Sticky and sticky_activation() for media play()'s autoplay policy
computed_defaults_tests.rs: 0.8.0 turbo-dom#323 the test activation host answers ActivationQuery::Sticky
browser_env.rs: 0.8.0 turbo-dom#339 wrapping an audio / video / source / track element turns on html_media's mutation recording (html_media::observe); method and setter calls run html_media's pending insertion steps after the mutation flush; clear_interface_records clears them; html_media_events control test module
mutation_observers.rs: 0.8.0 turbo-dom#339 recording() includes html_media::recording(); childList records reach html_media::mutation
event_listeners.js: 0.8.0 turbo-dom#339 ns.makeEventTarget gives an engine object (html_media.js's TextTrackList) a listener record
browser_env.js: 0.8.0 turbo-dom#318 buttons and button-like inputs compute html.css's ButtonFace background-color, rgb(239, 239, 239)
css_live_tests.rs: 0.8.0 turbo-dom#318 button UA background-color vs its Chrome 156 control
animations_chrome156.json: 0.8.0 turbo-dom#340 recapture with Animation rangeStart / rangeEnd (#369)
trusted_types_mapping.json: 0.8.0 onchecked / onopenerchange map to TrustedScript like Chrome 156 (turbo-surf#154)
trusted_types_chrome155.json: 0.8.0 recaptured in Chrome 156.0.8078.47 with the same pinned cases / probe / collector (the moved path is kept); only onchecked / onopenerchange join the mapping (turbo-surf#154)
document_xpath.js: 0.8.0 turbo-dom#297 cc <= 15 helper extraction (behaviour-preserving)
document_basics.js: 0.8.0 turbo-dom#297 cc <= 15 helper extraction (behaviour-preserving)
mutation_observers.js: 0.8.0 turbo-dom#297 cc <= 15 helper extraction (behaviour-preserving)
html_invokers.js: 0.8.0 turbo-dom#297 cc <= 15 helper extraction (behaviour-preserving)
event_listeners.js: 0.8.0 turbo-dom#297 cc <= 15 helper extraction (behaviour-preserving)
interest_invokers.js: 0.8.0 turbo-dom#297 cc <= 15 helper extraction (behaviour-preserving)
form_outputs.js: 0.8.0 turbo-dom#297 cc <= 15 helper extraction (behaviour-preserving)
element_relations.js: 0.8.0 turbo-dom#297 cc <= 15 helper extraction (behaviour-preserving)
element_internals.js: 0.8.0 turbo-dom#297 cc <= 15 helper extraction (behaviour-preserving)
dom_implementation.js: 0.8.0 turbo-dom#297 cc <= 15 helper extraction (behaviour-preserving)
editing.js: 0.8.0 turbo-dom#389 review: skipEmojiExtendersBackward consumes the emoji base again (Backspace over 👍🏽 / ❤️ / 1️⃣ deletes the sequence, Chrome 156)
editing_tests.rs: 0.8.0 turbo-dom#389 review: the trusted-input control accepts the headless shell's HeadlessChrome/156.0.8078.47
trusted_types.rs: 0.8.0 turbo-dom#389 review: Object.prototype-named namespaces / properties are unknown names (Chrome 156) test
trusted_types.js: 0.8.0 turbo-dom#389 review: KNOWN_NS / SCRIPT_TEXT_PROPS have a null prototype (Object.prototype names are unknown, Chrome 156)
browser_env.rs: 0.8.0 turbo-dom#389 review: initMouseEvent receiver-before-arguments test
browser_env.js: 0.8.0 turbo-dom#389 review: initMouseEvent checks its receiver before the argument count (main / Chrome 156)
browser_env.js: 0.8.0 turbo-dom#389 review: the binding's own text-control selection model is reachable on the private namespace (fallbackControlSelection) for its unit test
browser_env.rs: 0.8.0 turbo-dom#389 review: fallback setRangeText 'preserve' unit test
browser_env.js: 0.8.0 turbo-dom#389 review: setRangeText 'preserve' captures the selection before the value write (main)
browser_env.js: 0.8.0 turbo-dom#389 review: the primordial dispatcher's string / function extras return a shared NOT_HANDLED sentinel instead of a {hit, value} object per call
browser_env.rs: 0.8.0 turbo-dom#389 review: mark_worker_context(scope, context) returns Result and refuses a context that already holds a window (snapshot_blob() contexts included); WindowAlreadyInstalled
editing_input_steps.json: 0.8.0 turbo-dom#389 review: Backspace / execCommand('delete') after x + 👍🏽 / ❤️ / 1️⃣ steps
editing_input_chrome156.json: 0.8.0 turbo-dom#389 review: recaptured with the frozen headless shell (HeadlessChrome/156.0.8078.47, the collector's current flags) over the extended steps; the existing rows are unchanged
browser_env.js: 0.8.0 turbo-dom#389 review 2: validForTypePatterns has a null prototype (<button type=constructor value=x>.value is "x", main / Chrome 156)
browser_env.js: 0.8.0 turbo-dom#389 review 2: the binding's own text-control selection model and its fallbackControlSelection hook are removed (selection.js overwrites every member in every install)
browser_env.rs: 0.8.0 turbo-dom#389 review 2: the fallback setRangeText 'preserve' unit test is removed with the fallback
editing.js: 0.8.0 turbo-dom#389 review 2: skipZwjSequencesBackward takes a skin-tone modifier / FE0F before a ZWJ with its base (Backspace after x + 👨🏽‍💻 leaves x, Chrome 156)
editing_input_steps.json: 0.8.0 turbo-dom#389 review 2: Backspace / execCommand('delete') after x + 👨🏽‍💻 and Backspace after x + ❤️‍🔥 steps
editing_input_chrome156.json: 0.8.0 turbo-dom#389 review 2: recaptured with the frozen headless shell over the extended steps; the 38 existing rows and collectorSha256 are unchanged
event_listeners.rs: 0.8.1 turbo-dom#398 PR-C1 workspace cc <= 15 gate: aborted / error branches of the records native lifted into helpers (behaviour-preserving)
event_listeners.js: 0.8.3 turbo-dom#488 the AbortSignal.timeout/.any polyfill is moved out to its own abort_signal_polyfill.js run_js call (crate-owned, OWNED below); this file no longer installs it
event_listeners.rs: 0.8.3 turbo-dom#488 registers abort_signal_polyfill.js as a separate init script run
browser_env.js: 0.8.3 PR#489 review: Touch dictionary members convert once in lexical order using Web IDL ToNumber
browser_env.js: 0.8.3 PR#489 review two: TouchList uses canonical native indexed-object hooks for readonly operations and ordinary 2^32-1 property
browser_env.js: 0.8.3 PR#489 review three: TouchEvent sequences convert in dictionary order and native ephemeron records brand foreign-realm getters
script_state.rs: 0.8.3 PR#489 review: initialize parser scripts from imported roots before custom-element reactions
browser_env.rs: 0.8.3 PR#489 review two: replacement parser preserves original script order before canonical declarative-shadow attachment
document_basics.rs: 0.8.3 turbo-dom#506 internal target adoption construction is quiet until canonical wrapper cache transfer
browser_env.js: 0.8.3 explicit per-realm jsdom TouchEvent list compatibility switch, independent of CSS/media; strict Chrome remains default
browser_env.rs: 0.8.3 public TouchEventMode and set_touch_event_mode configure the private per-realm list policy
browser_env.js: 0.8.3 independent computed-style mode retains admitted authored text-decoration shorthand through cascade/cache, without computed color synthesis
browser_env.rs: 0.8.3 public ComputedStyleMode and set_computed_style_mode configure scoped computed serialization
browser_env.js: 0.8.3 text-decoration compatibility metadata captures declared CSSOM serialization after entries are stored, keeping explicit colors and format-only updates coherent
browser_env.rs: 0.8.8 turbo-dom#589 installs the owned check_visibility.js module and its native regression module
browser_env.js: 0.8.8 turbo-dom#589 Chrome-proven hidden-until-found UA content visibility before author cascade
animations.js: 0.8.8 turbo-dom#589 private native flat-path/current closures, captured and removed by check_visibility.js
"
# Crate-owned files under src/ that were not part of the move.
OWNED="queue_microtask_tests.rs lib.rs crate_surface.rs host_internals.rs test_support.rs css_snapshot.rs option_factory_probe.js option_factory_cases.json option_factory_chrome156.json html_image.js html_image_tests.rs html_image_probe.js html_image_cases.json html_image_chrome156.json custom_elements_defined_probe.js custom_elements_defined_cases.json custom_elements_defined_chrome156.json computed_defaults_probe.js computed_defaults_cases.json computed_defaults_chrome156.json computed_defaults_tests.rs dom_reactions_names_probe.js dom_reactions_names_cases.json dom_reactions_names_chrome156.json dom_reactions_tests.rs dom_adoption_reactions_probe.js dom_adoption_reactions_cases.json dom_adoption_reactions_chrome156.json shadow_events_probe.js shadow_events_cases.json shadow_events_chrome156.json shadow_events_tests.rs html_track_probe.js html_track_cases.json html_track_chrome156.json html_track_tests.rs html_track.js"
OWNED="$OWNED patched_builtins_members_probe.js patched_builtins_members_chrome156.json patched_builtins_sweep_probe.js patched_builtins_sweep_chrome156.json patched_builtins_sweep_known.txt"
OWNED="$OWNED image_data.rs image_data_probe.js image_data_chrome156.json image_data_tests.rs"
OWNED="$OWNED canvas_style_probe.js canvas_style_chrome156.json canvas_style_tests.rs canvas_state_probe.js canvas_state_chrome156.json canvas_measure_text_probe.js canvas_measure_text_chrome156.json canvas_measure_text_tests.rs canvas_text.rs canvas_text_metrics_interface_probe.js canvas_text_metrics_interface_chrome156.json canvas_text_attributes_probe.js canvas_text_attributes_chrome156.json canvas_spacing_units_probe.js canvas_spacing_units_chrome156.json canvas_ic_unit_probe.js canvas_ic_unit_chrome156.json"
OWNED="$OWNED css_shorthand.rs css_shorthand_tests.rs css_longhand_tests.rs svg_mathml_element_probe.js svg_mathml_element_cases.json svg_mathml_element_chrome156.json svg_mathml_element_tests.rs"
OWNED="$OWNED dom_exception_realm_probe.js dom_exception_realm_cases.json dom_exception_realm_chrome156.json dom_exception_realm_tests.rs custom_elements_collect_tests.rs html_image_srcset_probe.js html_image_srcset_cases.json html_image_srcset_chrome156.json html_image_srcset_tests.rs reflected_urls_probe.js reflected_urls_cases.json reflected_urls_chrome156.json reflected_urls_tests.rs"
OWNED="$OWNED document_domain_probe.js document_domain_cases.json document_domain_chrome156.json"
OWNED="$OWNED dom_ownership_alloc_tests.rs dom_ownership_scale_tests.rs realm_ownership_tests.rs perf_gates_tests.rs"
OWNED="$OWNED install_split_tests.rs external_refs.rs startup_snapshot.rs startup_snapshot_tests.rs context_rehydrate.rs context_rehydrate_tests.rs snapshot_rehydrate_tests.rs template_data.rs"
OWNED="$OWNED engine_namespace_tests.rs engine_namespace_probe.js window_interface_probe.js window_interface_chrome156.json window_interface.js"
OWNED="$OWNED native_guards_probe.js native_guards_chrome156.json native_guards_tests.rs close_watchers_probe.js close_watchers_chrome156.json close_watchers_tests.rs host_api_tests.rs stale_nodes_tests.rs"
OWNED="$OWNED edge_probes_tests.rs harness_tests.rs termination_tests.rs shadow_slots_edges_probe.js shadow_slots_edges_chrome156.json dom_mutation_validity_probe.js dom_mutation_validity_chrome156.json selector_edges_probe.js selector_edges_chrome156.json sanitizer_edges_probe.js sanitizer_edges_chrome156.json document_edges_probe.js document_edges_chrome156.json receivers_edges_probe.js receivers_edges_chrome156.json event_receivers_edges_probe.js event_receivers_edges_chrome156.json"
OWNED="$OWNED activation_granted_probe.js activation_granted_chrome156.json trusted_controls_tests.rs dialog_popover_edges_probe.js dialog_popover_edges_chrome156.json custom_elements_edges_probe.js custom_elements_edges_chrome156.json selection_text_edges_probe.js selection_text_edges_chrome156.json"
OWNED="$OWNED private_natives_tests.rs binding_termination_tests.rs"
OWNED="$OWNED member_edges_tests.rs host_edges_tests.rs member_edges_probe.js member_edges_chrome156.json"
OWNED="$OWNED guard_edges_tests.rs guard_edges_probe.js guard_edges_chrome156.json"
OWNED="$OWNED stack_edge_tests.rs stack_edge_probe.js stack_edge_chrome156.json"
OWNED="$OWNED reflection_regressions_tests.rs"
OWNED="$OWNED touch_conversion_chrome156.json touch_list_index_chrome156.json document_replacement_shadow.html document_replacement_shadow_chrome156.json document_replacement_realm_chrome156.json"
OWNED="$OWNED touch_event_realm_chrome156.json touch_event_sequence_chrome156.json touch_event_intrinsics_chrome156.json"
OWNED="$OWNED touch_jsdom_jsdom27.json"
OWNED="$OWNED text_decoration_jsdom27.json"
OWNED="$OWNED native_guards_hostile_probe.js native_guards_hostile_chrome156.json"
OWNED="$OWNED reaction_volume_probe.js reaction_volume_chrome156.json"
OWNED="$OWNED computed_form_background_probe.js computed_form_background_chrome156.json"
OWNED="$OWNED activation_focus_probe.js activation_focus_chrome156.json selector_errors_probe.js selector_errors_chrome156.json"
OWNED="$OWNED keyframe_values_probe.js keyframe_values_chrome156.json"
OWNED="$OWNED style_invalidation_probe.js style_invalidation_chrome156.json style_invalidation_tests.rs"
OWNED="$OWNED rule_bucket_tests.rs style_sharing_tests.rs"
OWNED="$OWNED jsdom_media_jsdom27.json jsdom_media_probe.js media_override_chrome156.json media_override_probe.js"
OWNED="$OWNED jsdom_transitions_chrome156.json jsdom_transitions_jsdom27.json jsdom_transitions_probe.js"
OWNED="$OWNED css_animation_events_probe.js css_animation_events_cases.json css_animation_events_chrome156.json"
OWNED="$OWNED details_toggle_probe.js details_toggle_chrome156.json"
OWNED="$OWNED popover_exceptions_probe.js popover_exceptions_chrome156.json"
OWNED="$OWNED xpath_contexts_probe.js xpath_contexts_chrome156.json xpath_contexts_tests.rs"
OWNED="$OWNED css_animations_cases.json css_animations_chrome156.json css_animations_probe.js processing_instructions_chrome156.json processing_instructions_probe.js page_processing_instructions_chrome156.json"
OWNED="$OWNED page_patched_intrinsics_probe.js captured_intrinsics.js"
OWNED="$OWNED xml_documents.rs xml_documents.js xml_documents_tests.rs xml_documents_probe.js xml_documents_chrome156.json xml_inner_html_probe.js xml_inner_html_chrome156.json"
OWNED="$OWNED event_defaultprevented_chrome156.json"
OWNED="$OWNED css_webkit_prefix_chrome156.json css_webkit_prefix_tests.rs dom_ownership_sweep_tests.rs iframe_inline_handler_realm_chrome156.json"
OWNED="$OWNED css_grouping_rules_probe.js css_grouping_rules_chrome156.json"
OWNED="$OWNED css_grouping_cascade_probe.js css_grouping_cascade_chrome156.json"
OWNED="$OWNED css_cascade_specificity_probe.js css_cascade_specificity_chrome156.json"
OWNED="$OWNED inline_style_reuse_probe.js inline_style_reuse_chrome156.json"
OWNED="$OWNED viewport_cssom_tests.rs custom_property_colors_probe.js custom_property_colors_chrome156.json computed_custom_properties_probe.js computed_custom_properties_chrome156.json match_media_probe.js match_media_chrome156.json iframe_viewport_probe.js iframe_viewport_chrome156.json iframe_media_probe.js iframe_media_chrome156.json iframe_cascade_probe.js iframe_cascade_chrome156.json"
OWNED="$OWNED html_media_events_probe.js html_media_events_cases.json html_media_events_chrome156.json html_media_events_tests.rs"
OWNED="$OWNED html_reflections.js canvas_media_sink_chrome158.json canvas_lazy_image_chrome158.json canvas_draw_source_chrome158.json html_media.js html_media.rs interface_parity_probe.js interface_parity_cases.json interface_parity_chrome156.json interface_parity_tests.rs create_event_probe.js create_event_cases.json create_event_chrome156.json css_supports_probe.js css_supports_cases.json css_supports_chrome156.json css_supports_tests.rs"
OWNED="$OWNED listener_errors_probe.js listener_errors_chrome156.json"
OWNED="$OWNED worker_context_tests.rs"
# turbo-dom#338 (tree-counting math, shape()) and #340 (Animation rangeStart / rangeEnd) Chrome 156 controls.
OWNED="$OWNED css_tree_counting_shape_probe.js css_tree_counting_shape_cases.json css_tree_counting_shape_chrome156.json css_tree_counting_shape_tests.rs animation_range_probe.js animation_range_cases.json animation_range_chrome156.json animation_range_tests.rs"
# turbo-dom#358 CSS Nesting Chrome 156 control.
OWNED="$OWNED css_nesting_probe.js css_nesting_cases.json css_nesting_chrome156.json css_nesting_tests.rs"
# turbo-dom#381 / #382 non-Node EventTarget dispatch + microtask checkpoint.
OWNED="$OWNED event_target_dispatch_chrome156.json event_target_dispatch_tests.rs"
# turbo-dom#385 DedicatedWorkerGlobalScope surface + embedder hooks.
OWNED="$OWNED worker_scope.rs worker_scope.js dedicated_worker_global_scope_probe.js dedicated_worker_global_scope_chrome156.json"
# turbo-dom#394 embedder init scripts run before parser inline <script>.
OWNED="$OWNED init_script_tests.rs"
# turbo-dom#488 AbortSignal.timeout/.any polyfill split into its own crate-owned run_js call.
OWNED="$OWNED abort_signal_polyfill.js"
# turbo-dom#507 host-only CSS effect lifecycle API and Chrome control fixtures.
OWNED="$OWNED css_effect_lifecycle.rs css_effect_lifecycle_probe.js css_effect_lifecycle_cases.json css_effect_lifecycle_chrome156.json"
# turbo-dom#504 canonical auxiliary contexts and independent browser controls.
OWNED="$OWNED auxiliary_contexts.rs auxiliary_window_proxy.rs auxiliary_contexts_probe.js auxiliary_contexts_cases.json auxiliary_contexts_chrome156.json"
# Canonical host hyperlink activation is owned by turbo-dom (turbo-dom#510).
OWNED="$OWNED hyperlink_activation.rs"
# turbo-dom#512 shared typed setter result bridge (default void / native SDK Boolean).
OWNED="$OWNED mutation_result.rs"
OWNED="$OWNED auxiliary_window_indexes_cases.json auxiliary_window_indexes_probe.js auxiliary_window_indexes_chrome156.json"
OWNED="$OWNED auxiliary_window_names_cases.json auxiliary_window_names_probe.js auxiliary_window_names_chrome156.json"
# turbo-dom#509 scoped shadow stylesheet lifecycle Chrome controls.
OWNED="$OWNED css_effect_shadow_probe.js css_effect_shadow_cases.json css_effect_shadow_chrome156.json"
# 0.8.4 cross-realm image ownership controls authored here (625472a0).
OWNED="$OWNED html_image_adoption_chrome156.json html_image_adoption_probe.js html_image_crossrealm_tests.rs"
OWNED="$OWNED window_getter_receivers_probe.js window_getter_receivers_chrome158.json"
# Native host, animation and standalone-window modules added for 0.8.7.
OWNED="$OWNED animation_ownership.rs animation_rendering.rs animation_tokens.rs cached_own_box.rs cached_own_box_chrome159.json cached_own_box_probe.js document_checkpoint_host.rs dom_parser.js dom_parser.rs native_dom_adapters_chrome159.json native_dom_adapters_probe.js native_dom_adapters_tests.rs presented_effects.rs sampler_diagnostics.rs sampler_refresh_tests.rs sampler_validation_tests.rs selector_preparation.rs termination_recovery.rs window_history.js window_history.rs xpath_value_admission_chrome159.json xpath_value_admission_probe.js"


# 0.8.8 document streams and contextual range parser, authored here (da4890c2, #586).
OWNED="$OWNED document_stream.js document_stream.rs document_stream_chrome158.json document_stream_jsdom.json document_stream_probe.js document_stream_tests.rs range_parser.rs"
# 0.8.8 native V8 seams: isolate timezone (64a669cc, #501) and optional entry counters (32b1e7b2, #300).
OWNED="$OWNED timezone.rs native_entry_profile.rs"
# Chrome 158 primitive and parser controls; exact crate-local copies retain their source hashes
# (f23ee2d6, 8ec0ce8b, abc8a8d1, 98ab09bd, 0a445dfb; cb89d966 relocation).
OWNED="$OWNED get_attribute_chrome158_0_8127_88.json get_attribute_stable_probe.js node_type_chrome158_0_8127_88.json node_type_stable_chrome_probe.js tag_name_chrome158_0_8127_88.json tag_name_stable_chrome_probe.js utf16_parser_chrome158.json window_getter_receivers_chrome158_0_8127_88.json select_fragment_chrome158.json select_fragment_stable_collector.mjs select_fragment_stable_probe.js live_mutation_input.json live_mutation_probe.js"
# Chrome 158 validity and interest lifecycle/prototype controls, authored here for #553
# (40d20404, bb66a712, f43f7ef4, 1ca1811c, d4fe6de4, b7e92e78).
OWNED="$OWNED form_pseudo_valid_setter_chrome158.json form_pseudo_valid_setter_collector.mjs form_pseudo_valid_setter_probe.js interest_array_poison_chrome158.json interest_array_poison_chrome_control.mjs interest_array_poison_engine_compare.rs interest_array_poison_probe.js interest_blur_timing_chrome158.json interest_blur_timing_chrome_control.mjs interest_blur_timing_probe.js interest_show_reentry_chrome158.json interest_show_reentry_chrome_control.mjs interest_show_reentry_compare.rs interest_show_reentry_probe.js interest_transition_poison_chrome158.json interest_transition_poison_chrome_control.mjs interest_transition_poison_engine_compare.rs interest_transition_poison_probe.js"
# Chrome 158 selector clone/coercion/receiver controls and bounded projection attempts,
# authored here (#553/#588: 16ee90f8, a35d077b, c275ac66, d50a8906, 995d4c45,
# f1f3f9b9, 505e7ac0, 42f36248, 52db4ec4; cb89d966 crate-local collector copies).
OWNED="$OWNED pseudo_reaction_stable_chrome158.json pseudo_reaction_stable_collector.mjs pseudo_reaction_stable_probe.js selector_clone_chrome158.json selector_clone_collector.mjs selector_clone_oracle_tests.rs selector_clone_probe.js selector_coercion_hostile_chrome158.json selector_coercion_hostile_collector.mjs selector_coercion_hostile_probe.js selector_projection_attempt.rs selector_projection_reentry_draft_tests.rs selector_receiver_edge_chrome158.json selector_receiver_edge_probe.js selector_receiver_edge_recorded_collector.mjs selector_receiver_snapshot_regressions.rs selector_receivers_chrome158.json selector_receivers_collector.mjs selector_receivers_engine_compare.rs selector_receivers_probe.js"


# Reviewed 0.8.8 focus-removal/selector follow-up tests (#587/#588):
# 9e48851e focus lifecycle, d3da2dd6 reported-error ordering, 11061e6c reentrant controls.
OWNED="$OWNED focus_removal_587_compare.rs interest_reported_error_tests.rs focus_reentrant_mutation_compare.rs"
# 906847c4: source-reviewed focus callback continuation and target-scoped child-list records.
OWNED="$OWNED mutation_child_lists.rs focus_mutation_continuation_compare.rs"

# 0.8.8 Element.checkVisibility implementation, source-hashed Chrome 158 control and regressions (#589).
# These files are newly authored producer code, not copied from the original runner binding.
OWNED="$OWNED check_visibility.js check_visibility_chrome158.json check_visibility_probe.js check_visibility_tests.rs"

# 1bfc7985 (#593): producer-owned frozen document-base lifecycle implementation.
OWNED="$OWNED document_base.rs"
# 0.8.9 crate-owned additions (surf-routed input/editing features, #599 trusted-html
# parser options, and their Chrome 158 controls) — authored here, never in the move.
OWNED="$OWNED canvas_draw_element_chrome158.json canvas_draw_element_probe.js canvas_draw_element_tests.rs"
OWNED="$OWNED drag_event_chrome158.json drag_event_probe.js drag_event_tests.rs drag_operation.rs drag_operation_tests.rs drag_store.rs"
OWNED="$OWNED editing_control_chrome158.json editing_control_steps.json editing_selection_chrome158.json editing_selection_steps.json"
OWNED="$OWNED focus_sequential_chrome158.json focus_sequential_steps.json"
OWNED="$OWNED html_install.js install_element_chrome158.json install_element_probe.js install_element_tests.rs"
OWNED="$OWNED keyboard_delete_tests.rs listener_accessor_tests.rs"
OWNED="$OWNED mouse_coordinates_chrome158.json mouse_coordinates_probe.js mouse_coordinates_tests.rs mouse_geometry_chrome158.json mouse_geometry_probe.js mouse_geometry_seam_chrome158.json mouse_geometry_seam_probe.js mouse_geometry_seam_tests.rs"
OWNED="$OWNED trusted_html_parser_options_cases.json trusted_html_parser_options_chrome158.json trusted_html_parser_options_probe.js"
OWNED="$OWNED vertical_caret_chrome158.json vertical_caret_steps.json vertical_caret_tests.rs"
# 0.8.10 gap/misc crate-owned additions (VisualViewport stub, HTMLModElement + HTMLFrameElement /
# HTMLFrameSetElement mappings, and their Chrome 158 control) — authored here, never in the move.
OWNED="$OWNED visual_viewport.js misc_surface_probe.js misc_surface_chrome158.json misc_surface_tests.rs screen.js screen_probe.js screen_chrome158.json screen_tests.rs screen_realms_probe.js screen_realms_chrome158.json"
# 0.8.10 browser-env gap modules + the Chrome-158 surface add-on (miaskiewicz/turbo-dom#618) —
# authored in this repo, never part of the move. Each ships its module source, a committed probe,
# a real-Chrome-158 control, and a Rust test; the 158 key-order overlay control rides alongside.
OWNED="$OWNED dom_traversal.js dom_traversal.rs dom_traversal_probe.js dom_traversal_chrome158.json dom_traversal_deep_probe.js dom_traversal_deep_chrome158.json parentless_html_probe.js parentless_html_chrome158.json release_branch_probe.js release_branch_chrome158.json release_host_contract_tests.rs browser_env_unit_hooks.js chrome158_surface_unit_hooks.js dom_traversal_tests.rs dom_traversal_native_tests.rs"
OWNED="$OWNED observers.js observers_probe.js observers_chrome158.json observers_tests.rs"
OWNED="$OWNED platform_globals.js platform_globals_probe.js platform_globals_chrome158.json platform_globals_tests.rs"
OWNED="$OWNED svg_interfaces_probe.js svg_interfaces_chrome158.json svg_interfaces_tests.rs"
OWNED="$OWNED canvas_objects_probe.js canvas_objects_chrome158.json canvas_objects_tests.rs"
OWNED="$OWNED css_atrules_probe.js css_atrules_chrome158.json css_atrules_tests.rs"
OWNED="$OWNED chrome158_surface.js chrome158_surface.rs chrome158_surface_probe.js chrome158_surface_chrome158.json chrome158_surface_tests.rs key_order_chrome158.json"
OWNED="$OWNED fragment_stream.rs parity_backfill_probe.js parity_backfill_chrome158.json"
OWNED="$OWNED svg_geometry_tests.rs svg_geometry.rs svg_geometry.js svg_geometry_probe.js svg_geometry_chrome158.json svg_ctm_probe.js svg_ctm_chrome158.json branch_coverage.rs window_release_probe.js window_release_chrome158.json"
OWNED="$OWNED svg_lengths.js svg_length_tests.rs svg_length_probe.js svg_length_chrome158.json svg_length_edges_probe.js svg_length_edges_chrome158.json svg_length_extra_probe.js svg_length_extra_chrome158.json svg_length_realms_probe.js svg_length_realms_chrome158.json svg_length_grammar_probe.js svg_length_grammar_chrome158.json svg_length_relative_probe.js svg_length_relative_chrome158.json svg_length_display_probe.js svg_length_display_chrome158.json svg_length_zero_basis_probe.js svg_length_zero_basis_chrome158.json svg_length_use_image_probe.js svg_length_use_image_chrome158.json svg_length_relative_poison_probe.js svg_length_relative_poison_chrome158.json"
OWNED="$OWNED svg_matrix.js svg_matrix_tests.rs svg_matrix_core_probe.js svg_matrix_core_chrome158.json svg_matrix_edges_probe.js svg_matrix_edges_chrome158.json svg_matrix_numeric_probe.js svg_matrix_numeric_chrome158.json svg_matrix_realms_probe.js svg_matrix_realms_chrome158.json svg_matrix_poison_probe.js svg_matrix_poison_chrome158.json"
OWNED="$OWNED css_noop_mutations_probe.js css_noop_mutations_chrome158.json css_value_equality_tests.rs"
OWNED="$OWNED cssom_view_fallback.js layout_fallback_probe.js layout_fallback_chrome158.json"
OWNED="$OWNED fragment_projection.rs fragment_projection_tests.rs html_tables.js key_order_chrome158_probe.js fast_read_lifecycle.rs"
OWNED="$OWNED key_order_deep_chrome158.json key_order_deep_chrome158_probe.js"

# 0.8.11 crate-authored event and CSSOM controls (#648 and setter forwarding).
# Added here after the original turbo-test move: d43c2b8f, f17b1262,
# d899b7a5 and b27f2715, respectively.
OWNED="$OWNED clipboard_event_chrome158.json clipboard_event_probe.js legacy_event_tests.rs"
OWNED="$OWNED composition_dictionary_chrome158.json composition_dictionary_probe.js composition_event_chrome158_v2.json composition_event_probe.js"
OWNED="$OWNED atrule_forwarding_chrome158.json atrule_forwarding_probe.js css_style_forwarding_shadow_chrome158.json css_style_forwarding_shadow_probe.js image_data_own_property_chrome158.json image_data_own_property_probe.js image_data_realms_648_chrome158.json image_data_realms_648_probe.js image_data_float_realms_648_chrome158.json image_data_float_realms_648_probe.js"
# Crate-authored ImageData shape and specimen controls (#656); 68e9f619,
# 52825d16 and 69c62c5d.
OWNED="$OWNED image_data_constructor_chrome158.json image_data_constructor_probe.js image_data_getter_chrome158.json image_data_getter_probe.js image_data_specimen_chrome158.json image_data_specimen_probe.js"
# Crate-authored SVG CSS path and pathLength controls (#650); 89db40c0, c733fffc.
OWNED="$OWNED svg_css_path_chrome158_v3.json svg_css_path_probe.js svg_path_length_chrome158.json svg_path_length_probe.js"
# Release-authored constructor conversion controls (#648); absent from the pinned runner tree
# (a32c11d7, b48eb96b, 2c564ae5, 57869761).
OWNED="$OWNED clipboard_dictionary_chrome158.json clipboard_dictionary_probe.js composition_number_chrome158.json composition_number_probe.js"
OWNED="$OWNED event_constructor_chrome158.json event_constructor_probe.js message_dictionary_chrome158.json message_dictionary_probe.js"
# Release-authored frame and event controls, absent from the pinned runner tree
# (acc2939b, 94223d64, 1da193c2, b78110ce).
OWNED="$OWNED frame_removal.rs input_capabilities_chrome158.json input_capabilities_probe.js"
OWNED="$OWNED top_layer_order_chrome158.json top_layer_order_probe.js ui_capabilities_chrome158.json ui_capabilities_probe.js"
# Release-authored SVG geometry controls (#650), added after the original move
# (3b47dfdc, 82d16c34, 34ea4915, 3be3e963, f9e7ccb7, a4148208,
# 1d2f64a5, 21f3df02, f3ebba23, 78e9ac28, 9d0b290d, 74f623f6, 572ed72a).
# Crate-authored cubic traversal control (79653ce6).
OWNED="$OWNED canvas_capture_chrome158.json canvas_capture_probe.js canvas_pattern_brands_chrome158.json canvas_pattern_brands_probe.js canvas_source_rects_chrome158.json canvas_source_rects_probe.js canvas_video_source_chrome158.json canvas_video_source_probe.js image_bitmap.js image_bitmap_probe.js image_bitmap_chrome158.json image_bitmap_resize_probe.js image_bitmap_resize_chrome158.json image_bitmap_alpha_probe.js image_bitmap_alpha_chrome158.json offscreen_canvas.js offscreen_canvas_probe.js offscreen_canvas_chrome158.json offscreen_canvas_readback_probe.js offscreen_canvas_readback_chrome158.json video_frame.js video_frame_probe.js video_frame_chrome158.json video_frame_offscreen_probe.js video_frame_offscreen_chrome158.json video_frame_alpha_probe.js video_frame_alpha_chrome158.json"
OWNED="$OWNED counter_descriptor_whitespace_chrome158.json counter_descriptor_whitespace_probe.js"
OWNED="$OWNED cdata_split_chrome158.json cdata_split_probe.js"
OWNED="$OWNED xml_attribute_lookup_chrome158.json xml_attribute_lookup_probe.js"
OWNED="$OWNED xml_toggle_chrome158.json xml_toggle_probe.js"
OWNED="$OWNED svg_cubic_length_chrome158.json svg_cubic_length_probe.js"
OWNED="$OWNED svg_css_path_chrome158_v4.json svg_dash_units_chrome158.json svg_dash_units_chrome158_v2.json svg_dash_units_probe.js"
OWNED="$OWNED svg_group_bbox_chrome158.json svg_group_bbox_probe.js svg_group_paths_chrome158.json svg_group_paths_probe.js"
OWNED="$OWNED svg_group_shapes_chrome158.json svg_group_shapes_probe.js svg_group_transforms_chrome158.json svg_group_transforms_probe.js"
OWNED="$OWNED message_channel.js message_channel.rs svg_arc_bbox_chrome158.json svg_arc_bbox_probe.js svg_arc_curve_chrome158.json svg_arc_curve_probe.js"
OWNED="$OWNED svg_curve_bbox_chrome158.json svg_curve_bbox_probe.js svg_multicontour_bbox_chrome158.json svg_multicontour_bbox_probe.js"
OWNED="$OWNED svg_group_affine_shapes_chrome158.json svg_group_affine_shapes_probe.js svg_group_affine_translated_chrome158.json svg_group_affine_translated_probe.js"
OWNED="$OWNED svg_group_affine_monomial_chrome158.json svg_group_affine_monomial_probe.js"
OWNED="$OWNED svg_group_affine_chain_chrome158.json svg_group_affine_chain_probe.js"
OWNED="$OWNED svg_group_affine_branch_chrome158.json svg_group_affine_branch_probe.js"
OWNED="$OWNED svg_group_singular_chrome158.json svg_group_singular_probe.js"
OWNED="$OWNED svg_group_fractional_chrome158.json svg_group_fractional_probe.js svg_group_dyadic_chrome158.json svg_group_dyadic_probe.js"
OWNED="$OWNED svg_group_dyadic_parent_chrome158.json svg_group_dyadic_parent_probe.js"
OWNED="$OWNED svg_oval_measure_chrome158.json svg_oval_measure_probe.js"
OWNED="$OWNED svg_rounded_measure_chrome158.json svg_rounded_measure_probe.js"
OWNED="$OWNED svg_oval_decimal_chrome158.json svg_oval_decimal_probe.js"
OWNED="$OWNED canvas_capture_chrome158.json canvas_capture_probe.js canvas_pattern_brands_chrome158.json canvas_pattern_brands_probe.js canvas_source_rects_chrome158.json canvas_source_rects_probe.js canvas_video_source_chrome158.json canvas_video_source_probe.js image_bitmap.js image_bitmap_probe.js image_bitmap_chrome158.json image_bitmap_resize_probe.js image_bitmap_resize_chrome158.json image_bitmap_alpha_probe.js image_bitmap_alpha_chrome158.json offscreen_canvas.js offscreen_canvas_probe.js offscreen_canvas_chrome158.json offscreen_canvas_readback_probe.js offscreen_canvas_readback_chrome158.json video_frame.js video_frame_probe.js video_frame_chrome158.json video_frame_offscreen_probe.js video_frame_offscreen_chrome158.json video_frame_alpha_probe.js video_frame_alpha_chrome158.json"
OWNED="$OWNED svg_host_viewport_chrome158.json svg_host_viewport_chrome158_v2.json svg_host_viewport_chrome158_v3.json svg_host_viewport_chrome158_v4.json svg_host_viewport_probe.js"
OWNED="$OWNED svg_invalid_viewbox_chrome158.json svg_invalid_viewbox_chrome158_v2.json svg_invalid_viewbox_chrome158_v3.json svg_invalid_viewbox_probe.js"
OWNED="$OWNED svg_length_cy_chrome158.json svg_length_cy_probe.js svg_length_paint_chrome158.json svg_length_paint_probe.js"

# Crate-authored checkable activation controls, pinned to Chrome 158.
OWNED="$OWNED checkable_activation_tests.rs checkable-adoption-chrome.json checkable-adoption-probe.js checkable-cancel-adoption-chrome.json checkable-cancel-adoption-probe.js"
OWNED="$OWNED checkable-morphed-cancel-probe.js checkable-morphed-cancel-chrome.json"
OWNED="$OWNED checkable-input-adoption-chrome.json checkable-input-adoption-probe.js checkable-radio-peer-cancel-chrome.json checkable-radio-peer-cancel-probe.js"
OWNED="$OWNED checkable-reentry-chrome.json checkable-reentry-probe.js checkable-transition-chrome.json checkable-transition-probe.js"
OWNED="$OWNED detached-checkable-chrome.json detached-checkable-probe.js detached-checkable-edges-chrome.json detached-checkable-edges-probe.js"

# Bounded paused SVG animation sampling and its Chrome control (#650).
OWNED="$OWNED svg_smil.js svg_smil_seek_probe.js svg_smil_seek_chrome158.json svg_smil_realms_probe.js svg_smil_realms_chrome158.json svg_smil_lifecycle_probe.js svg_smil_lifecycle_chrome158.json svg_smil_live_probe.js svg_smil_live_chrome158.json svg_smil_repeat_probe.js svg_smil_repeat_chrome158.json"
# Crate-authored decoder implementation and controls (#659); 7ac01e80, 8cdaf07f.
OWNED="$OWNED message_ports_dictionary_probe.js message_ports_dictionary_chrome158.json"
OWNED="$OWNED message_extra_dictionary_probe.js message_extra_dictionary_chrome158.json"
OWNED="$OWNED text_codecs.rs text_decoder_659_chrome158.json text_decoder_659_probe.js text_decoder_host_capture.js"

# Crate-authored host integrations, regression tests and Chrome controls.
OWNED="$OWNED blob_file_host.js blob_file_host.rs form_data_host.js form_data_host.rs form_data_host_tests.rs"
OWNED="$OWNED frame_identity.rs iframe_identity_tests.rs observable.js observable_calls.rs observable_tests.rs pi_attributes.js pi_attributes.rs"
OWNED="$OWNED checkable_activation_tests.rs checkable-adoption-chrome.json checkable-adoption-probe.js checkable-cancel-adoption-chrome.json checkable-cancel-adoption-probe.js"
OWNED="$OWNED checkable-input-adoption-chrome.json checkable-input-adoption-probe.js checkable-radio-peer-cancel-chrome.json checkable-radio-peer-cancel-probe.js"
OWNED="$OWNED checkable-reentry-chrome.json checkable-reentry-probe.js checkable-transition-chrome.json checkable-transition-probe.js"
OWNED="$OWNED detached-checkable-chrome.json detached-checkable-probe.js detached-checkable-edges-chrome.json detached-checkable-edges-probe.js"
OWNED="$OWNED counter_deep_math_chrome158.json counter_deep_math_probe.js counter_nonfinite_chrome158.json counter_nonfinite_probe.js"
OWNED="$OWNED create_attribute_case_chrome158.json create_attribute_case_probe.js select_move_chrome158.json select_move_probe.js"
OWNED="$OWNED text_setter_nullish_chrome158.json text_setter_nullish_probe.js treewalker_filter_values_chrome158.json treewalker_filter_values_probe.js"

# Crate-authored Chrome probes and File host frame controls.
OWNED="$OWNED attr_prefix_chrome_probe.js create_document_undefined_chrome158.json create_document_undefined_probe.js dom_error_probe.js file_host_frame_chrome158.json file_host_frame_probe.js svg_selector_case_probe.js"

repo_root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
turbo_test=${TURBO_TEST_REPO:-$repo_root/../turbo-test}
if [ "${1:-}" = "--turbo-test" ]; then
  turbo_test=$2
  shift 2
fi
mode=${1:-current}
rev=${2:-}

# 0.8.11 crate-owned native host, PNG, and conformance source closures.
OWNED="$OWNED canvas_guard_tests.rs event_host_contract_tests.rs touch_device.rs touch_device_tests.rs touch_device_probe.js touch_device_chrome158.json touch_gate_probe.js touch_gate_chrome158.json touch_modal_chrome158.json"
OWNED="$OWNED image_png.rs image_png.js image_png_probe.js image_png_chrome158.json image_png_gray_probe.js image_png_gray_chrome158.json image_png_palette_probe.js image_png_palette_chrome158.json image_png_rgb_key_probe.js image_png_rgb_key_chrome158.json image_png_alpha_probe.js image_png_alpha_chrome158.json image_png_16_probe.js image_png_16_chrome158.json image_png_interlace_probe.js image_png_interlace_chrome158.json image_png_insertion_probe.js image_png_insertion_chrome158.json image_source_lifecycle_probe.js image_source_lifecycle_chrome158.json"
OWNED="$OWNED platform_clone_probe.js platform_clone_chrome158.json worker_platform_probe.js worker_platform_chrome158.json text_decoder_fatal_probe.js text_decoder_fatal_chrome158.json performance_replaceable_chrome158.json storage_event_capture_chrome158.json fragment_target.rs focus_selector.rs"
OWNED="$OWNED cssom_parser_boundary_tests.rs css_policy_boundary_tests.rs frame_conformance_tests.rs frame_lifecycle_coverage_tests.rs conformance_tests.rs incoming_node_contract_tests.rs browser_public_paths_tests.rs event_listener_boundary_tests.rs"

OWNED="$OWNED browser_env/svg_geometry_mac_arm64.rs browser_env/svg_geometry_unsupported.rs"

# v0.8.12 new crate files + 0812 probes
OWNED="$OWNED counter_math_guards_0812_probe.js css_string_capture_0812_probe.js fixed_static_origin_wpt_tests.rs frame_census_host.rs image_bitmap_transfer.rs image_bitmap_transfer_chrome158.json image_gif_anim.rs image_network_host.rs image_srcset.rs image_webp_anim.rs input_adoption_0812_probe.js iso2022_fatal_recovery_probe.js pi_large_utf16_0812_probe.js pi_large_utf16_edges_0812_probe.js pi_order_large_0812_probe.js range_serialization_0812_probe.js scripting_parse_tests.rs selection_boundaries_0812_probe.js text_decoder_input_0812_probe.js text_decoder_recovery_0812_probe.js token_contains.rs token_contains_0812_probe.js token_contains_tests.rs tokenlist_index_0812_probe.js tokenlist_prototype_0812_probe.js window_named_frame_0812_probe.js window_named_frame_adoption_0812_probe.js window_named_frame_detail_0812_probe.js window_named_frame_order_0812_probe.js xml_entity_limits_0812_probe.js"
OWNED="$OWNED blob_registry_host.rs counter_math.rs counter_math_0812_probe.js counter_math_0812_tests.rs counter_math_context_0812_probe.js counter_math_descriptor_0812_probe.js counter_math_fonts_0812_probe.js"

work=$(mktemp -d "${TMPDIR:-/tmp}/verify-copied.XXXXXX")
trap 'rm -rf "$work"' EXIT INT TERM

if [ "${TURBO_TEST_FETCH:-0}" = 1 ]; then
  turbo_test=$work/turbo-test.git
  git init -q --bare "$turbo_test"
  git -C "$turbo_test" fetch -q --depth 1 https://github.com/miaskiewicz/turbo-test "$SOURCE_SHA"
fi
git -C "$turbo_test" cat-file -e "$SOURCE_SHA^{commit}" 2>/dev/null || {
  echo "turbo-test commit $SOURCE_SHA not found in $turbo_test" >&2
  echo "(pass --turbo-test DIR, set TURBO_TEST_REPO, or TURBO_TEST_FETCH=1)" >&2
  exit 2
}

# 1. Re-derive the moved file set from the source commit.
mkdir -p "$work/source"
git -C "$turbo_test" archive "$SOURCE_SHA" src | tar -x -C "$work/source"
for path in $EXCLUDES; do
  rm -rf "$work/source/src/$path"
done
(cd "$work/source/src" && find . -type f | sed 's|^\./||' | LC_ALL=C sort) >"$work/moved.list"
echo "source: miaskiewicz/turbo-test@$SOURCE_SHA, $(wc -l <"$work/moved.list" | tr -d ' ') moved files"

extract_rev() { # $1 = rev, $2 = destination
  mkdir -p "$2"
  git -C "$repo_root" archive "$1" "$CRATE_SRC" | tar -x -C "$2"
}

case $mode in
verbatim)
  if [ -z "$rev" ]; then
    rev=$(git -C "$repo_root" log --format=%H --grep='from miaskiewicz/turbo-test@cb5c64e' -- "$CRATE_SRC" | tail -n 1)
    [ -n "$rev" ] || { echo "no verbatim-copy commit found; pass REV" >&2; exit 2; }
  fi
  extract_rev "$rev" "$work/rev"
  if diff -r "$work/source/src" "$work/rev/$CRATE_SRC" >"$work/diff.txt"; then
    echo "OK: $CRATE_SRC at $(git -C "$repo_root" rev-parse --short "$rev") is a byte-for-byte copy"
  else
    cat "$work/diff.txt"
    echo "FAIL: $CRATE_SRC at $rev differs from the source" >&2
    exit 1
  fi
  ;;
current)
  rev=${rev:-HEAD}
  extract_rev "$rev" "$work/rev"
  derived=$work/source/src
  sh "$repo_root/scripts/browser-env-rewrite.sh" "$derived"
  # rustfmt follows `mod` declarations, so the crate-owned modules must be present;
  # they are excluded from the comparison below.
  for path in $OWNED; do
    if [ -f "$work/rev/$CRATE_SRC/$path" ] && [ "$path" != lib.rs ]; then
      mkdir -p "$(dirname "$derived/$path")"
      cp "$work/rev/$CRATE_SRC/$path" "$derived/$path"
    fi
  done
  rustfmt "+${RUSTFMT_TOOLCHAIN:-1.98.0}" --edition 2021 "$derived/browser_env.rs"
  status=0
  semantic=0
  while IFS= read -r path; do
    target=$work/rev/$CRATE_SRC/$path
    if [ ! -f "$target" ]; then
      echo "FAIL: moved file missing: $path" >&2
      status=1
    elif ! cmp -s "$derived/$path" "$target"; then
      if printf '%s\n' "$SEMANTIC_EDITS" | grep -q "^$path:"; then
        semantic=$((semantic + 1))
        echo "== semantic edit (allow-listed): $path"
        diff -u "$derived/$path" "$target" | sed "s|$work/[a-z]*/||" || true
      else
        echo "FAIL: $path differs from rustfmt(rewrite(source)) and is not in SEMANTIC_EDITS" >&2
        diff -u "$derived/$path" "$target" | head -n 40 >&2 || true
        status=1
      fi
    fi
  done <"$work/moved.list"
  (cd "$work/rev/$CRATE_SRC" && find . -type f | sed 's|^\./||' | LC_ALL=C sort) >"$work/rev.list"
  for path in $(LC_ALL=C comm -13 "$work/moved.list" "$work/rev.list"); do
    case " $OWNED " in
    *" $path "*) ;;
    *)
      echo "FAIL: $path is neither moved nor listed in OWNED" >&2
      status=1
      ;;
    esac
  done
  if [ "$status" = 0 ]; then
    echo "OK: $(wc -l <"$work/moved.list" | tr -d ' ') moved files = rustfmt(rewrite(source)) except $semantic allow-listed semantic edit(s)"
  fi
  exit "$status"
  ;;
*)
  echo "unknown mode: $mode (verbatim|current)" >&2
  exit 2
  ;;
esac
