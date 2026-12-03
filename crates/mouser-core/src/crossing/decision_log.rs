//! `crossing.decided`: the log line that lets a skipped computer be read off
//! afterwards. Written for every cross, and for a no-cross only when it is
//! the first decision after a return or the edge was reached and the cross
//! rejected. Routine in-bounds motion says nothing.

use std::time::{Duration, Instant};

use super::Crossing;
use crate::layout::edges::Step;
use crate::layout::equalize;
use crate::logging::events::{self, CrossOutcome, CrossSide, Decided};

/// The least time between two lines of the same repeatable hold.
pub(super) const HELD_EVERY: Duration = Duration::from_secs(1);

/// What one decision on this computer's own display saw.
pub(super) struct Decision {
    /// The display the pointer is on.
    pub here: usize,
    /// The position the decision used.
    pub base: (f64, f64),
    /// The position the event carried.
    pub abs: (f64, f64),
    /// The movement the event carried, and what was used after the cap.
    pub raw: (f64, f64),
    pub moved: (f64, f64),
    /// `abs` was discarded as stale in favour of the dead-reckoned `base`.
    pub stale: bool,
    /// When the last return was, and whether a decision had been made since.
    pub after_return: Option<(Instant, bool)>,
}

/// [`Crossing::held_due`] on the record of what was last told.
pub(super) fn held_due(
    told: &mut Vec<(CrossSide, CrossOutcome, Instant)>,
    side: CrossSide,
    outcome: CrossOutcome,
    now: Instant,
) -> bool {
    match told
        .iter_mut()
        .find(|(s, o, _)| *s == side && *o == outcome)
    {
        Some((_, _, at)) if now.saturating_duration_since(*at) < HELD_EVERY => false,
        Some((_, _, at)) => {
            *at = now;
            true
        }
        None => {
            told.push((side, outcome, now));
            true
        }
    }
}

impl Crossing {
    /// Say what was decided. `cross` is `Some(true)` for a cross made,
    /// `Some(false)` for a cross another rule rejected, `None` for a decision
    /// that was not a cross to another computer.
    pub(super) fn log_decision(&mut self, d: &Decision, cross: Option<bool>, now: Instant) {
        let used = (d.base.0 + d.moved.0, d.base.1 + d.moved.1);
        let told = self.landed.is_some_and(|l| l.stale_told);
        let first = d.after_return.is_some_and(|(_, decided)| !decided);
        let (outcome, at) = if cross == Some(true) {
            (CrossOutcome::Crossed, used)
        } else if d.stale && !told && self.would_cross(d.here, d.abs, d.raw) {
            if let Some(l) = self.landed.as_mut() {
                l.stale_told = true;
            }
            (
                CrossOutcome::HeldStale,
                (d.abs.0 + d.raw.0, d.abs.1 + d.raw.1),
            )
        } else if d.moved != d.raw && self.would_cross(d.here, d.base, d.raw) {
            (
                CrossOutcome::HeldCapped,
                (d.base.0 + d.raw.0, d.base.1 + d.raw.1),
            )
        } else if cross == Some(false) || first {
            (CrossOutcome::Held, used)
        } else {
            return;
        };
        let side = self.side_of(d.here, at);
        let repeats = matches!(outcome, CrossOutcome::HeldCapped)
            || (matches!(outcome, CrossOutcome::Held) && !first);
        if repeats && !self.held_due(side, outcome, now) {
            return;
        }
        self.log.write(events::crossing_decided(&Decided {
            outcome,
            side,
            at: d.base,
            moved: d.moved,
            since_return: d
                .after_return
                .map(|(since, _)| now.saturating_duration_since(since)),
        }));
    }

    /// Whether a repeatable hold of `outcome` on `side` may be written now:
    /// at most once per [`HELD_EVERY`], so a push at a blocked edge (hundreds
    /// of events a second) is one line (FR-008).
    fn held_due(&mut self, side: CrossSide, outcome: CrossOutcome, now: Instant) -> bool {
        held_due(&mut self.held_told, side, outcome, now)
    }

    /// Whether moving by `by` from local point `p` would cross onto another
    /// computer, by position and movement alone.
    fn would_cross(&self, here: usize, p: (f64, f64), by: (f64, f64)) -> bool {
        let wanted = self.desk_point(here, (p.0 + by.0, p.1 + by.1));
        matches!(
            equalize::step(&self.map.placed, here, wanted, self.map.equalize),
            Step::Cross { to, .. } if self.map.placed[to].display.display_id.computer != self.me
        )
    }

    /// The edge of local display `here` that local point `p` is nearest to
    /// (or furthest past).
    fn side_of(&self, here: usize, p: (f64, f64)) -> CrossSide {
        let rect = self.map.placed[here].rect;
        let (x, y) = self.desk_point(here, p);
        let gaps = [
            (x - f64::from(rect.x), CrossSide::Left),
            (f64::from(rect.right()) - x, CrossSide::Right),
            (y - f64::from(rect.y), CrossSide::Top),
            (f64::from(rect.bottom()) - y, CrossSide::Bottom),
        ];
        gaps.into_iter()
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map_or(CrossSide::Left, |(_, side)| side)
    }
}
