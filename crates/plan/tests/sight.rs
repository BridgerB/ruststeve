//! The sight rule (issue 76): an entity is a target only when seen (`plan::seen::entity_seen`),
//! the same rule as the blocks' (brain/ruststeve/decisions/strict-no-xray.md). On hand-built
//! worlds: stone from y 0 to 63, air over it, the bot on the surface at (0.5, 64, 0.5); a mob or
//! item sealed in a cave carved in the stone is refused by every picker, the same one on the
//! surface or down an open shaft is taken; the bot's own drop that fell into a sealed cell is
//! still collected (an own act is known).

use std::sync::Arc;

use data::{BlockKind, EntityKind, ItemKind};
use plan::{Aim, Plan, seen};
use protocol::S2c;
use protocol::chunk::{Column, Paletted, Section};
use world::{Event, World};

fn state(k: BlockKind) -> u32 {
    k.info().map(|i| i.default_state).unwrap_or(0)
}

fn section(k: BlockKind) -> Section {
    Section {
        block_count: if k == BlockKind::Air { 0 } else { 4096 },
        fluid_count: 0,
        blocks: Paletted::Single(state(k)),
        biomes: Paletted::Single(0),
    }
}

fn set(w: &mut World, c: (i32, i32, i32), k: BlockKind) {
    w.step(&Event::Packet(S2c::BlockUpdate {
        pos: c,
        state: state(k),
    }));
}

const FEET: [f64; 3] = [0.5, 64.0, 0.5];

fn world() -> World {
    let mut w = World::new();
    w.step(&Event::Packet(S2c::Login {
        entity_id: 1,
        view_distance: 8,
        simulation_distance: 3,
        dimension_type: 0,
        dimension: "minecraft:overworld".to_owned(),
        game_type: 0,
    }));
    let mut sections = vec![section(BlockKind::Stone); 4];
    sections.extend(std::iter::repeat_n(section(BlockKind::Air), 12));
    let col = Arc::new(Column { min_y: 0, sections });
    for x in -2..=2 {
        for z in -2..=2 {
            w.step(&Event::Packet(S2c::LevelChunkWithLight {
                x,
                z,
                column: Arc::clone(&col),
            }));
        }
    }
    w.body = Some(physics::Body {
        pos: FEET,
        on_ground: true,
        ..physics::Body::default()
    });
    w.player.pos = Some(FEET);
    w.player.health = Some(20.0);
    w.player.food = Some(20);
    w.inventory.slots.insert(36, (ItemKind::IronSword, 1));
    w
}

fn add(w: &mut World, id: i32, kind: EntityKind, at: [f64; 3]) {
    w.step(&Event::Packet(S2c::AddEntity {
        id,
        uuid: [0; 16],
        kind: kind.id(),
        x: at[0],
        y: at[1],
        z: at[2],
        velocity: [0.0; 3],
    }));
}

fn item(w: &mut World, id: i32, k: ItemKind, at: [f64; 3]) {
    add(w, id, EntityKind::Item, at);
    w.step(&Event::Packet(S2c::SetEntityData {
        id,
        entries: vec![(
            8,
            protocol::metadata::MetaValue::Item(protocol::slot::Slot::item(k.id(), 1)),
        )],
    }));
}

/// A cave two high carved at (x, y, z) and (x, y + 1, z), sealed in the stone.
fn cave(w: &mut World, (x, y, z): (i32, i32, i32)) -> [f64; 3] {
    set(w, (x, y, z), BlockKind::Air);
    set(w, (x, y + 1, z), BlockKind::Air);
    [f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5]
}

/// The cave opened to the sky by a shaft over it.
fn open_shaft(w: &mut World, (x, y, z): (i32, i32, i32)) {
    for yy in (y + 2)..64 {
        set(w, (x, yy, z), BlockKind::Air);
    }
}

fn table() -> Arc<plan::make::Table> {
    let goals: plan::make::Goals =
        toml::from_str(include_str!("../../../config/goals.toml")).unwrap();
    Arc::new(plan::make::Table::new(&goals).unwrap())
}

fn rules() -> plan::make::SurvivalRules {
    table().survival.clone()
}

fn notes(p: &Plan) -> Vec<String> {
    p.events.iter().map(|e| e.what.clone()).collect()
}

#[test]
fn a_mob_sealed_in_a_cave_is_unseen_and_one_on_the_surface_or_down_a_shaft_is_seen() {
    let mut w = world();
    let deep = cave(&mut w, (6, 40, 0));
    add(&mut w, 50, EntityKind::Spider, deep);
    add(&mut w, 51, EntityKind::Spider, [6.5, 64.0, 0.5]);
    assert!(!seen::entity_id_seen(&w, 50), "sealed 24 under the feet");
    assert!(seen::entity_id_seen(&w, 51), "on the surface 6 off");
    open_shaft(&mut w, (6, 40, 0));
    assert!(seen::entity_id_seen(&w, 50), "down an open shaft");
    assert!(
        !seen::entity_id_seen(&w, 99),
        "a mob the world does not hold"
    );
}

#[test]
fn the_food_hunt_never_chooses_a_sealed_animal_and_notes_it_once() {
    let r = rules();
    let mut w = world();
    let deep = cave(&mut w, (5, 50, 0));
    add(&mut w, 60, EntityKind::Cow, deep);
    let prey = plan::hunt::prey(&w, &r, 48.0, &[]);
    assert!(prey.iter().all(|(id, _)| *id != 60), "{prey:?}");
    add(&mut w, 61, EntityKind::Cow, [8.5, 64.0, 0.5]);
    let prey = plan::hunt::prey(&w, &r, 48.0, &[]);
    assert_eq!(prey.first().map(|x| x.0), Some(61), "{prey:?}");
    // The note, once per entity.
    let mut p = Plan::with_table(Aim::Race, table());
    p.note_unseen(&w, 100, 48.0, "prey", &|e| e.kind == EntityKind::Cow);
    p.note_unseen(&w, 120, 48.0, "prey", &|e| e.kind == EntityKind::Cow);
    let n: Vec<String> = notes(&p)
        .into_iter()
        .filter(|x| x.starts_with("not in sight, never a target"))
        .collect();
    assert_eq!(n, vec!["not in sight, never a target: Cow 60".to_owned()]);
}

#[test]
fn the_defend_never_chooses_a_sealed_foe_out_of_reach_and_takes_a_seen_one() {
    let r = rules();
    let mut w = world();
    // Within defend_radius 4 (3.3 off) but sealed and out of a strike's reach (4.8 from the eye).
    let deep = cave(&mut w, (1, 61, 1));
    add(&mut w, 70, EntityKind::Zombie, deep);
    let c71 = cave(&mut w, (-6, 56, 0));
    add(&mut w, 71, EntityKind::Skeleton, c71);
    let foe = plan::defend::foe_except(&w, &r, &[], &[]);
    assert!(foe.is_none(), "sealed foes chosen: {foe:?}");
    add(&mut w, 72, EntityKind::Zombie, [3.5, 64.0, 0.5]);
    let foe = plan::defend::foe_except(&w, &r, &[], &[]);
    assert_eq!(foe.map(|f| f.0), Some(72));
}

#[test]
fn an_enderman_sealed_in_a_cave_is_never_a_target_and_one_in_the_open_is() {
    let mut w = world();
    let c80 = cave(&mut w, (8, 40, 8));
    add(&mut w, 80, EntityKind::Enderman, c80);
    add(&mut w, 81, EntityKind::Enderman, [10.5, 64.0, 10.5]);
    assert!(!seen::entity_id_seen(&w, 80));
    assert!(seen::entity_id_seen(&w, 81));
}

#[test]
fn an_item_sealed_away_is_unseen_but_the_bots_own_drop_fallen_in_is_still_collected() {
    // A stranger's string sealed in a cave: never walked to.
    let mut w = world();
    let c90 = cave(&mut w, (3, 45, 3));
    item(&mut w, 90, ItemKind::String, c90);
    assert!(!seen::entity_id_seen(&w, 90));
    // The bot's own dig: the block beside its feet broken, its drop fallen into a sealed cell
    // under it (a mine falling in). Known as the bot's own act: collected.
    let mut w = world();
    let target = (1, 63, 0);
    let mut d = plan::dig::Dig::new(&w, target, 0);
    assert_eq!(d.drop, Some(ItemKind::Cobblestone));
    set(&mut w, target, BlockKind::Air);
    d.tries = 1;
    // One cell sealed in the stone 2.7 from the broken block's centre (the dig's DROP_RANGE 3).
    set(&mut w, (2, 61, 0), BlockKind::Air);
    let fell = [2.5, 61.0, 0.5];
    item(&mut w, 91, ItemKind::Cobblestone, fell);
    assert!(!seen::entity_id_seen(&w, 91), "the drop is out of sight");
    let _ = d.step(&w, 10);
    let _ = d.step(&w, 11);
    assert_eq!(d.drop_id, Some(91), "the own drop is still taken");
}

#[test]
fn no_picker_ever_returns_an_entity_sealed_from_the_bots_sight() {
    // The guard sweep (as gen-xray's for the blocks): sealed caves at many places round the bot,
    // a mob of every picked kind in each; no picker returns one.
    let r = rules();
    let kinds = [
        EntityKind::Cow,
        EntityKind::Pig,
        EntityKind::Chicken,
        EntityKind::Sheep,
        EntityKind::Zombie,
        EntityKind::Skeleton,
        EntityKind::Spider,
        EntityKind::Blaze,
        EntityKind::Enderman,
    ];
    let mut id = 100;
    for (i, &(x, y, z)) in [
        (4, 58, 0),
        (-5, 50, 3),
        (0, 40, -6),
        (9, 30, 9),
        (-9, 55, -2),
    ]
    .iter()
    .enumerate()
    {
        let mut w = world();
        let at = cave(&mut w, (x, y, z));
        let mut ids = Vec::new();
        for (j, k) in kinds.iter().enumerate() {
            let _ = j;
            let off = at;
            add(&mut w, id, *k, off);
            ids.push(id);
            id += 1;
        }
        for &e in &ids {
            assert!(!seen::entity_id_seen(&w, e), "cave {i}: {e} seen");
        }
        let prey = plan::hunt::prey(&w, &r, 64.0, &[]);
        assert!(
            prey.iter().all(|(e, _)| !ids.contains(e)),
            "cave {i}: prey {prey:?}"
        );
        let foe = plan::defend::foe_except(&w, &r, &[], &[]);
        assert!(
            foe.is_none_or(|(e, _)| !ids.contains(&e)),
            "cave {i}: foe {foe:?}"
        );
        let press = plan::defend::pressing(&w, &r, -1);
        assert!(
            press.is_none_or(|(e, _)| !ids.contains(&e)),
            "cave {i}: pressing {press:?}"
        );
    }
}

#[test]
fn hearing_is_config_seen_toml() {
    let t: toml::Table = toml::from_str(include_str!("../../../config/seen.toml")).unwrap();
    let h = t
        .get("entity")
        .and_then(|v| v.get("hearing"))
        .and_then(|v| v.as_float());
    assert_eq!(h, Some(seen::HEARING));
}

#[test]
fn the_own_drop_fallen_past_the_dig_range_is_followed() {
    // Issue 72 (race 46945164524, rs-l00-b13 at 560): a log over a pit drops down it, out of
    // the dig's DROP_RANGE 3 from the block's centre. The collect follows its own drop by its
    // entity and walks to it; before, it lost the drop and stood its 300 ticks (`Uncollected`).
    // The log at head height beside the feet (y 64), the pit under it 3 deep (a fall the walker
    // takes: path::MAX_FALL).
    let mut w = world();
    let target = (1, 65, 0);
    set(&mut w, target, BlockKind::OakLog);
    for y in 61..64 {
        set(&mut w, (1, y, 0), BlockKind::Air);
    }
    let mut d = plan::dig::Dig::new(&w, target, 0);
    assert_eq!(d.drop, Some(ItemKind::OakLog));
    set(&mut w, target, BlockKind::Air);
    d.tries = 1;
    item(&mut w, 92, ItemKind::OakLog, [1.5, 65.25, 0.5]);
    let _ = d.step(&w, 10);
    let _ = d.step(&w, 11);
    assert_eq!(d.drop_id, Some(92), "the drop is the dig's own");
    // Fallen to the pit's floor: 4.5 from the block's centre.
    let fell = [1.5, 61.0, 0.5];
    item(&mut w, 92, ItemKind::OakLog, fell);
    for t in 12..60 {
        let (_, _, status) = d.step(&w, t);
        assert_eq!(status, plan::dig::DigStatus::Running, "tick {t}");
    }
    assert!(d.followed, "the follow is counted");
    assert_eq!(d.drop_seen, Some(fell));
    match &d.stage {
        plan::dig::DigStage::Collect { walk: Some(wk), .. } => assert_eq!(wk.target, (1, 61, 0)),
        other => panic!("no walk to the fallen drop: {other:?}"),
    }
}

/// Race 47231802983 (G3 pocket): skeletons 13 under a bare-handed bot, seen down the drop
/// beside it with no safe step toward them, cut its stairs out every 100 to 180 ticks with a
/// defend that gave up "no way" at once. Such a shooter is left (and said); one on the bot's own
/// level is still answered.
#[test]
fn a_shooter_far_under_the_feet_with_no_step_down_is_left_and_one_level_is_taken() {
    let r = rules();
    let mut w = world();
    let pit = cave(&mut w, (2, 50, 0));
    open_shaft(&mut w, (2, 50, 0));
    add(&mut w, 90, EntityKind::Skeleton, pit);
    assert!(seen::entity_id_seen(&w, 90), "seen down the shaft");
    let foe = plan::defend::foe_except(&w, &r, &[], &[]);
    assert!(foe.is_none(), "a shooter 14 under with no step: {foe:?}");
    let left = plan::defend::shooter_left_under(&w, &r, &[]);
    assert_eq!(left.map(|l| l.0), Some(90), "{left:?}");
    add(&mut w, 91, EntityKind::Skeleton, [-9.5, 64.0, 0.5]);
    let foe = plan::defend::foe_except(&w, &r, &[], &[]);
    assert_eq!(foe.map(|f| f.0), Some(91));
}

/// G3 (race 47267285102 lane 2 rs-l02-b09): a bot boxed where it spawned takes the highest seen
/// place to stand over its feet as the stairs' target; nothing over it, nothing.
#[test]
fn the_highest_seen_ledge_over_a_boxed_bot_is_the_rim_of_its_shaft() {
    let mut w = world();
    for y in 60..64 {
        set(&mut w, (0, y, 0), BlockKind::Air);
    }
    w.body = Some(physics::Body {
        pos: [0.5, 60.0, 0.5],
        on_ground: true,
        ..physics::Body::default()
    });
    let ledge = plan::seen_ledge_over(&w, (0, 60, 0));
    assert!(ledge.is_some_and(|c| c.1 == 64), "{ledge:?}");
    let flat = world();
    assert_eq!(plan::seen_ledge_over(&flat, (0, 64, 0)), None);
}
