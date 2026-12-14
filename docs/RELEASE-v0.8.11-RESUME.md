# v0.8.11 pause and restart

> Historical pause handoff. The status, counts, and instructions below describe
> an earlier point in this release and are not the current work list. See the
> [release notes and checklist](RELEASE-v0.8.11.md) for current scope. Local
> worktree paths are retained as references to saved work.

Release work is incomplete. Do not open a PR or start remote CI. The release checklist is in `RELEASE-v0.8.11.md`. Finish turbo-dom work first; consumer validation follows the release candidate, with turbo-surf in a later child chat. Preserve existing consumer work.

## First actions

- Confirm local worktrees and the release branch before changing anything. Worktrees below contain uncommitted and untracked work: do not clean, reset, or merge them without review.
- Hold `dom/events/Event-initEvent.html` on npm and browser-env and reject old reports: both hosts can pass two async subtests when their listener never fires. See `/Users/grzegorz/.codex/worktrees/issue-648-events/turbo-dom/INITEVENT-AUDIT-HANDOFF.local.md`. Continue the host audit, including listener-only assertions across routed fixtures.
- Latest fast planner: 397 common reviewed/routed variants, 110 provisional; this is not a pass count. Last full resource preflight was 355 at commit `11757b9e`. Build the same roughly 450 shared variants for npm, browser-env and pinned Chrome; audit adapters, run fresh source-identified builds and compare results. The WPT lead's detailed note is `/Users/grzegorz/.codex/worktrees/dom-conformance/turbo-dom/DOM-WPT-HANDOFF.md`.
- Issues #661, #656 and #640 remain open. #648, #662, #665, #664, #663, #660, #658 and #659 were closed after fixes. #650 was closed as superseded; its remaining SVG work is deferred to #667 for v0.9.0. Per user instruction, finish #661 in turbo-dom and leave Surf validation to the linked Surf issue.
- For #661, keep general flex/grid and auto-height content in v0.8.11. Vertical writing, 3D and mixed transforms are deferred to #668 for v0.9.0.

## Saved worktrees

- XML conditional-branch evidence: `/Users/grzegorz/.codex/worktrees/wpt-npm-xml/turbo-dom/WIP-XML-CONDITIONAL-PROOF.md`. Dirty WIP; one mock test still fails. Hold old evidence before restoring routes.
- srcElement guard: `/Users/grzegorz/.codex/worktrees/wpt-insert-adjacent/turbo-dom`, branch `codex/wpt-src-element-assertion-guard`. Uncommitted WIP; rerun combined host tests and obtain review.
- SVG live clock: `/Users/grzegorz/.codex/worktrees/issue-650-smil/turbo-dom/SMIL-LIVE-WIP.md`. Uncommitted, incomplete and not reviewed; static frame scheduling and lifecycle need care.
- SVG arc bounds research: `/Users/grzegorz/.codex/worktrees/issue-650/turbo-dom/SVG_ARC_BBOX_HANDOFF.md`. Prototype and controls saved in that worktree; not safe to ship.
- Curved clips: `/Users/grzegorz/.codex/worktrees/issue-640-css-clip/turbo-dom/STATUS-640-CURVE-WIP.md`. Dirty prototype; hit quantization differs from Chrome. Do not merge.
- Counter CSS: `/Users/grzegorz/.codex/worktrees/message-channel-native/turbo-dom`, branch `codex/issue-656-counter-csstext`, WIP commit `18a07187`. Name setter validation and escaping still need fixes, tests and review. Two untracked SDK symlinks remain.
- Standalone transform hint: `/Users/grzegorz/.codex/worktrees/issue-662-ordered-css/turbo-dom/.codex-issue-661-wip.md`. Dirty WIP; certified style ancestry and reparenting need validation before merge.

The pinned Chrome is 158.0.8127.88; the previous local copy and SDK were under `/private/tmp` and may need to be restored after reboot. Use the existing patched V8 SDK, not a new V8 fork. Keep unproven host results provisional or unsupported; record Chrome evidence and document any intentional Chrome-over-standard behavior. Finish Rust DOM gaps, then practical npm gaps and file deferred npm work for v0.9.0.
