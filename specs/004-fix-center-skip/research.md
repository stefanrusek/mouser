# Research: Fix the Center-Skip Pointer Jump

Evidence gathered 2026-12-03 on branch `004-fix-center-skip`. Method: read the code, restored repro test
`crates/mouser-core/src/crossing/skip_repro_tests.rs`, ran it
(`cargo test -p mouser-core skip_repro -- --include-ignored --nocapture`).

## H1 (primary): stale position after a return is trusted. CONFIRMED in core; trigger on hardware plausible, not proven

- `Crossing::local_input` (`crossing/controller.rs:46`) takes `abs` from every local `Motion` while the pointer
  is local and calls `cross_from_local(dx, dy, abs, now)`. That sets `self.pointer = abs` and decides the
  crossing from `abs + (dx, dy)`. Nothing ties `abs` to the last `return_local` warp.
- `return_local` (`controller.rs:203`) ungrabs and calls `capture.warp(x, y)` but records no landing state.
- macOS reports `abs` from `CGEvent::location()` (`mouser-platform-macos/src/capture.rs:120`). An event that
  was queued before the warp keeps its old location. The macOS echo filter (`echo.rs`) only drops events within
  3 px of the warp point, so a stale event at the parked location is not filtered.
- Repro `stale_parked_position_after_return_does_not_skip_the_center` FAILS as predicted: after Beta returns from
  Alpha, `Motion{dx:1, abs:(1919,540)}` makes Beta hand control to Gamma. Landing x was 49 (`to_local` clamp
  plus Alpha's exit), so the move is judged from 1919, not 49.
- Honest caveat: the test models the stale position at Beta's far (right) edge. Where the real parked
  position is (the spec says 163 left-to-right and 77 right-to-left cases, 250 of 252 right after
  `pointer.shown reason=returned`) is not established from code. The fix therefore must not depend on where the
  stale position is: any `abs` older than the warp is untrustworthy, wherever it is. The `many_small_steps...`
  control test passes, confirming honest `abs` (following the warp) behaves.

## H2 (secondary): one huge delta crosses a whole display. CONFIRMED

- `characterize_one_huge_dx_from_the_landing_point` prints `active is Gamma = true` for `dx=5000` from the landing
  point: `cross_from_local` and `move_remote` apply `wanted = pos + delta` unbounded, and `edges::step` finds the
  exit side and crosses to the neighbour. `edges::step` does at most one hop per event, so the pointer never
  skips two computers, but it does leave the middle display without being seen on it.
- The existing test treating this as correct: `crossing/state_tests.rs`
  `going_on_from_one_remote_computer_to_another_is_a_crossing_between_them` (dx 3000 across Beta's display). It
  must be updated under FR-009. `override_tests.rs` uses dx -5000 only to hit a blocked edge (stays on the same
  display); it must keep passing and probably needs no change.
- H2 alone does not explain the log (exits within 5 to 20 ms of arrival after a return are not fast sweeps), so H1
  is the main cause; H2 is a robustness gap the spec requires closing (FR-003).

## Decisions

### D1 - After a return, dead-reckon from the landing point until `abs` is proven fresh
- Decision: `return_local` records `Landed { at, since: Instant, reckoned }`. While `Landed` is set,
  `cross_from_local` ignores event `abs` and uses `reckoned` (landing plus summed `dx, dy` of events since),
  so a stale `abs` cannot matter. `Landed` is cleared when an event's `abs` is within a tolerance (3 px per axis,
  matching the macOS echo RADIUS) of `reckoned`, or after 250 ms, whichever first. Genuine position correction
  (OS repositioning) later than that is trusted as today (edge case 5).
- Rationale: fixes the cause where the data lives (core), not per platform (Principle V); needs no new
  platform API; independent of where the stale position was.
- Rejected: dropping events for a fixed window (loses real motion, swallows deliberate movement);
  per-platform timestamp filtering (three backends, hardware needed to validate); requiring `abs`
  to be near the landing (rejects legit fast motion).
- `self.pointer` is set from `reckoned` during the window so other users of `pointer` see the landing.

### D2 - Cap one event's delta to half the source display's extent on that axis
- Decision: before computing `wanted` in `cross_from_local` and `move_remote`, scale the delta so each axis
  magnitude is at most half of the current display's desk-space extent on that axis (`Rect.w/2`, `Rect.h/2`,
  in desk mm for `move_remote`; logical px for local, converted via `to_desk`). Applied to the delta only, so
  direction is kept. A pointer starting inside a display therefore cannot exit the far side in one event
  unless it began beyond the midpoint. For the landing case (start at the near edge) at least two events are needed.
- Rationale: simplest bound that satisfies FR-003 and keeps FR-004/FR-005: normal hardware deltas are far below
  half a display, so non-fast movement is unchanged; sweeps are many events.
- Rejected: capping at the remaining distance to the far edge (a pointer already near the edge would still
  cross in one event: fine, but a huge delta from the landing point would stop exactly at the edge and then
  cross on the next event, which is the same thing as D2 with extra branches); forbidding a crossing in the
  same event as an arrival (does not stop dx=5000 on the second event).
- Open point left to tasks: exact constant (1/2) may be tuned by the implementer, with the tests deciding.

### D3 - Logging (Story 2)
- New event `crossing.decided` (info): written for every cross, and for a no-cross only when it is a near-miss
  (first decision after a return, or `abs`/movement reached the edge threshold but was rejected, e.g. discarded
  as stale or capped). Fields: `outcome` (crossed/held_stale/held_capped), `x`, `y` (position used), `dx`, `dy`
  (movement used, after capping), `after_return` (bool), `since_return_ms?`. Routine in-bounds motion never logs.
- `pointer.shown` with reason `returned` gains optional `x`, `y` (landing position). Additive; schema in
  `crates/mouser-proto/schemas/log-events.schema.json` and `specs/002-mouser-v2/contracts/log-events.md`
  updated (`additionalProperties: false`, so the schema must change or the tests reject it).
- Log volume: bounded by crossings plus one near-miss per return; no per-motion lines (FR-008, Story 2 sc.3).
- Typed constructors in `logging/events.rs` as for every other event; positions rounded to integers in the log.
