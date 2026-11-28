//! The pre-Nether bow kit (issue 76, docs/problems/bow-mobs.md wall 1) on hand-built worlds: a
//! flat grass overworld under the open sky with the `ready` kit held (iron armour and sword, both
//! buckets, flint and steel, pickaxes, logs, food), as a bot resumed from a `ready` snapshot
//! stands; the rules from the real config/goals.toml.

use std::sync::Arc;

use data::{BlockKind, EntityKind, ItemKind};
use plan::bow_kit::{self, BowKitRules, Wants};
use plan::{Aim, Plan, Task};
use protocol::S2c;
use protocol::chunk::{Column, Paletted, Section};
use world::{Event, World};

fn table() -> Arc<plan::make::Table> {
    let goals: plan::make::Goals = toml::from_str(bow_kit::GOALS_TOML).unwrap();
    Arc::new(plan::make::Table::new(&goals).unwrap())
}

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

/// Dirt from y 0 to 63, air over it, 5 by 5 chunk columns round the origin; the feet at (0.5,
/// 64, 0.5) under the open sky with the `ready` kit held, full health and food.
fn ready_world() -> World {
    let mut sections = vec![section(BlockKind::Dirt); 4];
    sections.extend(std::iter::repeat_n(section(BlockKind::Air), 12));
    let col = Arc::new(Column { min_y: 0, sections });
    let mut w = World::new();
    w.step(&Event::Packet(S2c::Login {
        entity_id: 1,
        view_distance: 8,
        simulation_distance: 3,
        dimension_type: 0,
        dimension: "minecraft:overworld".to_owned(),
        game_type: 0,
    }));
    for x in -2..=2 {
        for z in -2..=2 {
            w.step(&Event::Packet(S2c::LevelChunkWithLight {
                x,
                z,
                column: Arc::clone(&col),
            }));
        }
    }
    let kit = [
        (5, ItemKind::IronHelmet, 1),
        (6, ItemKind::IronChestplate, 1),
        (7, ItemKind::IronLeggings, 1),
        (36, ItemKind::IronSword, 1),
        (37, ItemKind::StonePickaxe, 2),
        (38, ItemKind::WaterBucket, 1),
        (39, ItemKind::Bucket, 1),
        (40, ItemKind::FlintAndSteel, 1),
        // A `ready` bot passed the clean flow's gate with `meat_stock` pieces held
        // (config/goals.toml `meat_stock = 30`, lib.rs `clean_flow`): short of it, the
        // provisioning hunt takes any animal in view first (CI 46175199180).
        (41, ItemKind::CookedBeef, 32),
        (9, ItemKind::OakLog, 16),
        (10, ItemKind::Stick, 13),
        (11, ItemKind::Gravel, 8),
        (12, ItemKind::CraftingTable, 1),
    ];
    for (slot, k, n) in kit {
        w.inventory.slots.insert(slot, (k, n));
    }
    w.held = 0;
    w.body = Some(physics::Body {
        pos: FEET,
        on_ground: true,
        ..physics::Body::default()
    });
    w.player.pos = Some(FEET);
    w.player.health = Some(20.0);
    w.player.food = Some(20);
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

fn notes(p: &Plan) -> Vec<String> {
    p.events.iter().map(|e| e.what.clone()).collect()
}

fn told(p: &Plan) -> Vec<String> {
    p.events
        .iter()
        .map(|e| format!("{}: {}", e.what, e.why))
        .collect()
}

#[test]
fn the_rules_load_from_the_real_goal_table() {
    let r = bow_kit::parse(bow_kit::GOALS_TOML).unwrap();
    assert!(r.on, "the kit runs before the Nether");
    assert_eq!(r.arrows, 16);
    assert_eq!(r.ticks, 12_000);
    assert_eq!(r.night_wait, 0, "the night is not walked");
    assert!(r.walks > 0 && r.webs > 0 && r.gravel_digs > 0);
    // The goal table itself still loads with the new table in it.
    let _ = table();
    // No `[bow_kit]`: off.
    assert!(!bow_kit::parse("").unwrap().on);
}

#[test]
fn what_the_kit_wants_from_what_is_held() {
    let r = BowKitRules {
        arrows: 16,
        ..BowKitRules::default()
    };
    let w = |bow, arrows, string, feathers, flint, gravel| {
        bow_kit::wants(&r, bow, arrows, string, feathers, flint, gravel)
    };
    let all = Wants {
        string: true,
        feathers: true,
        flint: false,
    };
    assert_eq!(w(false, 0, 0, 0, 0, 8), all, "the fortress bot's pack");
    assert_eq!(
        w(false, 0, 3, 4, 0, 8),
        Wants {
            string: false,
            feathers: false,
            flint: false
        },
        "3 string and 4 feathers make it all"
    );
    assert!(
        w(true, 4, 0, 2, 0, 0).flint,
        "feathers and no flint or gravel"
    );
    assert!(!w(true, 16, 0, 0, 0, 0).any(), "held");
    assert!(w(true, 12, 0, 0, 0, 8).feathers, "one set short");
}

#[test]
fn from_a_ready_world_a_seen_chicken_is_hunted() {
    let mut w = ready_world();
    add(&mut w, 50, EntityKind::Chicken, [10.5, 64.0, 0.5]);
    let mut p = Plan::with_table(Aim::Race, table());
    let t = p.bow_kit_task(&w, 100);
    assert!(matches!(t, Some(Task::Hunt(_))), "{t:?} {:?}", told(&p));
    let n = notes(&p);
    assert!(n.iter().any(|x| x == "bow kit: begun"), "{:?}", told(&p));
    assert!(
        n.iter()
            .any(|x| x == "bow kit: hunt Chicken 50 for feathers"),
        "{:?}",
        told(&p)
    );
}

#[test]
fn a_spider_is_not_hunted_under_danger_health() {
    let mut w = ready_world();
    add(&mut w, 51, EntityKind::Spider, [6.5, 64.0, 0.5]);
    w.player.health = Some(6.0);
    let mut p = Plan::with_table(Aim::Race, table());
    let t = p.bow_kit_task(&w, 100);
    assert!(!matches!(t, Some(Task::Hunt(_))), "{t:?} {:?}", told(&p));
}

#[test]
fn a_seen_cobweb_is_cut_for_string_and_a_buried_one_is_not() {
    // Buried: a cobweb under the dirt, no face to the air.
    let mut w = ready_world();
    set(&mut w, (4, 60, 0), BlockKind::Cobweb);
    let mut p = Plan::with_table(Aim::Race, table());
    let t = p.bow_kit_task(&w, 100);
    assert!(
        !notes(&p)
            .iter()
            .any(|x| x.starts_with("bow kit: cut Cobweb")),
        "{t:?} {:?}",
        told(&p)
    );
    // Exposed: a cobweb on the ground.
    let mut w = ready_world();
    set(&mut w, (4, 64, 0), BlockKind::Cobweb);
    let mut p = Plan::with_table(Aim::Race, table());
    let t = p.bow_kit_task(&w, 100);
    assert!(matches!(t, Some(Task::ToLog(_))), "{t:?} {:?}", told(&p));
    assert!(
        notes(&p)
            .iter()
            .any(|x| x == "bow kit: cut Cobweb at (4, 64, 0)"),
        "{:?}",
        told(&p)
    );
}

#[test]
fn the_kit_held_ends_it_with_a_note() {
    let mut w = ready_world();
    w.inventory.slots.insert(13, (ItemKind::Bow, 1));
    w.inventory.slots.insert(14, (ItemKind::Arrow, 16));
    let mut p = Plan::with_table(Aim::Race, table());
    assert!(p.bow_kit_task(&w, 100).is_none());
    assert!(
        notes(&p)
            .iter()
            .any(|x| x == "bow kit: held, bow 1, 0 string of 3, 0 feathers, arrows 16 of 16"),
        "{:?}",
        told(&p)
    );
    assert_eq!(p.bow_kit.why.as_deref(), Some("held"));
    assert!(p.bow_kit_task(&w, 101).is_none(), "over for good");
}

#[test]
fn the_clock_ends_it_and_counts_its_ticks() {
    let mut w = ready_world();
    add(&mut w, 50, EntityKind::Chicken, [10.5, 64.0, 0.5]);
    let mut p = Plan::with_table(Aim::Race, table());
    assert!(p.bow_kit_task(&w, 100).is_some());
    assert!(p.bow_kit_task(&w, 100 + 12_000).is_none());
    assert_eq!(p.bow_kit.why.as_deref(), Some("clock out"));
    assert_eq!(p.bow_kit.spent(200_000), 12_000);
    assert!(
        p.events
            .iter()
            .any(|e| e.what.starts_with("bow kit: clock out") && e.why.starts_with("12000 ticks")),
        "{:?}",
        told(&p)
    );
}

#[test]
fn under_a_roof_the_kit_waits_for_the_sky() {
    let mut w = ready_world();
    set(&mut w, (0, 70, 0), BlockKind::Stone);
    let mut p = Plan::with_table(Aim::Race, table());
    assert!(p.bow_kit_task(&w, 100).is_none());
    assert!(p.bow_kit.begun.is_none(), "not begun under rock");
}

#[test]
fn the_clean_flow_runs_the_kit_on_a_ready_world() {
    let mut w = ready_world();
    add(&mut w, 50, EntityKind::Chicken, [10.5, 64.0, 0.5]);
    let mut p = Plan::with_table(Aim::Race, table());
    for _ in 0..5 {
        p.step(&w);
        w.session.server_ticks += 20;
    }
    assert!(
        notes(&p).iter().any(|x| x == "bow kit: begun"),
        "{:?}",
        told(&p)
    );
    assert!(p.bow_kit.begun.is_some());
}

#[test]
fn short_of_the_meat_stock_the_provisioning_hunt_takes_the_chicken_first() {
    // Under the reserve the always-row hunt runs before the clean flow, as it did before the
    // kit: the chicken's feathers come with its meat, and the kit has not begun its clock.
    let mut w = ready_world();
    w.inventory.slots.insert(41, (ItemKind::CookedBeef, 20));
    add(&mut w, 50, EntityKind::Chicken, [10.5, 64.0, 0.5]);
    let mut p = Plan::with_table(Aim::Race, table());
    p.step(&w);
    assert!(
        notes(&p).iter().any(|x| x == "hunt Chicken 50"),
        "{:?}",
        told(&p)
    );
    assert!(p.bow_kit.begun.is_none(), "{:?}", told(&p));
}
