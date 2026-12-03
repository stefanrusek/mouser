# Tasks: Fix the Center-Skip Pointer Jump

**Input**: `/specs/004-fix-center-skip/` (plan.md, spec.md, research.md, data-model.md, contracts/log-events-delta.md, quickstart.md)

**Tests**: Included. The plan's test plan and Constitution VI (Test the Seams) require a regression test that reproduces the failure, mirrored cases, vertical counterparts, and log schema tests.

**Organization**: By user story. US1 (P1) fixes the skip on both axes; US2 (P2) adds diagnostic logging.

## Format: `[ID] [P?] [Story] Description`

All paths are relative to the repo root `/Users/stefanrusek/Code/mouser`. Crate: `crates/mouser-core`. Run tests with `cargo test -p mouser-core <filter>`; the full local gate fails while Mouser.app runs, so use CI for the full gate (watch disk).

---

## Phase 1: Setup

- [X] T001 Confirm baseline: run `cargo test -p mouser-core crossing` and `cargo test -p mouser-core logging`, and `cargo test -p mouser-core skip_repro -- --include-ignored` to see the known failing repro `stale_parked_position_after_return_does_not_skip_the_center` in `crates/mouser-core/src/crossing/skip_repro_tests.rs`. Record nothing; this is only a baseline.

---

## Phase 2: Foundational (blocking)

**Purpose**: Pure helper and test harness pieces that both the fix and the tests need.

- [X] T002 [P] Add `pub fn cap_delta(extent: (f64, f64), delta: (f64, f64)) -> (f64, f64)` to `crates/mouser-core/src/layout/edges.rs`: `extent = (width, height)`; limit `dx` to `width/2` and `dy` to `height/2`, each axis independently, sign preserved. Pure, no allocation.
- [X] T003 [P] Unit tests for `cap_delta` in `crates/mouser-core/src/layout/edges_tests.rs`: use a non-square display (width != height); cover per-axis capping, negative deltas, an axis within its cap untouched, mixed `(dx, dy)` with only one axis over cap, zero delta.
- [X] T004 [P] Add `push_up` and `push_down` helpers to `crates/mouser-core/src/testing.rs`, mirroring `push_left`/`push_right` (vertical motion at a fixed `abs.x`, e.g. 960), and a helper that builds a stacked Top|Middle|Bottom desk via `Method::LayoutSet` (precedent: `crates/mouser-core/src/crossing/fullscreen_tests.rs:40`).

**Checkpoint**: `cap_delta` tests pass; helpers compile.

---

## Phase 3: User Story 1 - Pointer always lands on the middle computer first (P1)

**Goal**: After a return, a stale `abs` is never trusted; one huge delta never skips a whole display; both axes; deliberate sweeps still reach the far computer.

**Independent Test**: Replay a return followed by stale-`abs` motion (horizontal and vertical); the pointer stays on the middle computer. Then replay continued motion past the far edge; it reaches the far computer.

### Tests for US1 (write first; they fail before T010-T013)

- [X] T005 [US1] Un-ignore `stale_parked_position_after_return_does_not_skip_the_center` in `crates/mouser-core/src/crossing/skip_repro_tests.rs`; add its right-to-left mirror (stale near the left edge, return from Gamma). Convert `characterize_one_huge_dx_from_the_landing_point` into an assertion: `dx=5000` from the landing point stays on Beta, then a further event crosses to Gamma. Keep `many_small_steps...` and add a left-to-right and right-to-left medium-steps sweep (FR-004, SC-005).
- [X] T006 [P] [US1] Create `crates/mouser-core/src/crossing/skip_repro_vertical_tests.rs` (register it in `crates/mouser-core/src/crossing/mod.rs` under `#[cfg(test)]`) on a Top|Middle|Bottom desk using the T004 helpers: after the Middle returns from Top, `Motion{dy:1, abs:(960,1079)}` must not hand control to Bottom; the mirror (stale at the top edge, return from Bottom); stale on x only and stale on y only; `dy=5000` from the landing point stays on Middle then crosses on the next event; many small and a few medium steps reach Bottom and Top (up and down).
- [X] T007 [P] [US1] In `crates/mouser-core/src/crossing/skip_repro_vertical_tests.rs` (or `skip_repro_tests.rs` for the horizontal-capable ones) add the mixed-axis and guard-lifetime cases: stale `abs` wrong on one axis only with `dx` and `dy` both non-zero still dead-reckons; an event fresh on x but stale on y does not clear the guard (match needs both axes within 3 px); a mixed large `(dx, dy)` stays on the middle and the next event crosses; genuine correction (an `abs` jump after 250 ms, or inconsistent after the guard cleared) is trusted.
- [X] T008 [P] [US1] Add `move_remote` cases (remote middle computer): `dx=5000` and `dy=5000` and a mixed large `(dx, dy)` do not skip the middle remote display on either axis; further motion crosses. Put them in `crates/mouser-core/src/crossing/skip_repro_tests.rs` / `skip_repro_vertical_tests.rs` as appropriate.
- [X] T009 [US1] Update `going_on_from_one_remote_computer_to_another_is_a_crossing_between_them` in `crates/mouser-core/src/crossing/state_tests.rs` (dx 3000 across Beta's display) per FR-009: assert the pointer lands on Beta first and crosses to Gamma on continued movement; record the reason in a comment. Confirm `override_tests.rs` (dx -5000 hitting a blocked edge) still passes unchanged.

### Implementation for US1

- [X] T010 [US1] Add the `Landed { at: (f64, f64), reckoned: (f64, f64), since: Instant }` state as `Option<Landed>` on `Crossing` in `crates/mouser-core/src/crossing/mod.rs` (a small helper next to `pointer.rs` if `controller.rs` size warrants it). Per data-model.md: `reckoned` accumulates `dx` and `dy`; invariant: while set, no crossing decision reads an event's `abs`.
- [X] T011 [US1] In `crates/mouser-core/src/crossing/controller.rs`, set `Landed` in `return_local` (around line 203) when it warps to `(x, y)`; clear it when control leaves local. While set, `self.pointer` holds `reckoned`.
- [X] T012 [US1] In `cross_from_local` (`controller.rs`, around line 46) while `Landed` is set: ignore event `abs` on BOTH axes, dead-reckon from `reckoned` plus `dx` and `dy`; clear `Landed` when `|abs.x - reckoned.x| <= 3` AND `|abs.y - reckoned.y| <= 3` (3 px = macOS echo RADIUS), or after 250 ms, whichever first. After clearing, trust `abs` as today. Note: `reckoned` is not clamped and can drift inside the window; clamp it to the display rect if that is simple (plan Risks).
- [X] T013 [US1] Apply `layout::edges::cap_delta` (T002) to the per-event delta in `cross_from_local` (local logical px of the current display) and `move_remote` (`Rect.w`/`Rect.h` in desk mm, with the existing speed scaling order preserved) in `controller.rs`, before `wanted` is computed. Two-computer and non-fast movement must be unchanged (FR-005).
- [X] T014a [US1] Two-computer large-delta test in `crates/mouser-core/src/crossing/skip_repro_tests.rs`: on a two-computer desk, a single `dx` larger than half the display no longer crosses in one event (the cap is intentionally global); the next event crosses. Normal-motion two-computer tests stay unchanged (FR-005 means no change for normal motion).
- [X] T014 [US1] Run `cargo test -p mouser-core crossing` and confirm T005-T009 and all pre-existing crossing tests pass (SC-004). Only the FR-009 test may have changed.

**Checkpoint**: US1 complete and independently verifiable (horizontal and vertical); MVP.

---

## Phase 4: User Story 2 - Diagnose a crossing from the log (P2)

**Goal**: Every cross is logged with its position and movement; near-misses and returns are logged; routine motion is not.

**Independent Test**: Cross onto and off a computer in a test; read the log; `crossing.decided` and `pointer.shown` (with `x`,`y`) validate against the schema and routine motion writes nothing.

### Tests for US2 (write first)

- [X] T015 [P] [US2] In `crates/mouser-core/src/logging/events_tests.rs` add cases for the typed constructors: `crossing.decided` for each outcome (crossed, held, held_stale, held_capped), each side (left/right/top/bottom), `after_return` true with `since_return_ms` and false without it; `pointer.shown` with `reason=returned` carrying `x`,`y` and other reasons without them. Positions and movement are integers.
- [X] T016 [P] [US2] Crossing log tests (new file `crates/mouser-core/src/crossing/decision_log_tests.rs`, registered in `crossing/mod.rs`): `crossing.decided` is written for a cross on each of the four sides; the near-miss after a return (first decision, `held_stale`); a capped near-miss (`held_capped`); no line for routine in-bounds motion; `pointer.shown` returned carries the landing `x`,`y`; all emitted lines validate against the schema (see `crates/mouser-core/tests/contract_log_events.rs`).

### Implementation for US2

- [X] T017 [P] [US2] Update `crates/mouser-proto/schemas/log-events.schema.json`: add the `crossing.decided` event (level info; fields `outcome` enum crossed/held/held_stale/held_capped, `side` enum left/right/top/bottom, integer `x`,`y`,`dx`,`dy`, boolean `after_return`, optional integer `since_return_ms` present when `after_return`) and optional integer `x`,`y` on `pointer.shown`. All objects are `additionalProperties: false`, so every field must be declared.
- [X] T018 [P] [US2] Mirror the catalog rows from `specs/004-fix-center-skip/contracts/log-events-delta.md` into `specs/002-mouser-v2/contracts/log-events.md` (new `crossing.decided` row; `pointer.shown` optional `x`,`y`). Keep `crates/mouser-core/tests/contract_log_events.rs` passing; extend it if it enumerates events.
- [X] T019 [US2] Add typed constructors in `crates/mouser-core/src/logging/events.rs` for `crossing.decided` and the extended `pointer.shown` (round positions and movement to integers), following the existing catalog conventions.
- [X] T020 [US2] Emit the events in `crates/mouser-core/src/crossing/controller.rs` (and `pointer.rs` for `pointer.shown`): `pointer.shown reason=returned` with landing `x`,`y`; `crossing.decided` for every cross, and for a no-cross only when it is the first decision after a return or position/movement reached the edge threshold on any side and was rejected (`held` for the first decision after a return when nothing was rejected, `held_stale` when `abs` discarded as stale, `held_capped` when the capped delta did not pass the edge). Use `x`,`y` = the position the decision used, `dx`,`dy` after capping, `since_return_ms` from `Landed.since`. Never log routine in-bounds motion (FR-006/FR-008).
- [X] T021 [US2] Run `cargo test -p mouser-core logging`, `cargo test -p mouser-core contract_log_events`, and `cargo test -p mouser-core crossing`; confirm all pass.

**Checkpoint**: US2 complete; logs diagnose any future skip.

---

## Phase 5: Polish and Cross-Cutting

- [X] T022 [P] Update docs that list log events: `docs/troubleshooting.md` (mention `crossing.decided` and the `x`,`y` on `pointer.shown` returned, and how to read a skip from them). Search `docs/` for other crossing or log-event lists and update them. Also check `docs/technical-decisions.md` and `docs/product-requirements.md`; if nothing there needs changing, record "no change" in the task notes.
  - Note: updated docs/troubleshooting.md (log events list and a "reading a skipped computer" paragraph). Checked docs/technical-decisions.md and docs/product-requirements.md: no change. No other docs list crossing or log events.
- [X] T023 [P] Check `crates/mouser-core/src/crossing/controller.rs` size and any file-size or lint limits; split a helper out if needed. Run `cargo fmt` and `cargo clippy -p mouser-core --all-targets`.
  - Note: no file-size limit exists in the constitution, CLAUDE.md, docs or xtask (only 100% line coverage in the gate). controller.rs is 440 lines, not split. fmt and clippy clean.

---

## Notes

Pushing and the CI gate are the orchestrator's job (the local gate fails while Mouser.app runs). SC-002 (hardware, one week of use) is for the owner to confirm. The cap fraction 1/2 is fixed unless a test shows otherwise.

## Dependencies and Order

- Phase 1, then Phase 2 (T002-T004 parallel), then US1, then US2 (US2 depends on US1's `Landed` state for `after_return` and `since_return_ms`, and on `cap_delta` for `held_capped`), then Polish.
- Within US1: tests T005-T009 before implementation T010-T013; T010 before T011-T012; T012 and T013 touch the same file, so sequential; T014 last.
- Within US2: T015-T016 before T019-T020; T017 and T018 and T019 are different files and can run in parallel (T019 should follow T017 for schema alignment in tests); T020 after T019; T021 last.

## Parallel Examples

- Phase 2: T002, T003, T004 together.
- US1 tests: T006, T007, T008 together (T005 and T009 touch different files too, but T005/T008 share `skip_repro_tests.rs`, so sequence those two).
- US2: T015, T016, T017, T018 together.

## Implementation Strategy

MVP is US1 (T001-T014): it fixes the reported bug on both axes. Then US2 adds diagnosability. Commits are made by the orchestrator, per phase.
