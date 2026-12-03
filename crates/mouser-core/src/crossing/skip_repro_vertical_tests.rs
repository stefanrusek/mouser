//! The center-skip bug on the vertical axis: a Top, Middle and Bottom desk,
//! with Middle the controller. A stale parked `abs` after a return, or one
//! huge delta, must not carry the pointer across Middle to the far display.

use std::time::Duration;

use mouser_platform::LocalInput;

use crate::testing::*;

fn mot(dx: f64, dy: f64, abs: (f64, f64)) -> LocalInput {
    LocalInput::Motion { dx, dy, abs }
}

async fn active(node: &TestNode) -> mouser_proto::ids::ComputerId {
    status(node).await.active_computer
}

async fn on(node: &TestNode, target: &TestNode, what: &str) {
    eventually(what, || async {
        active(node).await == target.engine.computer_id()
    })
    .await;
}

/// Middle pushed out to Top and then back down into itself.
async fn middle_returned_from_top(nodes: &[TestNode]) {
    let (t, m) = (&nodes[0], &nodes[1]);
    push_up(m);
    on(m, t, "the pointer to be on Top").await;
    m.platform.send_input(mot(0.0, 50.0, (960.0, 1079.0)));
    on(m, m, "the pointer to be back on Middle").await;
    assert!(!m.platform.warps().is_empty(), "the return warped");
}

/// Middle pushed out to Bottom and then back up into itself.
async fn middle_returned_from_bottom(nodes: &[TestNode]) {
    let (b, m) = (&nodes[2], &nodes[1]);
    push_down(m);
    on(m, b, "the pointer to be on Bottom").await;
    m.platform.send_input(mot(0.0, -50.0, (960.0, 0.0)));
    on(m, m, "the pointer to be back on Middle").await;
    assert!(!m.platform.warps().is_empty(), "the return warped");
}

fn landing(m: &TestNode) -> (f64, f64) {
    *m.platform.warps().last().unwrap()
}

/// A pause shorter than the 250 ms guard window.
async fn brief() {
    tokio::time::sleep(Duration::from_millis(40)).await;
}

async fn stays(m: &TestNode, what: &str) {
    settle().await;
    assert_eq!(active(m).await, m.engine.computer_id(), "{what}");
}

#[tokio::test]
async fn stale_position_after_return_from_top_does_not_skip_middle() {
    let lab = Lab::new();
    let nodes = stacked_desk(&lab).await;
    middle_returned_from_top(&nodes).await;
    nodes[1].platform.send_input(mot(0.0, 1.0, (960.0, 1079.0)));
    stays(&nodes[1], "a stale event must not hand control to Bottom").await;
}

#[tokio::test]
async fn stale_position_after_return_from_bottom_does_not_skip_middle() {
    let lab = Lab::new();
    let nodes = stacked_desk(&lab).await;
    middle_returned_from_bottom(&nodes).await;
    nodes[1].platform.send_input(mot(0.0, -1.0, (960.0, 0.0)));
    stays(&nodes[1], "a stale event must not hand control to Top").await;
}

#[tokio::test]
async fn stale_on_x_only_or_y_only_does_not_skip_middle() {
    let lab = Lab::new();
    let nodes = stacked_desk(&lab).await;
    let m = &nodes[1];
    middle_returned_from_top(&nodes).await;
    let (lx, ly) = landing(m);
    m.platform.send_input(mot(0.0, 1.0, (1919.0, ly + 1.0)));
    brief().await;
    assert_eq!(active(m).await, m.engine.computer_id(), "stale on x only");
    m.platform.send_input(mot(0.0, 1.0, (lx, 1079.0)));
    stays(m, "stale on y only").await;
}

#[tokio::test]
async fn one_huge_dy_from_the_landing_point_stays_on_middle() {
    let lab = Lab::new();
    let nodes = stacked_desk(&lab).await;
    let (m, b) = (&nodes[1], &nodes[2]);
    middle_returned_from_top(&nodes).await;
    let (lx, ly) = landing(m);
    m.platform.send_input(mot(0.0, 5000.0, (lx, ly)));
    stays(m, "one dy=5000 stays on Middle").await;
    m.platform.send_input(mot(0.0, 5000.0, (960.0, 1000.0)));
    on(m, b, "the next event to cross to Bottom").await;
}

/// Honest events in medium steps down from the landing after a return from
/// Top, and up after a return from Bottom.
async fn sweep(nodes: &[TestNode], down: bool) {
    let (t, m, b) = (&nodes[0], &nodes[1], &nodes[2]);
    let (step, far) = if down {
        middle_returned_from_top(nodes).await;
        (100.0, b)
    } else {
        middle_returned_from_bottom(nodes).await;
        (-100.0, t)
    };
    let (lx, mut y) = landing(m);
    for i in 0..24 {
        y = (y + step).clamp(1.0, 1078.0);
        m.platform.send_input(mot(0.0, step, (lx, y)));
        tokio::time::sleep(Duration::from_millis(30)).await;
        if i < 8 {
            assert_eq!(
                active(m).await,
                m.engine.computer_id(),
                "still on Middle at y={y}"
            );
        }
    }
    on(m, far, "the pointer to reach the far display").await;
}

#[tokio::test]
async fn medium_steps_down_visit_middle_before_bottom() {
    let lab = Lab::new();
    sweep(&stacked_desk(&lab).await, true).await;
}

#[tokio::test]
async fn medium_steps_up_visit_middle_before_top() {
    let lab = Lab::new();
    sweep(&stacked_desk(&lab).await, false).await;
}

#[tokio::test]
async fn small_steps_down_and_up_reach_the_far_displays() {
    for down in [true, false] {
        let lab = Lab::new();
        let nodes = stacked_desk(&lab).await;
        let (t, m, b) = (&nodes[0], &nodes[1], &nodes[2]);
        let (step, far) = if down {
            middle_returned_from_top(&nodes).await;
            (10.0, b)
        } else {
            middle_returned_from_bottom(&nodes).await;
            (-10.0, t)
        };
        let (lx, mut y) = landing(m);
        for _ in 0..140 {
            y = (y + step).clamp(1.0, 1078.0);
            m.platform.send_input(mot(0.0, step, (lx, y)));
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        on(m, far, "the pointer to reach the far display").await;
    }
}

#[tokio::test]
async fn mixed_axis_stale_positions_are_dead_reckoned() {
    let lab = Lab::new();
    let nodes = stacked_desk(&lab).await;
    let m = &nodes[1];
    middle_returned_from_top(&nodes).await;
    let (lx, _) = landing(m);
    // dx and dy both non-zero, abs wrong on y only.
    m.platform.send_input(mot(5.0, 5.0, (lx + 5.0, 1079.0)));
    brief().await;
    assert_eq!(
        active(m).await,
        m.engine.computer_id(),
        "stale on y, mixed delta"
    );
    // Fresh on x but still stale on y: the guard must not clear.
    m.platform.send_input(mot(1.0, 1.0, (lx + 6.0, 1079.0)));
    stays(m, "fresh on x, stale on y").await;
}

#[tokio::test]
async fn mixed_large_delta_stays_then_crosses_on_the_next_event() {
    let lab = Lab::new();
    let nodes = stacked_desk(&lab).await;
    let (m, b) = (&nodes[1], &nodes[2]);
    middle_returned_from_top(&nodes).await;
    let (lx, ly) = landing(m);
    m.platform.send_input(mot(5000.0, 5000.0, (lx, ly)));
    stays(m, "a mixed large delta stays on Middle").await;
    m.platform.send_input(mot(0.0, 5000.0, (960.0, 1000.0)));
    on(m, b, "the next event to cross to Bottom").await;
}

#[tokio::test]
async fn a_genuine_position_jump_after_the_window_is_trusted() {
    let lab = Lab::new();
    let nodes = stacked_desk(&lab).await;
    let (m, b) = (&nodes[1], &nodes[2]);
    middle_returned_from_top(&nodes).await;
    settle().await;
    m.platform.send_input(mot(0.0, 1.0, (960.0, 1079.0)));
    on(m, b, "a jump after 250 ms to be believed").await;
}

#[tokio::test]
async fn an_inconsistent_position_after_the_guard_cleared_is_trusted() {
    let lab = Lab::new();
    let nodes = stacked_desk(&lab).await;
    let (m, b) = (&nodes[1], &nodes[2]);
    middle_returned_from_top(&nodes).await;
    let (lx, ly) = landing(m);
    // An honest event clears the guard at once.
    m.platform.send_input(mot(0.0, 2.0, (lx, ly + 2.0)));
    m.platform.send_input(mot(0.0, 1.0, (960.0, 1079.0)));
    on(m, b, "a jump after the guard cleared to be believed").await;
}

/// A remote middle computer: Top drives Middle by device deltas.
#[tokio::test]
async fn remote_middle_is_not_skipped_on_either_axis() {
    for (dx, dy) in [(0.0, 5000.0), (5000.0, 5000.0)] {
        let lab = Lab::new();
        let nodes = stacked_desk(&lab).await;
        let (t, m, b) = (&nodes[0], &nodes[1], &nodes[2]);
        push_down(t);
        on(t, m, "the pointer to be on Middle").await;
        t.platform.send_input(mot(dx, dy, (0.0, 0.0)));
        settle().await;
        assert_eq!(
            active(t).await,
            m.engine.computer_id(),
            "({dx}, {dy}) stays"
        );
        for _ in 0..3 {
            // A mixed first event ends in the bottom-right corner, which is
            // blocked: move back along x so the crossing is mid-edge.
            t.platform.send_input(mot(-dx, 5000.0, (0.0, 0.0)));
        }
        on(t, b, "further motion to cross to Bottom").await;
    }
}
