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

## Vertical path (added on owner feedback)

- Verified by reading the code, not by running a vertical test: `cross_from_local` already carries both axes. It
  finds the display by `abs.0` and `abs.1`, forms `wanted` from `abs.0 + dx` and `abs.1 + dy`, and `edges::step`,
  `edges::exit` (Top/Bottom branches) and `edges::edges` (Bottom/Top adjacency) handle vertical. `move_remote` does the
  same with `r.at.1 + dy * speed.1`. So a stale `abs.1` after a return, or a huge `dy`, has exactly the exposure of
  `abs.0`/`dx`. No horizontal-only assumption exists in `edges.rs`; `exit()` tests the horizontal sides first, so a
  diagonal exit beyond both axes reports Left/Right (existing behavior, unchanged; the cap makes it rarer).
- Not yet shown on hardware or in a test: the repro file `skip_repro_tests.rs` is horizontal only (Alpha|Beta|Gamma, helpers
  `push_left/push_right` use abs.y 540). The test harness has no stacked-desk helper; `Method::LayoutSet`
  (precedent in `crossing/fullscreen_tests.rs:40`) can place displays top|middle|bottom, and `testing.rs` needs a
  `push_up`/`push_down` pair.

## Decisions

### D1 - After a return, dead-reckon from the landing point until `abs` is proven fresh (both axes)
- Decision: `return_local` records `Landed { at, reckoned, since }` with `at`, `reckoned` as 2-D points `(x, y)`.
  While `Landed` is set, `cross_from_local` ignores event `abs` on BOTH axes and uses `reckoned`
  (landing plus summed `dx` and summed `dy` of events since). `Landed` is cleared when an event's `abs` matches
  `reckoned` on both axes, that is `|abs.x - reckoned.x| <= 3` AND `|abs.y - reckoned.y| <= 3` (3 px, the macOS echo
  RADIUS; an event fresh on one axis only is still treated as stale), or after 250 ms, whichever first. Genuine
  position correction after that is trusted as today (edge case 5).
- Rationale: fixes the cause where the data lives (core), not per platform (Principle V); no new platform API;
  independent of where, or on which axis, the stale position was.
- Rejected: dropping events for a fixed window (loses real motion); per-platform timestamp filtering (three
  backends, hardware needed); requiring `abs` near the landing (rejects legit fast motion).
- `self.pointer` is set from `reckoned` during the window so other users of `pointer` see the landing.

### D2 - Cap one event's delta per axis to half the source display's extent on that axis
- Decision: before computing `wanted` in `cross_from_local` and `move_remote`, cap each axis separately:
  `|dx| <= width/2` and `|dy| <= height/2` of the current display (`Rect.w`, `Rect.h` in desk mm for
  `move_remote`; local logical px for `cross_from_local`, converted with the display's logical size). Capping is per
  axis, so a mixed move keeps its direction only approximately (an axis within its cap is untouched); this is acceptable
  because the cap only bites on implausible deltas. A pointer starting inside a display cannot exit the far
  side (right or bottom, or left or top) in one event unless it began beyond the midpoint on that axis; from the landing
  edge at least two events are needed.
- Rationale: simplest bound that satisfies FR-003 and keeps FR-004/FR-005: normal hardware deltas are far below half a
  display; sweeps are many events.
- Rejected: capping at the remaining distance (same result with more branches); forbidding a crossing in the same event
  as an arrival (does not stop dx=5000 on the second event).
- The 1/2 fraction is fixed unless a test shows otherwise. The cap is intentionally global: it applies to two-computer layouts too (see plan Risks).

### D3 - Logging (Story 2)
- New event `crossing.decided` (info): written for every cross (left, right, top or bottom), and for a no-cross only when
  it is a near-miss: the first decision after a return, or `abs` or movement reached the edge threshold on ANY side
  (left, right, top, bottom) but was rejected (discarded as stale or capped). Fields: `outcome`
  (crossed/held/held_stale/held_capped; `held` = first decision after a return, nothing rejected), `side` (left/right/top/bottom: the side exited or approached), `x`, `y`
  (position used), `dx`, `dy` (movement used on both axes, after capping), `after_return` (bool),
  `since_return_ms?`. Routine in-bounds motion never logs.
- `pointer.shown` with reason `returned` gains optional `x`, `y` (landing position). Additive; schema in
  `crates/mouser-proto/schemas/log-events.schema.json` and `specs/002-mouser-v2/contracts/log-events.md` updated
  (`additionalProperties: false`, so the schema must change or the tests reject it).
- Log volume: bounded by crossings plus one near-miss per return; no per-motion lines (FR-008, Story 2 sc.3).
- Typed constructors in `logging/events.rs` as for every other event; positions and movement rounded to integers.
