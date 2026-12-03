# Feature Specification: Fix the Center-Skip Pointer Jump

**Feature Branch**: `004-fix-center-skip`

**Created**: 2026-12-02

**Status**: Approved

**Input**: User description: "Fix the center-skip 'jump' bug in Mouser. With three computers laid out left | center | right, sometimes moving the pointer from the leftmost to the center makes it skip the center and land on the rightmost computer; moving back left then jumps it to the leftmost; after a couple of tries it behaves. Seems to happen with fast mouse movement; the owner cannot reproduce it on purpose." Scope is frozen: bug fix only, no new features.

## Background

The owner runs three computers laid out left | center | right. The center computer is a Mac mini. The same applies to computers stacked top | middle | bottom. Occasionally the pointer arrives on the center computer and leaves again for the far computer almost immediately, so the center is skipped. Moving back the other way does the same in reverse. After a couple of tries it behaves.

Evidence from the center computer's diagnostic log (input to this spec, not a design):

- 252 of 2766 pointer arrivals were followed by an exit within 100 ms, mostly within 5 to 20 ms.
- 163 of those went leftmost to center to rightmost, and 77 the reverse.
- 250 of the 252 came right after the log line `pointer.shown reason=returned`, which records the pointer being brought back to this computer.

Causes below are a hypothesis, inferred from reading the code and not yet confirmed on hardware. `/speckit-plan` MUST treat them as hypotheses and confirm or refute them before designing the fix:

- Primary hypothesis: when the pointer is brought back to the center computer, the pointer is moved to its landing point, but movement already queued from before that move still reports the old parked position. The crossing decision trusts that stale position, so a small movement toward the far edge is judged to have crossed straight out.
- Secondary hypothesis: one very large single movement can cross an entire display in one step. An existing test treats this as correct, so it may need to be revisited.

A failing reproduction test for the primary hypothesis was restored onto the feature branch from a stash named `skip-repro-tests` before planning.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Pointer always lands on the middle computer first (Priority: P1)

A user moves the pointer across a three-computer desk. Moving from the leftmost computer toward the right, the pointer lands on the middle computer and stays there until the user keeps moving past the middle computer's far edge. The same holds in reverse. This holds regardless of how fast the mouse is moved or how recently the pointer was brought back to the middle computer.

**Why this priority**: This is the reported bug. It breaks the basic promise that the pointer goes where the layout says, and it sends input to a computer the user did not choose.

**Independent Test**: Replay a crossing onto the middle computer followed by queued motion that carries a stale pre-arrival position, and confirm the pointer remains on the middle computer. Then replay deliberate motion past the middle computer's far edge and confirm it continues to the far computer.

**Acceptance Scenarios**:

1. **Given** the pointer was just brought back to the middle computer and movement from before that moment is still queued, **When** that queued movement is processed, **Then** the pointer stays on the middle computer.
2. **Given** the pointer has arrived on the middle computer from the left, **When** the user makes a small movement toward the right, **Then** the pointer stays on the middle computer.
3. **Given** the pointer is on the middle computer, **When** the user keeps moving past the middle computer's far edge, **Then** the pointer continues to the far computer.
4. **Given** the same three scenarios mirrored right to left, **Then** the same outcomes hold.
5. **Given** fast mouse movement, **When** a single movement is large enough to span a whole display, **Then** the pointer still lands on the middle computer first and does not cross a computer's entire width and its far edge in one step.

---

### User Story 2 - Diagnose a crossing from the log (Priority: P2)

If a skip happens again, the owner can tell from the diagnostic log what position and movement drove each crossing decision, and when the pointer returned to this computer, without reproducing it on purpose.

**Why this priority**: The owner cannot reproduce the bug deliberately, so a future occurrence is only diagnosable from the log. It does not fix anything by itself, hence P2.

**Independent Test**: Cross onto and off a computer in a test, then read the log and confirm each crossing decision and each return of the pointer is recorded with its position and movement.

**Acceptance Scenarios**:

1. **Given** a crossing decision is made, **When** the owner reads the log, **Then** the log shows the position and movement the decision was based on and the outcome. Every cross is logged; a no-cross decision is logged only when it is a near-miss (see FR-006).
2. **Given** the pointer returns to this computer, **When** the owner reads the log, **Then** the log shows the return, the landing position, and its time relative to the following movement.
3. **Given** normal heavy use, **When** the log is written, **Then** it does not grow without bound; routine non-crossing motion is not logged one line per movement.

### Edge Cases

- Queued movement from before a return arrives after the pointer has already moved a long way legitimately: the pointer must still follow genuine new movement.
- The user truly wants to cross quickly: a deliberate fast sweep from left to right must pass through the middle computer and may continue to the far one only if the movement continues past the middle computer's far edge.
- A computer with a single display versus several displays: the landing and far-edge rules apply per layout, not per display count. Horizontal and vertical layouts follow the same rules.
- The pointer returns to the middle computer while the user is already moving the mouse toward the far edge: the pointer arrives, and only movement after arrival counts toward leaving.
- Genuine position correction (for example the operating system repositioning the pointer on a display change) must not be mistaken for stale queued movement.

## Clarifications

### Session 2026-12-03

- Q: Which "no cross" decisions must the diagnostic log record, given FR-006 and FR-008? -> A: Log every cross. Log a no-cross only when it is a near-miss: the first decision after a pointer return, or one where movement or position reached the edge threshold but was rejected (for example, discarded as stale). Routine in-bounds motion is never logged.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: After the pointer arrives on a computer, a crossing decision MUST NOT be made from movement or position data that was produced before the arrival.
- **FR-002**: The crossing decision after a pointer return MUST be based on the landing position plus movement that occurred after the return.
- **FR-003**: A single input movement, however large, MUST NOT carry the pointer across a middle computer's whole width or height entirely. The pointer MUST land on the middle computer first, and continue only on further movement.
- **FR-004**: Deliberate continued movement past the middle computer's far edge MUST still continue to the far computer, in both directions.
- **FR-005**: Crossing behaviour for normal (non-fast) movement MUST remain unchanged, including on two-computer layouts. The per-event delta cap of FR-003 applies to every layout, so a single movement larger than half a display now takes two events to cross, even with two computers.
- **FR-006**: The diagnostic log MUST record every cross with the position and movement that drove it and its outcome. It MUST also record a no-cross decision, with the same detail, only when it is a near-miss that matters for diagnosis: the first decision after a pointer return, or one where movement or position reached the edge threshold but was rejected (for example, discarded as stale). Routine in-bounds motion MUST NOT be logged.
- **FR-007**: The diagnostic log MUST record each return of the pointer to this computer with the landing position, so a return can be placed in time relative to later crossing decisions.
- **FR-008**: Added logging MUST NOT record routine non-crossing motion line by line (consistent with the near-miss rule in FR-006) and MUST follow the project's existing log format and conventions.
- **FR-009**: An existing test that treats a one-step whole-display crossing as correct MUST be updated to match FR-003, with the reason recorded.

### Key Entities

- **Crossing decision**: the judgement that the pointer has left a computer toward a neighbour, with the position, movement, and outcome it was based on.
- **Pointer return**: the pointer coming back to this computer from elsewhere, with its landing position and time.
- **Queued motion**: input already produced before a return and still waiting to be processed after it.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: In replay of the reproduction scenario (return followed by queued stale movement), 0 of the replayed cases skip the middle computer.
- **SC-002**: In the owner's real use over a week of normal work, arrivals followed by an exit within 100 ms drop from about 9 percent of arrivals (252 of 2766) to under 1 percent, and any remaining fast exits correspond to deliberate movement past the far edge.
- **SC-003**: The owner can identify from the log alone, for any crossing, the position and movement that caused it and whether it followed a pointer return.
- **SC-004**: Existing crossing behaviour tests continue to pass, apart from the one updated under FR-009.
- **SC-005**: Deliberate sweeps across all three computers still reach the far computer in 100 percent of replayed cases.

## Assumptions

- The layout in the owner's setup is left | center | right with the Mac mini in the center.
- The reported skip is horizontal. A vertical stack is not known to be affected, but it is covered because the mechanism is the same on both axes.
- The hypotheses in Background are unconfirmed; planning MUST confirm them from code and the restored reproduction test, and MUST NOT assume them. If refuted, the requirements above still stand, since they describe behaviour and not cause.
- No hardware confirmation is possible during implementation; the owner confirms SC-002 afterward.
- Scope is frozen: this is a bug fix. No new settings, UI, or layout features.
- The log's existing size and rotation behaviour is adequate; only the content of entries changes.
