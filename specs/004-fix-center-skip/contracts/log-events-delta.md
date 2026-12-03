# Contract delta: log events (extends specs/002-mouser-v2/contracts/log-events.md)

| Event | Level | Peer | Fields |
|---|---|---|---|
| `crossing.decided` (new) | info | - | `outcome` (crossed/held/held_stale/held_capped), `side` (left/right/top/bottom), `x`, `y` (integers, position the decision used), `dx`, `dy` (integers, movement used on both axes after any cap), `after_return` (bool), `since_return_ms?` (integer, present when `after_return`) |
| `pointer.shown` (changed) | info | - | `reason` (unchanged), plus optional `x`, `y` (integers) present when `reason` is `returned`: the landing position |

Emission rules: `crossing.decided` is written for every cross; for a no-cross only when it is the first
decision after a return or when position or movement reached the edge threshold on any side (left, right, top or bottom) and was rejected
(`held` = first decision after a return, nothing rejected; `held_stale` = `abs` discarded as stale, `held_capped` = delta capped so the edge was not passed).
Routine in-bounds motion is never logged. `x`,`y` on `pointer.shown` are additive; consumers that ignore
unknown optional fields are unaffected.

Schema work: add `crossing.decided` and the two optional fields to
`crates/mouser-proto/schemas/log-events.schema.json` (all objects are `additionalProperties: false`), mirror in
the spec 002 contract copy, add typed constructors in `crates/mouser-core/src/logging/events.rs` with
cases in `events_tests.rs`.
