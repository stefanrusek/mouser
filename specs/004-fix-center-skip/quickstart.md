# Quickstart: verifying the fix

1. Un-ignore `stale_parked_position_after_return_does_not_skip_the_center`; it must pass.
2. `cargo test -p mouser-core crossing` and `cargo test -p mouser-core logging` pass.
   `skip_repro_tests.rs` keeps `many_small_steps...` (sweep reaches Gamma) and turns the characterization test into an
   assertion that `dx=5000` from the landing point stays on Beta, then crosses on further motion.
3. Mirror tests right to left, and run the vertical counterparts on a Top|Middle|Bottom desk (up and down, stale on each
   axis, large `dy`, mixed `dx`+`dy`); two-computer desk unchanged (existing tests).
4. Log test: cross onto and off a computer, assert `crossing.decided` and `pointer.shown` (with `x`,`y`) validate against
   the schema and routine motion writes nothing.
5. Local gate fails while Mouser.app runs: use CI for the full gate. Owner confirms SC-002 on hardware afterward.
