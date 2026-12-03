# Implementation Plan: Fix the Center-Skip Pointer Jump

**Branch**: `004-fix-center-skip` | **Date**: 2026-12-03 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `/specs/004-fix-center-skip/spec.md`

## Summary

Hypotheses checked first (details in [research.md](research.md)): the primary hypothesis (stale `abs` trusted after a
return) is confirmed in core: the restored repro fails exactly as predicted, and the code path
(`controller.rs:46`, `cross_from_local`) has no link between `abs` and the return warp. Caveat: the real parked
position on hardware is not established, so the fix is independent of it. The secondary hypothesis (one huge delta
leaves a whole display) is confirmed by the characterization test and `edges::step`. The vertical path has the same
exposure (verified by reading `cross_from_local`, `move_remote`, `edges.rs`; no vertical test run yet), so the fix and
tests cover horizontal and vertical.

Fix, core only, no platform or wire changes:
1. After `return_local`, dead-reckon from the landing point on both axes and ignore event `abs` until it matches on both axes (D1).
2. Cap each event's delta per axis: `dx` by display width, `dy` by display height, at half each (D2).
3. Add `crossing.decided` and landing `x`,`y` on `pointer.shown` for diagnosis (D3).
4. Update the one test that treats a one-step whole-display crossing as correct (FR-009).

## Technical Context

**Language/Version**: Rust (workspace edition as in repo)

**Primary Dependencies**: none new

**Storage**: N/A (JSON Lines log, existing rotation)

**Testing**: `cargo test -p mouser-core` with `VirtualPlatform` (`crossing/skip_repro_tests.rs`, `state_tests.rs`, `events_tests.rs`)

**Target Platform**: macOS, Windows, Linux (core is platform-neutral; fix is in `mouser-core`)

**Project Type**: desktop app, Rust workspace

**Performance Goals**: no added per-event allocation; reckoning is O(1) per motion event

**Constraints**: two-computer and non-fast movement unchanged (FR-005); no new settings or UI; log volume bounded

**Scale/Scope**: about 5 source files touched, scope frozen to this bug

## Constitution Check

- I Reliability First: reliability fix with a regression test that reproduces the failure (VI). Pass.
- II UI: no UI change. Pass.
- III LAN: no network or wire change. Pass.
- IV Agent-friendly: logs stay JSON Lines via the typed catalog; schema and contract updated. Pass.
- V Cross-platform parity: fix is in core, so all platforms get it; macOS hardware confirmation by owner afterward. Pass.
- VI Test the Seams: repro un-ignored, mirrored cases, log schema tests. Pass.
- VII Simplicity: one small state value and one pure function; no new settings. Complexity Tracking: none.

Re-check after design: unchanged, pass.

## Project Structure

### Documentation

```text
specs/004-fix-center-skip/
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/log-events-delta.md
└── tasks.md        # /speckit-tasks, not created here
```

### Source Code

```text
crates/mouser-core/src/
├── crossing/
│   ├── controller.rs          # Landed state set in return_local; reckoning + cap in cross_from_local, move_remote
│   ├── mod.rs                 # Crossing gains `landed`
│   ├── skip_repro_tests.rs    # un-ignore repro, mirror, characterization becomes assertion
│   └── state_tests.rs         # update dx 3000 whole-display test (FR-009, reason recorded)
├── layout/edges.rs            # cap_delta (+ unit tests in edges_tests.rs)
└── logging/events.rs, events_tests.rs   # crossing.decided, pointer.shown x/y
crates/mouser-proto/schemas/log-events.schema.json   # new event and optional fields
specs/002-mouser-v2/contracts/log-events.md          # catalog rows
docs/                                                # log catalog / crossing docs if they list events (Polish phase rule)
```

**Structure Decision**: single existing crate; no new modules beyond a small `landed` helper next to `pointer.rs` if
`controller.rs` size warrants it.

## Phases

- Phase 0: [research.md](research.md), done; both hypotheses resolved, no NEEDS CLARIFICATION left.
- Phase 1: [data-model.md](data-model.md), [contracts/log-events-delta.md](contracts/log-events-delta.md), [quickstart.md](quickstart.md), done.

## Test plan (maps to spec)

Each horizontal test has a vertical counterpart on a stacked desk Top|Middle|Bottom (placed with `Method::LayoutSet`,
precedent `crossing/fullscreen_tests.rs:40`; add `push_up`/`push_down` helpers in `testing.rs`). `skip_repro_tests.rs`
is horizontal only and gets a vertical sibling (`skip_repro_vertical_tests.rs` or a second section) rather than a rewrite.

- FR-001/002, SC-001: horizontal repro passes; vertical: after the middle returns from Top, `Motion{dy:1, abs:(960,1079)}`
  (stale near the bottom edge) must not hand control to Bottom; mirrored stale at the top edge and return from Bottom;
  stale left/right and stale top/bottom.
- Mixed: stale `abs` wrong on one axis only, with `dx` and `dy` both non-zero, still dead-reckons (match needs both axes
  within 3 px); an event fresh on x but stale on y does not clear the guard.
- Edge case "genuine correction": abs jump after 250 ms, or inconsistent after the guard cleared, is trusted.
- FR-003: `dx=5000` from the landing point stays on the middle; `dy=5000` likewise vertically; a mixed large
  `(dx, dy)` stays; the next event crosses. Also in `move_remote` (remote middle computer), both axes.
- FR-004, SC-005: many small steps and a few medium steps reach the far computer, left/right and up/down.
- FR-005/SC-004: all existing crossing tests pass; `state_tests` dx 3000 test updated (FR-009).
- FR-006/7/8, SC-003: log tests for `crossing.decided` (cross on each of the four sides, near-miss after a return, no
  line for routine motion) and `pointer.shown x/y`; schema validation.
- Unit tests for `cap_delta` per axis in `edges_tests.rs` (non-square display, width != height).

## Risks

- Dead-reckoning assumes `dx` is reliable after a return (macOS delta fields are; Windows/Linux backends pass raw
  deltas). If hardware shows legit motion rejected, the 250 ms bound limits the damage.
- Owner confirms SC-002 on hardware afterward; no hardware access during implementation.
- Cap scope (F2): the half-display cap is intentionally global and also applies to two-computer layouts. FR-005 means no change
  for normal motion; a single huge delta (larger than half a display) now needs two events to cross, even with two computers.
  A two-computer test records this behavior.
- `reckoned` is not clamped to the display and can drift beyond it inside the 250 ms window (F3). Clamp it to the display
  rect if that is simple; otherwise accept, since the window bounds the drift.
- The cap fraction 1/2 is fixed unless a test shows otherwise (F6).
- Pushing and the CI gate belong to the orchestrator, not a task; the local gate fails while Mouser.app runs. The owner
  confirms SC-002 on hardware afterward.
