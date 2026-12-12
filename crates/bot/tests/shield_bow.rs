//! #168 (docs/problems/shield.md wall 5): the shield against a skeleton's bow, on a hand-built
//! world: up on the shooter's line of sight while the defend is against one, the tick's way
//! walked behind it, and down for the strike once the shooter is in reach.

use data::{BlockKind, EntityKind, ItemKind};
use plan::shield::{self, Duty, Shield, ThreatKind};
use protocol::S2c;
use sim::{Config, Sim, flat_world};
use world::{Act, Event, World};

const CONFIG: Config = Config {
    view_distance: 2,
    simulation_distance: 2,
    peaceful: true,
};

const FREE: Duty = Duty {
    free: true,
    placing: false,
    striking: None,
    guard: None,
};

fn state(k: BlockKind) -> u32 {
    k.info().unwrap().default_state
}

/// The bot at (0.5, 64, 0.5) on a flat floor at y 63; `wall`: a wall four high at x 4, east of
/// it.
fn floor(wall: bool) -> World {
    let mut m = flat_world(2, 63).unwrap();
    if wall {
        for y in 64..=67 {
            for z in -3..=3 {
                m.set_block(4, y, z, state(BlockKind::Stone)).unwrap();
            }
        }
    }
    let mut w = bot::lockstep::run(Sim::new(CONFIG, m), "rs-sb", 1, 30, 20, |_, _| {
        physics::Controls::default()
    })
    .world;
    w.inventory
        .slots
        .insert(shield::OFF_HAND, (ItemKind::Shield, 1));
    w
}

fn add(w: &mut World, id: i32, kind: EntityKind, pos: [f64; 3]) {
    w.step(&Event::Packet(S2c::AddEntity {
        id,
        uuid: [0; 16],
        kind: kind.id(),
        x: pos[0],
        y: pos[1],
        z: pos[2],
        velocity: [0.0; 3],
    }));
}

fn yaw_near(got: f64, want: f64) -> bool {
    let d = (got - want).rem_euclid(360.0);
    d.min(360.0 - d) < 1.0
}

#[test]
fn a_bow_shooter_is_a_threat_only_in_range_and_in_sight() {
    let mut w = floor(false);
    assert!(shield::shooters(&w).is_empty(), "no mob");
    add(&mut w, 7, EntityKind::Skeleton, [8.5, 64.0, 0.5]);
    let t = shield::shooters(&w);
    assert_eq!(t.len(), 1);
    assert_eq!((t[0].id, t[0].kind), (7, ThreatKind::Shooter));
    // Not what `threats` names: a shooter counts only while the defend is against one.
    assert!(shield::threats(&w).is_empty());
    // Past its bow's range.
    w.entities.get_mut(&7).unwrap().pos = [0.5, 64.0, 20.5];
    assert!(shield::shooters(&w).is_empty(), "20 blocks off");
    // A zombie is no bow shooter.
    add(&mut w, 8, EntityKind::Zombie, [6.5, 64.0, 0.5]);
    assert!(shield::shooters(&w).is_empty(), "a zombie");
    // Behind a wall: no line, no threat.
    let mut walled = floor(true);
    add(&mut walled, 7, EntityKind::Skeleton, [8.5, 64.0, 0.5]);
    assert!(shield::shooters(&walled).is_empty(), "behind a wall");
}

#[test]
fn the_shield_goes_up_on_the_shooters_sight_and_down_for_the_strike() {
    let mut w = floor(false);
    add(&mut w, 7, EntityKind::Skeleton, [8.5, 64.0, 0.5]);
    // The defend is not against a bow: nothing.
    let mut s = Shield::default();
    let idle = s.step(&w, 100, &FREE);
    assert_eq!((idle.yaw, idle.act.clone()), (None, None), "{idle:?}");
    // Against a bow: up at once, toward it (east is yaw 270), the way walked behind it.
    s.against_bow = true;
    let up = s.step(&w, 101, &FREE);
    assert_eq!(up.act, Some(Act::UseOffHand));
    assert!(yaw_near(up.yaw.unwrap(), 270.0), "{:?}", up.yaw);
    assert!(up.backing);
    assert!(
        up.notes[0].starts_with("shield raised against a bow shooter in sight, 7"),
        "{:?}",
        up.notes
    );
    assert_eq!(s.bow_raises, 1);
    // Held: no second raise the next tick.
    let held = s.step(&w, 102, &FREE);
    assert_eq!(held.act, None);
    assert!(held.backing && held.yaw.is_some());
    assert_eq!((s.bow_raises, s.bow_ticks), (1, 2));
    // The shooter in the fight's reach: lowered at once for the strike.
    let strike = Duty {
        striking: Some("Skeleton 7 in reach at 2.0".to_owned()),
        ..FREE
    };
    let down = s.step(&w, 103, &strike);
    assert_eq!(down.act, Some(Act::ReleaseUse));
    assert_eq!(down.yaw, None);
    assert!(
        down.notes
            .iter()
            .any(|n| n.starts_with("shield yields to the strike: Skeleton 7")),
        "{:?}",
        down.notes
    );
    // No shield in the off hand: never raised.
    let mut bare = floor(false);
    bare.inventory.slots.remove(&shield::OFF_HAND);
    add(&mut bare, 7, EntityKind::Skeleton, [8.5, 64.0, 0.5]);
    let mut s = Shield {
        against_bow: true,
        ..Shield::default()
    };
    assert_eq!(s.step(&bare, 100, &FREE).act, None);
}

#[test]
fn a_skeleton_in_reach_of_the_fight_is_struck() {
    let goals = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let rules = bot::goals_table(goals).unwrap().survival.clone();
    let mut w = floor(false);
    add(&mut w, 7, EntityKind::Skeleton, [0.5, 64.0, 2.0]);
    let mut d = plan::defend::Defend::new(&w, 7, EntityKind::Skeleton, &rules, 100);
    d.stance = plan::defend::Stance::Fight;
    assert!(
        shield::striking(&w, &d, &rules.ranged)
            .is_some_and(|s| s.starts_with("Skeleton 7 in reach")),
        "{:?}",
        shield::striking(&w, &d, &rules.ranged)
    );
    // Out of reach: the shield stays.
    w.entities.get_mut(&7).unwrap().pos = [0.5, 64.0, 9.0];
    assert_eq!(shield::striking(&w, &d, &rules.ranged), None);
}

#[test]
fn the_ticks_way_is_walked_behind_the_shield() {
    let go = shield::SLOW_EVERY * 4;
    let walk = |yaw: f64| physics::Controls {
        forward: true,
        sprint: true,
        yaw,
        ..physics::Controls::default()
    };
    // The shooter east (yaw 270). A retreat west (yaw 90): the back key, still facing east.
    let back = shield::controls_backing(walk(90.0), 270.0, go);
    assert!(back.back && !back.forward && !back.left && !back.right);
    assert!(yaw_near(back.yaw, 270.0));
    assert!(!back.sprint, "no sprint behind a shield");
    // Closing in: forward.
    let on = shield::controls_backing(walk(270.0), 270.0, go);
    assert!(on.forward && !on.back && !on.left && !on.right);
    // South (yaw 0) is to the right of a body facing east; north (yaw 180) to its left.
    let south = shield::controls_backing(walk(0.0), 270.0, go);
    assert!(south.right && !south.left && !south.forward && !south.back);
    let north = shield::controls_backing(walk(180.0), 270.0, go);
    assert!(north.left && !north.right && !north.forward && !north.back);
    // Slowed: nothing pressed between the go ticks, the yaw held.
    let wait = shield::controls_backing(walk(90.0), 270.0, go + 1);
    assert!(!wait.back && !wait.forward && !wait.left && !wait.right && !wait.jump);
    assert!(yaw_near(wait.yaw, 270.0));
    // Standing stays standing.
    let still = shield::controls_backing(
        physics::Controls {
            yaw: 90.0,
            ..physics::Controls::default()
        },
        270.0,
        go,
    );
    assert!(!still.back && !still.forward && !still.left && !still.right);
}
