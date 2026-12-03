//! Repro attempts for the center-skip bug: on Alpha|Beta|Gamma, the pointer
//! returns to Beta (the home computer, controller) and leaves again for Gamma
//! within milliseconds. `VirtualPlatform::send_input` passes `abs` through
//! untouched and `warp` only records the position, so a stale parked `abs`
//! arriving after `return_local` is modelable here.

use mouser_platform::LocalInput;

use crate::testing::*;

fn motion_at(dx: f64, abs: (f64, f64)) -> LocalInput {
    LocalInput::Motion { dx, dy: 0.0, abs }
}

/// Beta (the controller) has pushed its pointer out to Alpha and then back.
async fn beta_returned_from_alpha(nodes: &[TestNode]) {
    let (a, b) = (&nodes[0], &nodes[1]);
    push_left(b);
    eventually("the pointer to be on Alpha", || async {
        status(b).await.active_computer == a.engine.computer_id()
    })
    .await;
    // Just enough right to leave Alpha's display onto Beta (a huge dx would
    // overshoot Beta entirely and land at its far edge).
    b.platform.send_input(motion_at(50.0, (0.0, 540.0)));
    eventually("the pointer to be back on Beta", || async {
        status(b).await.active_computer == b.engine.computer_id()
    })
    .await;
    assert!(!b.platform.warps().is_empty(), "the return warped");
}

/// Beta has pushed its pointer out to Gamma and then back.
async fn beta_returned_from_gamma(nodes: &[TestNode]) {
    let (b, c) = (&nodes[1], &nodes[2]);
    push_right(b);
    eventually("the pointer to be on Gamma", || async {
        status(b).await.active_computer == c.engine.computer_id()
    })
    .await;
    b.platform.send_input(motion_at(-50.0, (1919.0, 540.0)));
    eventually("the pointer to be back on Beta", || async {
        status(b).await.active_computer == b.engine.computer_id()
    })
    .await;
    assert!(!b.platform.warps().is_empty(), "the return warped");
}

#[tokio::test]
async fn stale_parked_position_after_return_does_not_skip_the_center() {
    let lab = Lab::new();
    let nodes = desk_of(&lab, &["Alpha", "Beta", "Gamma"]).await;
    let (b, c) = (&nodes[1], &nodes[2]);
    beta_returned_from_alpha(&nodes).await;
    // An event queued before the warp landed, still carrying the old parked
    // position near Beta's far (right) edge.
    b.platform.send_input(motion_at(1.0, (1919.0, 540.0)));
    settle().await;
    assert_eq!(
        status(b).await.active_computer,
        b.engine.computer_id(),
        "a stale event must not carry the pointer on to Gamma (got {:?}, Gamma is {:?})",
        status(b).await.active_computer,
        c.engine.computer_id()
    );
}

#[tokio::test]
async fn many_small_steps_visit_the_center_before_the_far_computer() {
    let lab = Lab::new();
    let nodes = desk_of(&lab, &["Alpha", "Beta", "Gamma"]).await;
    let (b, c) = (&nodes[1], &nodes[2]);
    beta_returned_from_alpha(&nodes).await;
    // Honest events: abs follows the warp (landing x ~ 0 on Beta) and dx.
    let mut x = b.platform.warps().last().unwrap().0;
    let mut visited_center = false;
    for _ in 0..400 {
        x += 10.0;
        b.platform
            .send_input(motion_at(10.0, (x.min(1919.0), 540.0)));
        settle().await;
        let active = status(b).await.active_computer;
        if active == b.engine.computer_id() {
            visited_center = true;
        }
        if active == c.engine.computer_id() {
            break;
        }
    }
    assert!(visited_center, "Beta was visited before Gamma");
    assert_eq!(status(b).await.active_computer, c.engine.computer_id());
}

/// One huge delta moves the pointer at most half a display: it stays on Beta
/// and only the next event crosses to Gamma.
#[tokio::test]
async fn one_huge_dx_from_the_landing_point_stays_on_the_center() {
    let lab = Lab::new();
    let nodes = desk_of(&lab, &["Alpha", "Beta", "Gamma"]).await;
    let (b, c) = (&nodes[1], &nodes[2]);
    beta_returned_from_alpha(&nodes).await;
    let x = b.platform.warps().last().unwrap().0;
    b.platform.send_input(motion_at(5000.0, (x, 540.0)));
    settle().await;
    assert_eq!(status(b).await.active_computer, b.engine.computer_id());
    // The guard is over after 250 ms; this event's position is honest.
    b.platform.send_input(motion_at(5000.0, (1900.0, 540.0)));
    eventually("the pointer to cross on to Gamma", || async {
        status(b).await.active_computer == c.engine.computer_id()
    })
    .await;
}

/// The mirror: a stale position near Beta's left edge after a return from
/// Gamma must not carry the pointer on to Alpha.
#[tokio::test]
async fn stale_parked_position_after_return_from_gamma_does_not_skip_the_center() {
    let lab = Lab::new();
    let nodes = desk_of(&lab, &["Alpha", "Beta", "Gamma"]).await;
    let b = &nodes[1];
    beta_returned_from_gamma(&nodes).await;
    b.platform.send_input(motion_at(-1.0, (0.0, 540.0)));
    settle().await;
    assert_eq!(status(b).await.active_computer, b.engine.computer_id());
}

/// Honest events in medium steps, left to right and right to left: Beta is
/// visited before the far computer.
async fn sweep(nodes: &[TestNode], from_gamma: bool) {
    let (a, b, c) = (&nodes[0], &nodes[1], &nodes[2]);
    let (step, far) = if from_gamma {
        beta_returned_from_gamma(nodes).await;
        (-100.0, a)
    } else {
        beta_returned_from_alpha(nodes).await;
        (100.0, c)
    };
    let mut x = b.platform.warps().last().unwrap().0;
    for _ in 0..12 {
        x = (x + step).clamp(1.0, 1918.0);
        b.platform.send_input(motion_at(step, (x, 540.0)));
        tokio::time::sleep(std::time::Duration::from_millis(30)).await;
        assert_eq!(
            status(b).await.active_computer,
            b.engine.computer_id(),
            "still on Beta at x={x}"
        );
    }
    for _ in 0..12 {
        x = (x + step).clamp(1.0, 1918.0);
        b.platform.send_input(motion_at(step, (x, 540.0)));
        tokio::time::sleep(std::time::Duration::from_millis(30)).await;
    }
    eventually("the pointer to reach the far computer", || async {
        status(b).await.active_computer == far.engine.computer_id()
    })
    .await;
}

#[tokio::test]
async fn medium_steps_left_to_right_visit_the_center() {
    let lab = Lab::new();
    sweep(&desk_of(&lab, &["Alpha", "Beta", "Gamma"]).await, false).await;
}

#[tokio::test]
async fn medium_steps_right_to_left_visit_the_center() {
    let lab = Lab::new();
    sweep(&desk_of(&lab, &["Alpha", "Beta", "Gamma"]).await, true).await;
}

/// The cap is global: on two computers too, a single delta larger than half
/// the display no longer crosses in one event; the next event does.
#[tokio::test]
async fn two_computers_a_huge_dx_needs_a_second_event_to_cross() {
    let lab = Lab::new();
    let nodes = desk_of(&lab, &["Alpha", "Beta"]).await;
    let (a, b) = (&nodes[0], &nodes[1]);
    a.platform.send_input(motion_at(1900.0, (200.0, 540.0)));
    settle().await;
    assert_eq!(status(a).await.active_computer, a.engine.computer_id());
    a.platform.send_input(motion_at(1000.0, (1000.0, 540.0)));
    eventually("the pointer to cross to Beta", || async {
        status(a).await.active_computer == b.engine.computer_id()
    })
    .await;
}

/// A remote middle computer is not skipped by one huge delta either: the
/// controller drives Beta by device deltas.
#[tokio::test]
async fn remote_middle_is_not_skipped_by_a_huge_dx() {
    let lab = Lab::new();
    let nodes = desk_of(&lab, &["Alpha", "Beta", "Gamma"]).await;
    let (a, b, c) = (&nodes[0], &nodes[1], &nodes[2]);
    push_right(a);
    eventually("the pointer to be on Beta", || async {
        status(a).await.active_computer == b.engine.computer_id()
    })
    .await;
    a.platform.send_input(motion_at(5000.0, (0.0, 0.0)));
    settle().await;
    assert_eq!(status(a).await.active_computer, b.engine.computer_id());
    for _ in 0..3 {
        a.platform.send_input(motion_at(5000.0, (0.0, 0.0)));
    }
    eventually("the pointer to go on to Gamma", || async {
        status(a).await.active_computer == c.engine.computer_id()
    })
    .await;
}
