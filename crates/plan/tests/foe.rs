//! Blaze wall 15 (race 45102450333, lane 5): a spider in a pit 4.5 under the eye was fought 96
//! times, never struck and never striking. A foe a fight never struck nor was hurt by waits.

use data::EntityKind;
use plan::defend::foe;
use plan::make::{Goals, Table};
use protocol::S2c;
use world::{Event, World};

fn rules() -> plan::make::SurvivalRules {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let goals: Goals = toml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    Table::new(&goals).unwrap().survival
}

fn spider_beside() -> World {
    let mut w = ground();
    w.body = Some(physics::Body {
        pos: [0.5, 0.0, 0.5],
        ..physics::Body::default()
    });
    w.step(&Event::Packet(S2c::AddEntity {
        id: 95,
        uuid: [0; 16],
        kind: EntityKind::Spider.id(),
        x: 3.0,
        y: 0.0,
        z: 0.5,
        velocity: [0.0; 3],
    }));
    w
}

#[test]
fn a_spider_within_reach_is_answered_unless_ignored() {
    let r = rules();
    let w = spider_beside();
    assert_eq!(foe(&w, &r, &[]), Some((95, EntityKind::Spider)));
    assert_eq!(
        foe(&w, &r, &[95]),
        None,
        "an ignored spider that never hit waits"
    );
}

fn zombie_in_reach(health: f32) -> World {
    let mut w = ground();
    w.body = Some(physics::Body {
        pos: [0.5, 0.0, 0.5],
        ..physics::Body::default()
    });
    w.step(&Event::Packet(S2c::AddEntity {
        id: 7,
        uuid: [0; 16],
        kind: EntityKind::Zombie.id(),
        x: 2.5,
        y: 0.0,
        z: 0.5,
        velocity: [0.0; 3],
    }));
    w.step(&Event::Packet(S2c::SetHealth {
        health,
        food: 20,
        saturation: 0.0,
    }));
    w
}

/// Never fight under danger health (overworld-leg wall 1): a retreat under the line sends no
/// swing at the zombie in its face; the same retreat with its health back over the line does.
#[test]
fn a_retreat_strikes_only_over_the_danger_line() {
    use plan::defend::{Defend, Stance};
    let r = rules();
    let hurt = zombie_in_reach(6.0);
    let mut d = Defend::new(&hurt, 7, EntityKind::Zombie, &r, 0);
    assert_eq!(d.stance, Stance::Retreat);
    for tick in 1..=60 {
        let (_, act, _) = d.step(&hurt, &r, tick);
        assert!(act.is_none(), "an act under the danger line: {act:?}");
    }
    assert_eq!(d.swings, 0);
    let well = zombie_in_reach(20.0);
    for tick in 61..=120 {
        d.step(&well, &r, tick);
    }
    assert_eq!(d.stance, Stance::Retreat);
    assert!(d.swings >= 1, "a retreat over the line never struck");
}

fn beside(kind: EntityKind, at: f64) -> World {
    let mut w = ground();
    w.body = Some(physics::Body {
        pos: [0.5, 0.0, 0.5],
        ..physics::Body::default()
    });
    w.step(&Event::Packet(S2c::AddEntity {
        id: 118,
        uuid: [0; 16],
        kind: kind.id(),
        x: at,
        y: 0.0,
        z: 0.5,
        velocity: [0.0; 3],
    }));
    w
}

/// Spawner wall 1 (race 45334573113, lanes 0 and 2): two armoured bots backed away from a wither
/// skeleton for 700 and 900 ticks, it walked as fast as they did, and both died with no swing.
/// One within reach is fought, as a zombie is; the danger line still backs away. A creeper is
/// backed away from, from farther out, as before.
#[test]
fn a_wither_skeleton_within_reach_is_fought() {
    use plan::defend::{Defend, Stance};
    let r = rules();
    let mut w = beside(EntityKind::WitherSkeleton, 3.5);
    w.player.health = Some(20.0);
    assert_eq!(foe(&w, &r, &[]), Some((118, EntityKind::WitherSkeleton)));
    let d = Defend::new(&w, 118, EntityKind::WitherSkeleton, &r, 0);
    assert_eq!(d.stance, Stance::Fight);
    w.player.health = Some(r.danger_health);
    let d = Defend::new(&w, 118, EntityKind::WitherSkeleton, &r, 0);
    assert_eq!(
        d.stance,
        Stance::Retreat,
        "never a fight at the danger line"
    );
    // Beyond the defence radius it is left alone: no retreat from 8 blocks.
    let far = beside(EntityKind::WitherSkeleton, 7.5);
    assert_eq!(foe(&far, &r, &[]), None);
    let mut c = beside(EntityKind::Creeper, 7.5);
    c.player.health = Some(20.0);
    assert_eq!(foe(&c, &r, &[]), Some((118, EntityKind::Creeper)));
    let d = Defend::new(&c, 118, EntityKind::Creeper, &r, 0);
    assert_eq!(d.stance, Stance::Retreat);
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

fn standing() -> World {
    let mut w = ground();
    w.body = Some(physics::Body {
        pos: [0.5, 0.0, 0.5],
        ..physics::Body::default()
    });
    w
}

/// Blaze-fight wall 6 (race 45337951964): a defend held on a blaze 10 blocks off turns to the
/// wither skeleton that comes within `defend_radius`; a zombified piglin that has not hit is not
/// turned to, and with nothing near there is nothing to turn to.
#[test]
fn a_melee_foe_in_reach_presses_a_defend_on_a_far_shooter() {
    let r = rules();
    let mut w = standing();
    add(&mut w, 7, EntityKind::Blaze, [10.5, 1.0, 0.5]);
    assert_eq!(plan::defend::pressing(&w, &r, 7), None);
    add(&mut w, 8, EntityKind::ZombifiedPiglin, [2.5, 0.0, 0.5]);
    assert_eq!(
        plan::defend::pressing(&w, &r, 7),
        None,
        "a neutral mob waits"
    );
    add(&mut w, 9, EntityKind::WitherSkeleton, [3.5, 0.0, 0.5]);
    assert_eq!(
        plan::defend::pressing(&w, &r, 7),
        Some((9, EntityKind::WitherSkeleton))
    );
}

/// The same race: a blaze 18.9 over the eye was taken as the foe. A shooter whose feet are more
/// than a strike's reach over the eye is not gone after; one at the bot's height is.
#[test]
fn a_shooter_far_overhead_is_not_gone_after() {
    let r = rules();
    let mut w = standing();
    w.player.health = Some(20.0);
    add(&mut w, 7, EntityKind::Blaze, [6.5, 12.0, 0.5]);
    assert_eq!(foe(&w, &r, &[]), None);
    add(&mut w, 8, EntityKind::Blaze, [8.5, 1.0, 0.5]);
    assert_eq!(foe(&w, &r, &[]), Some((8, EntityKind::Blaze)));
}

/// Blaze-fight wall 7: a fireball whose line passes within 1.5 blocks of the body's middle is
/// stepped out of, away from the line; one passing 2 blocks off, or flying away, is left; one
/// with no velocity yet is taken to fly at the body.
#[test]
fn a_fireball_s_line_is_stepped_out_of() {
    use plan::defend::dodge_side;
    let mid = [0.5, 64.9, 0.5];
    let west = Some([-1.0, 0.0, 0.0]);
    // Its line a block south (+z) of the body: step north.
    let s = dodge_side(mid, [10.5, 64.9, 1.5], west).expect("a dodge");
    assert!(s[1] < -0.9 && s[0].abs() < 0.1, "{s:?}");
    // Two blocks off: no dodge.
    assert_eq!(dodge_side(mid, [10.5, 64.9, 2.5], west), None);
    // Flying away: no dodge.
    assert_eq!(
        dodge_side(mid, [10.5, 64.9, 0.5], Some([1.0, 0.0, 0.0])),
        None
    );
    // Dead on: a step across its heading.
    let s = dodge_side(mid, [10.5, 64.9, 0.5], west).expect("a dodge");
    assert!(s[0].abs() < 0.1 && s[1].abs() > 0.9, "{s:?}");
    // No velocity yet: as dead on.
    let s = dodge_side(mid, [10.5, 64.9, 0.5], None).expect("a dodge");
    assert!(s[0].abs() < 0.1 && s[1].abs() > 0.9, "{s:?}");
}

/// Spawner wall 7 and blaze-fight wall 13: with nothing to heal with (no food held, the food bar
/// under 18) a retreat to cover leads to no rest, so a blaze at 9 to 13 health is fought, and only
/// the danger line backs away. With food held the line of 13 stands.
#[test]
fn with_nothing_to_heal_with_the_blaze_line_is_the_danger_line() {
    use plan::defend::{Defend, Stance, retreat_line};
    let r = rules();
    let mut w = beside(EntityKind::Blaze, 3.5);
    w.player.health = Some(11.0);
    w.player.food = Some(17);
    assert_eq!(retreat_line(&w, &r), r.danger_health);
    let d = Defend::new(&w, 118, EntityKind::Blaze, &r, 0);
    assert_eq!(d.stance, Stance::Fight, "on with what it has");
    w.player.health = Some(r.danger_health);
    let d = Defend::new(&w, 118, EntityKind::Blaze, &r, 0);
    assert_eq!(d.stance, Stance::Retreat, "never under the danger line");
    w.player.health = Some(11.0);
    w.player.food = Some(18);
    assert_eq!(retreat_line(&w, &r), r.shooter_retreat_health);
    let d = Defend::new(&w, 118, EntityKind::Blaze, &r, 0);
    assert_eq!(d.stance, Stance::Retreat, "the food bar heals: to cover");
}

/// Review of bba8161: a blaze left alone after a fight that landed nothing (ignored for 600
/// ticks) stood in touch with no defend. One within `KEEP_OFF` is answered, ignored or not; one
/// farther off still waits.
#[test]
fn an_ignored_blaze_in_touch_is_answered() {
    let r = rules();
    let mut w = beside(EntityKind::Blaze, 2.0);
    w.player.health = Some(20.0);
    assert_eq!(foe(&w, &r, &[118]), Some((118, EntityKind::Blaze)));
    let w = beside(EntityKind::Blaze, 4.0);
    assert_eq!(foe(&w, &r, &[118]), None, "out of touch it waits");
}

/// Wall 17 (race 47298622476, b00 and b02): with the brewing wanted the spawner task stays for 9
/// rods, but a blaze was left alone from 7, and the bots stood 2,160 and 5,600 ticks among
/// blazes they no longer fought. A blaze is fought until the rods wanted (`rods_wanted`) are held.
#[test]
fn a_blaze_is_fought_until_the_rods_wanted_are_held() {
    use plan::defend::{Defend, DefendStatus};
    let mut r = rules();
    let mut w = beside(EntityKind::Blaze, 3.5);
    w.player.health = Some(20.0);
    w.inventory
        .slots
        .insert(36, (data::ItemKind::BlazeRod, plan::RODS_WANTED));
    assert_eq!(r.rods_wanted, plan::RODS_WANTED);
    let mut d = Defend::new(&w, 118, EntityKind::Blaze, &r, 0);
    assert!(
        matches!(d.step(&w, &r, 0).2, DefendStatus::Done),
        "held: left"
    );
    r.rods_wanted = plan::RODS_WANTED + 2;
    let mut d = Defend::new(&w, 118, EntityKind::Blaze, &r, 0);
    assert!(
        matches!(d.step(&w, &r, 0).2, DefendStatus::Running),
        "two short of the brewing's: fought on"
    );
}

/// Wall 17, the leave walk: b00 and b02 walked off with blazes 0.5 to 2 blocks away, every one
/// left alone with the rods held, and burned from 20 to 0 in 120 ticks. A blaze in touch is
/// answered and struck with the rods held; one out of touch is still left.
#[test]
fn with_the_rods_held_a_blaze_in_touch_is_struck() {
    use plan::defend::{Defend, DefendStatus};
    let r = rules();
    let mut w = beside(EntityKind::Blaze, 2.0);
    w.player.health = Some(20.0);
    w.inventory
        .slots
        .insert(36, (data::ItemKind::BlazeRod, plan::RODS_WANTED));
    assert_eq!(foe(&w, &r, &[118]), Some((118, EntityKind::Blaze)));
    let mut d = Defend::new(&w, 118, EntityKind::Blaze, &r, 0);
    assert!(matches!(d.step(&w, &r, 0).2, DefendStatus::Running));
    assert!(d.touch_after_rods, "noted");
    let w = beside(EntityKind::Blaze, 4.0);
    assert_eq!(foe(&w, &r, &[118]), None, "out of touch: left");
}

// >>> sight (issue 76): the foes stand in a held world, open air over stone, so the sight rule
// judges them as it would in a race (an entity is a target only when seen).
/// Stone under y 0, open air from y 0 up, 5 by 5 chunk columns round the origin.
fn ground() -> World {
    use protocol::chunk::{Column, Paletted, Section};
    let state = |k: data::BlockKind| k.info().map(|i| i.default_state).unwrap_or(0);
    let section = |k: data::BlockKind| Section {
        block_count: if k == data::BlockKind::Air { 0 } else { 4096 },
        fluid_count: 0,
        blocks: Paletted::Single(state(k)),
        biomes: Paletted::Single(0),
    };
    let mut w = World::new();
    w.step(&Event::Packet(S2c::Login {
        entity_id: 1,
        view_distance: 8,
        simulation_distance: 3,
        dimension_type: 0,
        dimension: "minecraft:overworld".to_owned(),
        game_type: 0,
    }));
    let mut sections = vec![section(data::BlockKind::Stone); 4];
    sections.extend(std::iter::repeat_n(section(data::BlockKind::Air), 20));
    let col = std::sync::Arc::new(Column {
        min_y: -64,
        sections,
    });
    for x in -2..=2 {
        for z in -2..=2 {
            w.step(&Event::Packet(S2c::LevelChunkWithLight {
                x,
                z,
                column: std::sync::Arc::clone(&col),
            }));
        }
    }
    w
}
// <<< sight

/// gen-g4 wall 16 (docs/problems/fortress-search.md, race 47292172752): after a "no way to" a
/// blaze, every blaze out of a strike's reach waits, so ten under a ledge no longer cut the dig
/// to the deck in turn; a blaze in reach is still the foe.
#[test]
fn after_no_way_the_kind_out_of_reach_waits_and_one_in_reach_is_fought() {
    let r = rules();
    let mut w = standing();
    add(&mut w, 7, EntityKind::Blaze, [2.5, -3.5, 0.5]);
    add(&mut w, 9, EntityKind::Blaze, [0.5, -4.0, 2.5]);
    let held = plan::defend::out_of_reach_of_kind(&w, EntityKind::Blaze);
    assert_eq!(held, vec![7, 9]);
    assert_eq!(foe(&w, &r, &held), None);
    add(&mut w, 8, EntityKind::Blaze, [1.5, 0.0, 0.5]);
    let held = plan::defend::out_of_reach_of_kind(&w, EntityKind::Blaze);
    assert_eq!(held, vec![7, 9]);
    assert_eq!(foe(&w, &r, &held), Some((8, EntityKind::Blaze)));
}

/// fx-late (#197): the last-resort shaft off a ledge every heading was refused on digs plain rock
/// only, never over a falling block or a fluid, and stops at its cap.
#[test]
fn the_boxed_shaft_digs_rock_over_no_gravel_or_fluid() {
    use data::BlockKind as K;
    use plan::{BOXED_SHAFT_MAX, shaft_cell_ok};
    assert!(shaft_cell_ok(Some(K::Stone), Some(K::Stone), 0));
    assert!(shaft_cell_ok(Some(K::Granite), Some(K::Air), 3));
    assert!(
        !shaft_cell_ok(Some(K::Stone), Some(K::Gravel), 0),
        "gravel under it"
    );
    assert!(!shaft_cell_ok(Some(K::Stone), Some(K::Sand), 0));
    assert!(!shaft_cell_ok(Some(K::Stone), Some(K::Lava), 0));
    assert!(
        !shaft_cell_ok(Some(K::Gravel), Some(K::Stone), 0),
        "not rock"
    );
    assert!(!shaft_cell_ok(Some(K::Dirt), Some(K::Stone), 0));
    assert!(!shaft_cell_ok(
        Some(K::Stone),
        Some(K::Stone),
        BOXED_SHAFT_MAX
    ));
}

/// #312 (race 48512471783: 2 of 8 bots killed by hoglins, three more hurt by them): a hoglin hits
/// for about 5 and chases faster than a retreat runs, so it is a never-fought kind like the
/// creeper: the defend backs away from it within `flee_radius` and never trades blows (the old
/// `danger_health` of 8 was two zombie hits).
#[test]
fn a_hoglin_is_never_fought() {
    let r = rules();
    assert!(r.never_fight.contains(&EntityKind::Hoglin));
    let mut w = standing();
    w.player.health = Some(20.0);
    add(&mut w, 9, EntityKind::Hoglin, [5.5, 0.0, 0.5]);
    let (id, d) = plan::defend::never_fight_near(&w, &r).expect("a hoglin near");
    assert_eq!(id, 9);
    assert!(d <= r.flee_radius, "{d}");
}

/// The shut-out's pick (config/footwork.toml [[kinds]] shut_out_within, [swarm] shut_out): one
/// seen wither skeleton within its radius, never another kind, never unseen, never with the
/// switch off.
#[test]
fn a_seen_wither_skeleton_within_its_radius_is_shut_out() {
    use plan::footwork::{FootRules, shut_out_of, shut_out_radius};
    let off = FootRules::compiled().unwrap();
    assert!(!off.swarm.shut_out, "the switch ships off");
    let mut on = off.clone();
    on.swarm.shut_out = true;
    let r = shut_out_radius(&on, EntityKind::WitherSkeleton).expect("the wither skeleton's row");
    assert_eq!(shut_out_radius(&off, EntityKind::WitherSkeleton), None);
    assert_eq!(shut_out_radius(&on, EntityKind::Zombie), None);
    let near = beside(EntityKind::WitherSkeleton, r - 1.0);
    let picked = shut_out_of(&near, &on, &|_| true);
    assert_eq!(
        picked.map(|(_, id, k)| (id, k)),
        Some((118, EntityKind::WitherSkeleton))
    );
    assert_eq!(
        shut_out_of(&near, &on, &|_| false),
        None,
        "an unseen one is not answered"
    );
    assert_eq!(shut_out_of(&near, &off, &|_| true), None, "the switch off");
    let far = beside(EntityKind::WitherSkeleton, r + 2.0);
    assert_eq!(shut_out_of(&far, &on, &|_| true), None, "past its radius");
    let zombie = beside(EntityKind::Zombie, 3.0);
    assert_eq!(
        shut_out_of(&zombie, &on, &|_| true),
        None,
        "a kind with no row"
    );
}
