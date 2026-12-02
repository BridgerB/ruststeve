//! Issue 82: `Task::Give`'s step (`plan::give`) on hand-built worlds: hold, aim, one act, done
//! when the held count falls; a refusal, a mob gone and a right-click out of reach end it.

use data::{EntityKind, ItemKind};
use plan::give::{Give, GiveFailure, GiveStatus, How, Phase};
use protocol::S2c;
use world::{Act, Event, World};

/// A bot at the origin holding three gold ingots in hotbar slot 0, a piglin `dx` east.
fn world(dx: f64) -> World {
    let mut w = World::new();
    w.body = Some(physics::Body {
        pos: [0.5, 64.0, 0.5],
        on_ground: true,
        ..physics::Body::default()
    });
    w.player.pos = Some([0.5, 64.0, 0.5]);
    w.inventory.slots.insert(36, (ItemKind::GoldIngot, 3));
    w.step(&Event::Packet(S2c::AddEntity {
        id: 7,
        uuid: [0; 16],
        kind: EntityKind::Piglin.id(),
        x: 0.5 + dx,
        y: 64.0,
        z: 0.5,
        velocity: [0.0; 3],
    }));
    w
}

#[test]
fn a_right_click_goes_after_one_aimed_tick_and_ends_when_one_is_gone() {
    let mut w = world(2.0);
    let mut g = Give::new(&w, 7, 36, How::Hand, 100);
    let first = g.step(&w, 100);
    assert_eq!(first.act, None);
    assert_eq!(g.phase, Phase::Aim);
    // Looking east: yaw -90.
    assert!((first.controls.yaw + 90.0).abs() < 1e-6, "{first:?}");
    let sent = g.step(&w, 101);
    assert_eq!(sent.act, Some(Act::Interact { entity: 7 }));
    assert_eq!(g.phase, Phase::Sent { at: 101, held: 3 });
    assert_eq!(g.step(&w, 102).status, GiveStatus::Running);
    w.inventory.slots.insert(36, (ItemKind::GoldIngot, 2));
    assert_eq!(g.step(&w, 103).status, GiveStatus::Done);
}

#[test]
fn a_drop_is_aimed_at_the_feet_and_holds_the_item_first() {
    let mut w = world(2.0);
    w.inventory.slots.remove(&36);
    w.inventory.slots.insert(38, (ItemKind::GoldIngot, 1));
    let mut g = Give::new(&w, 7, 38, How::Drop, 0);
    assert_eq!(g.step(&w, 0).act, Some(Act::Hold { slot: 2 }));
    w.held = 2;
    assert_eq!(g.step(&w, 1).act, None);
    let sent = g.step(&w, 2);
    assert_eq!(sent.act, Some(Act::DropOne));
    // Down toward its feet from the eye.
    assert!(sent.controls.pitch.is_some_and(|p| p > 30.0), "{sent:?}");
    w.inventory.slots.remove(&38);
    assert_eq!(g.step(&w, 3).status, GiveStatus::Done);
}

#[test]
fn a_refused_give_ends_not_taken() {
    let w = world(2.0);
    let mut g = Give::new(&w, 7, 36, How::Hand, 0);
    g.step(&w, 0);
    g.step(&w, 1);
    let late = plan::give::GIVE_TICKS + 1;
    assert_eq!(
        g.step(&w, late).status,
        GiveStatus::Failed(GiveFailure::NotTaken)
    );
}

#[test]
fn a_far_right_click_and_a_mob_gone_end_it() {
    let w = world(6.0);
    let mut g = Give::new(&w, 7, 36, How::Hand, 0);
    g.step(&w, 0);
    assert_eq!(
        g.step(&w, 1).status,
        GiveStatus::Failed(GiveFailure::OutOfReach)
    );
    let mut g = Give::new(&w, 99, 36, How::Hand, 0);
    assert_eq!(g.step(&w, 0).status, GiveStatus::Failed(GiveFailure::Gone));
    let mut g = Give::new(&w, 7, 20, How::Hand, 0);
    assert_eq!(
        g.step(&w, 0).status,
        GiveStatus::Failed(GiveFailure::Missing)
    );
}
