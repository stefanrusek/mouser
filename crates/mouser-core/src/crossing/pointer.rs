//! The pointer on this computer: every grab and every return goes through
//! here, so the log says when it was hidden or shown and why (Story 2
//! scenario 3).

use std::time::{Duration, Instant};

use super::Crossing;
use crate::logging::events::{self, InputKind, PointerHidden, PointerShown};

impl Crossing {
    /// Grab this computer's input, which hides the pointer. A grab the
    /// system refuses is logged as a refusal; where grabbing is not possible
    /// at all (`Unsupported`) nothing is hidden and nothing is said.
    pub(crate) fn grab(&mut self, reason: PointerHidden) -> mouser_platform::Result<()> {
        let io = self.io.as_mut().expect("input is running");
        let result = io.capture.set_grabbed(true);
        self.tally(InputKind::Grab, None, &result);
        if result.is_ok() && !std::mem::replace(&mut self.pointer_hidden, true) {
            self.log.write(events::pointer_hidden(reason));
        }
        result
    }

    /// Release the grab and show the pointer, and then say so. A computer
    /// whose input never started has nothing to ungrab. `landing` is where
    /// the pointer is put, for a return.
    pub(super) fn ungrab(&mut self, reason: PointerShown, landing: Option<(f64, f64)>) {
        let Some(io) = self.io.as_mut() else {
            return;
        };
        let result = io.capture.set_grabbed(false);
        self.tally(InputKind::Grab, None, &result);
        if result.is_ok() && std::mem::take(&mut self.pointer_hidden) {
            self.log.write(match landing {
                Some((x, y)) if reason == PointerShown::Returned => events::pointer_returned(x, y),
                _ => events::pointer_shown(reason),
            });
        }
    }

    /// The backend lost this computer's input and has already ungrabbed and
    /// shown the pointer (platform rule 10): only the log has to hear of it.
    pub(super) fn pointer_lost(&mut self) {
        if std::mem::take(&mut self.pointer_hidden) {
            self.log
                .write(events::pointer_shown(PointerShown::CaptureLost));
        }
    }
}

/// How long after a return the event positions are not trusted.
const LANDED_WINDOW: Duration = Duration::from_millis(250);
/// How close an event's position must be to the dead-reckoned one to be
/// believed again (the macOS echo radius), per axis.
const LANDED_RADIUS: f64 = 3.0;

/// The pointer was just warped back here. Events already queued still carry
/// the position it was parked at, so until one agrees with where the pointer
/// was put (or the window ends) the position is dead-reckoned from the
/// landing point and event `abs` is never read for a crossing decision.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Landed {
    /// Where the pointer has got to, from the landing point and the deltas.
    pub reckoned: (f64, f64),
    pub since: Instant,
    /// Whether a crossing decision was made since the landing.
    pub decided: bool,
    /// Whether a stale position that would have crossed was already logged.
    pub stale_told: bool,
}

impl Landed {
    pub fn new(at: (f64, f64), now: Instant) -> Self {
        Self {
            reckoned: at,
            since: now,
            decided: false,
            stale_told: false,
        }
    }

    /// Whether the window is over, or `abs` agrees with `reckoned` on both
    /// axes: the event positions are trustworthy again.
    pub fn over(&self, reckoned: (f64, f64), abs: (f64, f64), now: Instant) -> bool {
        now.saturating_duration_since(self.since) >= LANDED_WINDOW
            || ((abs.0 - reckoned.0).abs() <= LANDED_RADIUS
                && (abs.1 - reckoned.1).abs() <= LANDED_RADIUS)
    }
}
