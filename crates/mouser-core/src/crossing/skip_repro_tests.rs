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

#[tokio::test]
#[ignore = "repro for center-skip bug"]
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

/// Characterization only: one huge delta crosses the whole center display in
/// a single step. No claim that this is the desired behavior.
#[tokio::test]
async fn characterize_one_huge_dx_from_the_landing_point() {
    let lab = Lab::new();
    let nodes = desk_of(&lab, &["Alpha", "Beta", "Gamma"]).await;
    let (b, c) = (&nodes[1], &nodes[2]);
    beta_returned_from_alpha(&nodes).await;
    let x = b.platform.warps().last().unwrap().0;
    b.platform.send_input(motion_at(5000.0, (x, 540.0)));
    settle().await;
    let active = status(b).await.active_computer;
    println!(
        "after one dx=5000 from x={x}: active is Gamma = {}",
        active == c.engine.computer_id()
    );
}
