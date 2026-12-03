# Data Model: Center-Skip Fix

No wire, config, or persisted changes.

- `Landed` (new, in-memory, on `Crossing`): `Option<Landed { at: (f64, f64), reckoned: (f64, f64), since: Instant }>`.
  Set by `return_local` when it warps to `(x, y)`; `reckoned` accumulates `dx` and `dy` both. Cleared on the first event whose
  `abs.x` AND `abs.y` are both within 3 px of `reckoned`, after 250 ms, or when control leaves local. Invariant: while set, no crossing decision reads
  an event's `abs`.
- `Crossing.pointer` (existing): while `Landed` is set it holds `reckoned`.
- Delta cap (new pure function, `layout/edges.rs`): `cap_delta(extent: (f64, f64), delta: (f64, f64)) -> (f64, f64)` with `extent = (width, height)`;
  `dx` limited to `width/2` and `dy` to `height/2`, each axis independently.
- Log records: see `contracts/log-events-delta.md`.
