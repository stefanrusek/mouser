//! `crossing.decided` and the landing position on `pointer.shown`: what the
//! log needs to say to diagnose a skipped computer.

use mouser_platform::LocalInput;
use serde_json::Value;

use crate::testing::*;

fn mot(dx: f64, dy: f64, abs: (f64, f64)) -> LocalInput {
    LocalInput::Motion { dx, dy, abs }
}

fn decided(node: &TestNode) -> Vec<Value> {
    log_events(node, "crossing.decided")
}

async fn on(node: &TestNode, target: &TestNode) {
    eventually("the pointer to arrive", || async {
        status(node).await.active_computer == target.engine.computer_id()
    })
    .await;
}

/// One cross on a fresh desk (just after a return the stale position is
/// held), and the line it wrote on `side`.
async fn crossed(stacked: bool, controller: usize, push: fn(&TestNode), to: usize, side: &str) {
    let lab = Lab::new();
    let nodes = if stacked {
        logged_stacked_desk(&lab).await
    } else {
        logged_desk_of(&lab, &["Alpha", "Beta", "Gamma"]).await
    };
    push(&nodes[controller]);
    on(&nodes[controller], &nodes[to]).await;
    let line = logged(&nodes[controller], "crossing.decided", |r| {
        r["fields"]["side"] == side
    })
    .await;
    assert_eq!(line["fields"]["outcome"], "crossed");
    assert_eq!(line["fields"]["after_return"], false);
    assert!(line["fields"].get("since_return_ms").is_none());
}

#[tokio::test]
async fn a_cross_is_logged_on_the_right_and_left() {
    crossed(false, 1, push_right, 2, "right").await;
    crossed(false, 1, push_left, 0, "left").await;
}

#[tokio::test]
async fn a_cross_is_logged_on_the_top_and_bottom() {
    crossed(true, 1, push_up, 0, "top").await;
    crossed(true, 1, push_down, 2, "bottom").await;
}

#[tokio::test]
async fn the_stale_near_miss_after_a_return_is_held_stale_with_the_landing() {
    let lab = Lab::new();
    let nodes = logged_desk_of(&lab, &["Alpha", "Beta", "Gamma"]).await;
    let (a, b) = (&nodes[0], &nodes[1]);
    push_left(b);
    on(b, a).await;
    b.platform.send_input(mot(50.0, 0.0, (0.0, 540.0)));
    on(b, b).await;
    let landing = *b.platform.warps().last().unwrap();
    let shown = logged(b, "pointer.shown", |r| r["fields"]["reason"] == "returned").await;
    assert_eq!(shown["fields"]["x"], landing.0.round() as i64);
    assert_eq!(shown["fields"]["y"], landing.1.round() as i64);
    // A queued event still carrying the parked position at the far edge.
    b.platform.send_input(mot(1.0, 0.0, (1919.0, 540.0)));
    let line = logged(b, "crossing.decided", |r| {
        r["fields"]["outcome"] == "held_stale"
    })
    .await;
    assert_eq!(line["fields"]["side"], "right");
    assert_eq!(line["fields"]["after_return"], true);
    assert!(line["fields"]["since_return_ms"].is_u64());
    assert_eq!(status(b).await.active_computer, b.engine.computer_id());
}

#[tokio::test]
async fn a_capped_near_miss_is_held_capped() {
    let lab = Lab::new();
    let nodes = logged_desk_of(&lab, &["Alpha", "Beta", "Gamma"]).await;
    let b = &nodes[1];
    b.platform.send_input(mot(3000.0, 0.0, (500.0, 540.0)));
    let line = logged(b, "crossing.decided", |r| {
        r["fields"]["outcome"] == "held_capped"
    })
    .await;
    assert_eq!(line["fields"]["side"], "right");
    assert_eq!(line["fields"]["dx"], 960);
    assert_eq!(line["fields"]["after_return"], false);
    assert_eq!(status(b).await.active_computer, b.engine.computer_id());
}

#[tokio::test]
async fn routine_motion_writes_no_decision() {
    let lab = Lab::new();
    let nodes = logged_desk_of(&lab, &["Alpha", "Beta", "Gamma"]).await;
    let b = &nodes[1];
    for x in [300.0, 310.0, 320.0] {
        b.platform.send_input(mot(10.0, 0.0, (x, 540.0)));
    }
    settle().await;
    assert!(decided(b).is_empty(), "{:?}", decided(b));
}

/// A push at an edge that is blocked (a full-screen application in front)
/// is one line a second, not one per event (FR-008).
#[tokio::test]
async fn a_storm_of_rejected_edge_pushes_writes_at_most_one_line() {
    let lab = Lab::new();
    let nodes = logged_desk_of(&lab, &["Alpha", "Beta", "Gamma"]).await;
    let b = &nodes[1];
    b.platform.set_fullscreen(true);
    let start = std::time::Instant::now();
    for _ in 0..1000 {
        push_right(b);
    }
    settle().await;
    if start.elapsed() < std::time::Duration::from_millis(900) {
        let held: Vec<_> = decided(b)
            .into_iter()
            .filter(|r| r["fields"]["outcome"] == "held")
            .collect();
        assert!(!held.is_empty(), "the rejection is told once");
        assert!(held.len() <= 1, "{} lines: {held:?}", held.len());
    }
}

#[tokio::test]
async fn a_storm_of_capped_near_misses_writes_at_most_one_line() {
    let lab = Lab::new();
    let nodes = logged_desk_of(&lab, &["Alpha", "Beta", "Gamma"]).await;
    let b = &nodes[1];
    let start = std::time::Instant::now();
    for _ in 0..1000 {
        b.platform.send_input(mot(3000.0, 0.0, (500.0, 540.0)));
    }
    settle().await;
    if start.elapsed() < std::time::Duration::from_millis(900) {
        let capped: Vec<_> = decided(b)
            .into_iter()
            .filter(|r| r["fields"]["outcome"] == "held_capped")
            .collect();
        assert_eq!(capped.len(), 1, "{capped:?}");
    }
}

#[test]
fn a_hold_is_told_again_only_after_the_interval() {
    use super::decision_log::{HELD_EVERY, held_due};
    use crate::logging::events::{CrossOutcome::Held, CrossSide::Right};
    let (mut told, t0) = (Vec::new(), std::time::Instant::now());
    assert!(held_due(&mut told, Right, Held, t0), "the first is written");
    let soon = t0 + HELD_EVERY / 2;
    assert!(!held_due(&mut told, Right, Held, soon), "too soon");
    let later = t0 + HELD_EVERY;
    assert!(held_due(&mut told, Right, Held, later), "due again");
    assert!(!held_due(&mut told, Right, Held, later + HELD_EVERY / 2));
}
