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
    assert!(r.night_hunt, "spiders by night (wall 4)");
    assert_eq!(r.string_wait, 600);
    assert_eq!(r.huts, 3);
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
fn under_a_roof_with_nothing_in_sight_the_kit_begins_and_pauses_for_the_sky() {
    // Wall 4b: race 46200001709 lane 0 never stood under the sky, and the kit never began.
    let mut w = ready_world();
    set(&mut w, (0, 70, 0), BlockKind::Stone);
    let mut p = Plan::with_table(Aim::Race, table());
    assert!(p.bow_kit_task(&w, 100).is_none());
    assert!(p.bow_kit.begun.is_some(), "begun under rock");
    assert!(p.bow_kit.paused);
    let t = told(&p);
    assert!(
        t.iter()
            .any(|x| x.starts_with("bow kit: begun: under ground before ready")),
        "{t:?}"
    );
    assert!(
        t.iter()
            .any(|x| x.starts_with("bow kit: paused under ground")),
        "{t:?}"
    );
    // Noted once a pause; the sky again resumes it.
    assert!(p.bow_kit_task(&w, 120).is_none());
    let pauses = notes(&p)
        .iter()
        .filter(|x| *x == "bow kit: paused under ground")
        .count();
    assert_eq!(pauses, 1);
    let w = ready_world();
    let _ = p.bow_kit_task(&w, 140);
    assert!(!p.bow_kit.paused);
    assert!(
        notes(&p)
            .iter()
            .any(|x| x == "bow kit: resumed under the open sky"),
        "{:?}",
        told(&p)
    );
}

#[test]
fn under_ground_a_seen_cobweb_is_cut() {
    let mut w = ready_world();
    set(&mut w, (0, 70, 0), BlockKind::Stone);
    set(&mut w, (4, 64, 0), BlockKind::Cobweb);
    let mut p = Plan::with_table(Aim::Race, table());
    let t = p.bow_kit_task(&w, 100);
    assert!(matches!(t, Some(Task::ToLog(_))), "{t:?} {:?}", told(&p));
    assert!(!p.bow_kit.paused);
}

#[test]
fn string_sources_rank_cobwebs_then_a_spawners_cave_spiders_then_spiders() {
    let r = bow_kit::parse(bow_kit::GOALS_TOML).unwrap();
    assert_eq!(r.web_yield, 1.0);
    assert_eq!(r.spider_yield, 1.0);
    let webs = [((20, 64, 0), 20.0), ((21, 64, 0), 21.0)];
    let spawners = [(0, 30, 30)];
    let spiders = [
        (1, EntityKind::Spider, [3.5, 64.0, 0.5], 3.0),
        (2, EntityKind::CaveSpider, [2.5, 30.0, 30.5], 40.0),
        (3, EntityKind::CaveSpider, [1.5, 30.0, 29.5], 41.0),
        (4, EntityKind::CaveSpider, [40.5, 30.0, 0.5], 5.0),
    ];
    let picks = bow_kit::rank_string(&r, 3, &webs, &spawners, &spiders);
    let order: Vec<(bow_kit::StringClass, Option<i32>)> =
        picks.iter().map(|p| (p.class, p.id)).collect();
    use bow_kit::StringClass::*;
    assert_eq!(
        order,
        vec![
            (Cobweb, None),
            (Cobweb, None),
            (SpawnerCaveSpider, Some(2)),
            (SpawnerCaveSpider, Some(3)),
            (Spider, Some(1)),
            (Spider, Some(4)),
        ]
    );
    // Two webs seen: 2 string expected; two cave spiders by the spawner: 2; a spider: 1.
    assert_eq!(picks[0].expected, 2.0);
    assert_eq!(picks[2].expected, 2.0);
    assert_eq!(picks[4].expected, 1.0);
    // Capped at the need.
    let one = bow_kit::rank_string(&r, 1, &webs, &spawners, &spiders);
    assert_eq!(one[0].expected, 1.0);
}

#[test]
fn a_cobweb_comes_before_a_nearer_spider_with_its_expected_yield_noted() {
    let mut w = ready_world();
    set(&mut w, (8, 64, 0), BlockKind::Cobweb);
    add(&mut w, 51, EntityKind::Spider, [3.5, 64.0, 0.5]);
    let mut p = Plan::with_table(Aim::Race, table());
    let t = p.bow_kit_task(&w, 100);
    assert!(matches!(t, Some(Task::ToLog(_))), "{t:?} {:?}", told(&p));
    let t = told(&p);
    assert!(
        t.iter().any(|x| x.starts_with(
            "bow kit: string source Cobweb: pick 1; expected yield 1.0 string for 3 wanted (1 cobwebs seen)"
        )),
        "{t:?}"
    );
    assert_eq!(p.bow_kit.picks, 1);
}

#[test]
fn arrows_are_planned_from_the_flint_and_gravel_held() {
    assert_eq!(bow_kit::fed_feathers(6, 0, 1), 1);
    assert_eq!(bow_kit::fed_feathers(6, 2, 1), 3);
    assert_eq!(bow_kit::fed_feathers(2, 0, 8), 2);
    assert_eq!(bow_kit::fed_feathers(6, 0, 0), 0);
}

#[test]
fn the_flow_closing_the_kit_writes_its_reason_once() {
    let mut w = ready_world();
    add(&mut w, 50, EntityKind::Chicken, [10.5, 64.0, 0.5]);
    let mut p = Plan::with_table(Aim::Race, table());
    assert!(p.bow_kit_task(&w, 100).is_some());
    p.bow_kit_close(&w, 200, "no way up to the surface");
    assert_eq!(p.bow_kit.why.as_deref(), Some("no way up to the surface"));
    p.bow_kit_close(&w, 300, "again");
    let ends = notes(&p)
        .iter()
        .filter(|x| x.starts_with("bow kit: no way up to the surface"))
        .count();
    assert_eq!(ends, 1);
    assert_eq!(p.bow_kit.why.as_deref(), Some("no way up to the surface"));
    // Never begun: nothing to close.
    let mut q = Plan::with_table(Aim::Race, table());
    q.bow_kit_close(&w, 200, "no way up to the surface");
    assert!(q.bow_kit.ended.is_none());
}

// Wall 13: typecraft 47181744888 b08 held 4 string and 2 arrows to the cap with no bow; its
// "no bow on the way (no wood underground)" held for good and its table was 100 off.
#[test]
fn three_string_and_no_wood_walk_to_a_table_further_off_and_retry_later() {
    let mut w = ready_world();
    let col = Arc::new(Column {
        min_y: 0,
        sections: {
            let mut s = vec![section(BlockKind::Dirt); 4];
            s.extend(std::iter::repeat_n(section(BlockKind::Air), 12));
            s
        },
    });
    for x in 3..=6 {
        for z in -2..=2 {
            w.step(&Event::Packet(S2c::LevelChunkWithLight {
                x,
                z,
                column: Arc::clone(&col),
            }));
        }
    }
    for s in [9, 12] {
        w.inventory.slots.remove(&s);
    }
    w.inventory.slots.insert(13, (ItemKind::String, 3));
    // A roof: under ground, as b08 was.
    set(&mut w, (0, 67, 0), BlockKind::Stone);
    set(&mut w, (80, 64, 0), BlockKind::CraftingTable);
    let seen = memory::Seen::check(
        "minecraft:overworld",
        (80, 64, 0),
        state(BlockKind::CraftingTable),
        [Some(0); 6],
        Some(memory::sight::Source::Walked),
    )
    .unwrap_or_else(|| panic!("seen"));
    w.memory.record(seen, 1);
    let mut p = Plan::with_table(Aim::Race, table());
    p.bow_kit.begun = Some(10);
    p.bow_kit.ended = Some(50);
    let t = p.bow_kit_string_step(&w, 100);
    assert!(matches!(t, Some(Task::Explore(_))), "{t:?} {:?}", told(&p));
    assert!(
        p.events
            .iter()
            .any(|e| e.what == "bow kit: to the table at (80, 64, 0) for the bow"),
        "{:?}",
        told(&p)
    );
    assert_eq!(p.bow_kit.table_walks, 1);
    // With no table in reach the verdict is said, held bow_retry (2,400) ticks, then tried again.
    let mut w2 = ready_world();
    for s in [9, 12] {
        w2.inventory.slots.remove(&s);
    }
    w2.inventory.slots.insert(13, (ItemKind::String, 3));
    set(&mut w2, (0, 67, 0), BlockKind::Stone);
    let mut p = Plan::with_table(Aim::Race, table());
    p.bow_kit.begun = Some(10);
    p.bow_kit.ended = Some(50);
    let _ = p.bow_kit_string_step(&w2, 100);
    let said = |p: &Plan| {
        p.events
            .iter()
            .filter(|e| e.what.starts_with("bow kit: no bow on the way"))
            .count()
    };
    assert_eq!(said(&p), 1, "{:?}", told(&p));
    let _ = p.bow_kit_string_step(&w2, 2000);
    assert_eq!(said(&p), 1, "{:?}", told(&p));
    let _ = p.bow_kit_string_step(&w2, 2600);
    assert_eq!(said(&p), 2, "{:?}", told(&p));
}

// Wall 18: the readiness stock. An ended kit with string held is begun again once before ready.
#[test]
fn string_held_at_the_readiness_stock_begins_the_ended_kit_again_once() {
    let mut w = ready_world();
    w.inventory.slots.insert(13, (ItemKind::String, 2));
    let mut p = Plan::with_table(Aim::Race, table());
    p.bow_kit.begun = Some(10);
    p.bow_kit.ended = Some(50);
    p.bow_kit.why = Some("clock out".to_owned());
    p.bow_kit.night_from = Some(40);
    assert!(p.bow_kit_reopen(&w, 100));
    assert!(p.bow_kit.ended.is_none());
    assert_eq!(p.bow_kit.begun, Some(100));
    assert!(p.bow_kit.night_from.is_none());
    assert!(
        p.events
            .iter()
            .any(|e| e.what == "bow kit: begun again before ready" && e.why.contains("clock out")),
        "{:?}",
        told(&p)
    );
    // Once a run.
    p.bow_kit.ended = Some(200);
    assert!(!p.bow_kit_reopen(&w, 300));
    // Its own clock (6,000), not the kit's 12,000.
    let mut p = Plan::with_table(Aim::Race, table());
    p.bow_kit.ended = Some(50);
    assert!(p.bow_kit_reopen(&w, 100));
    let _ = p.bow_kit_task(&w, 6200);
    assert_eq!(
        p.bow_kit.why.as_deref(),
        Some("clock out"),
        "{:?}",
        told(&p)
    );
    // No string and no bow: nothing to begin again.
    let bare = ready_world();
    let mut q = Plan::with_table(Aim::Race, table());
    q.bow_kit.ended = Some(50);
    assert!(!q.bow_kit_reopen(&bare, 100));
    // A bow short of arrows: begun again; a bow with the kit's arrows: not.
    let mut b = ready_world();
    b.inventory.slots.insert(13, (ItemKind::Bow, 1));
    b.inventory.slots.insert(14, (ItemKind::Arrow, 4));
    let mut q = Plan::with_table(Aim::Race, table());
    q.bow_kit.ended = Some(50);
    assert!(q.bow_kit_reopen(&b, 100));
    b.inventory.slots.insert(14, (ItemKind::Arrow, 16));
    let mut q = Plan::with_table(Aim::Race, table());
    q.bow_kit.ended = Some(50);
    assert!(!q.bow_kit_reopen(&b, 100));
}

#[test]
fn after_the_kit_a_cobweb_on_the_way_down_is_cut_before_the_nether() {
    let mut w = ready_world();
    set(&mut w, (4, 64, 0), BlockKind::Cobweb);
    let mut p = Plan::with_table(Aim::Race, table());
    p.bow_kit.begun = Some(10);
    p.bow_kit.ended = Some(50);
    let t = p.bow_kit_string_step(&w, 100);
    assert!(matches!(t, Some(Task::ToLog(_))), "{t:?} {:?}", told(&p));
    assert!(
        notes(&p).iter().any(|x| x == "bow kit: cobweb on the way"),
        "{:?}",
        told(&p)
    );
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

// ---- wall 4: string from anywhere before the Nether, spiders by night, the give-up clock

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

/// The day clock stopped at `t` (18,000 is midnight; `world::time` DUSK 12,542 to DAWN 23,460).
fn at_time(w: &mut World, t: i64) {
    w.day_clock = Some(world::DayClock {
        total_ticks: t,
        game_time: 0,
        rate: 0.0,
    });
}

/// The ready world by night with cobblestone for a hut.
fn night_world() -> World {
    let mut w = ready_world();
    at_time(&mut w, 18_000);
    w.inventory.slots.insert(15, (ItemKind::Cobblestone, 32));
    w
}

#[test]
fn string_from_a_kill_is_picked_up_before_the_nether() {
    let mut w = ready_world();
    item(&mut w, 60, ItemKind::String, [6.5, 64.0, 0.5]);
    let mut p = Plan::with_table(Aim::Race, table());
    let t = p.bow_kit_string_step(&w, 100);
    assert!(matches!(t, Some(Task::Explore(_))), "{t:?} {:?}", told(&p));
    let n = notes(&p);
    assert!(
        n.iter().any(|x| x == "bow kit: string pickup"),
        "{:?}",
        told(&p)
    );
    assert!(
        n.iter()
            .any(|x| x == "bow kit: pick up String at (6, 64, 0)"),
        "{:?}",
        told(&p)
    );
    assert_eq!(p.bow_kit.pickups, 1);
    assert_eq!(p.bow_kit.last_source, Some(bow_kit::Source::Pickup));
}

#[test]
fn string_is_not_picked_up_with_a_foe_near_under_danger_with_a_bow_or_past_the_nether() {
    let check = |w: &World, why: &str| {
        let mut p = Plan::with_table(Aim::Race, table());
        let t = p.bow_kit_string_step(w, 100);
        assert!(t.is_none(), "{why}: {t:?} {:?}", told(&p));
        assert_eq!(p.bow_kit.pickups, 0, "{why}");
    };
    let base = || {
        let mut w = ready_world();
        item(&mut w, 60, ItemKind::String, [6.5, 64.0, 0.5]);
        w
    };
    let mut w = base();
    add(&mut w, 61, EntityKind::Zombie, [2.5, 64.0, 0.5]);
    check(&w, "a zombie 2 off");
    let mut w = base();
    w.player.health = Some(6.0);
    check(&w, "under danger health");
    let mut w = base();
    w.inventory.slots.insert(13, (ItemKind::Bow, 1));
    check(&w, "a bow held");
    let mut w = base();
    w.stage_reached = Some(world::stage::Stage::Nether);
    check(&w, "past the Nether");
    // Not the race: no pickup.
    let w = base();
    let mut p = Plan::with_table(Aim::Nether, table());
    assert!(p.bow_kit_string_step(&w, 100).is_none());
}

#[test]
fn by_night_a_spider_is_hunted_armoured_and_healthy() {
    let mut w = night_world();
    add(&mut w, 51, EntityKind::Spider, [10.5, 64.0, 0.5]);
    let mut p = Plan::with_table(Aim::Race, table());
    let t = p.bow_kit_task(&w, 100);
    assert!(matches!(t, Some(Task::Hunt(_))), "{t:?} {:?}", told(&p));
    assert!(
        notes(&p)
            .iter()
            .any(|x| x == "bow kit: night hunt Spider 51 for string"),
        "{:?}",
        told(&p)
    );
    assert_eq!(p.bow_kit.night_hunts, 1);
    assert!(p.bow_kit.ended.is_none(), "no end at night: {:?}", told(&p));
}

/// By night with a guard failed: no hunt, a hut begun with the guard as its why.
fn hut_not_hunt(w: &World, guard: &str) {
    let mut p = Plan::with_table(Aim::Race, table());
    let t = p.bow_kit_task(w, 100);
    assert!(
        !matches!(t, Some(Task::Hunt(_))),
        "{guard}: {t:?} {:?}",
        told(&p)
    );
    assert_eq!(p.bow_kit.night_hunts, 0, "{guard}");
    assert!(
        p.events
            .iter()
            .any(|e| e.what == "bow kit: a hut for the night (1 of 3)" && e.why.contains(guard)),
        "{guard}: {:?}",
        told(&p)
    );
    assert!(p.bow_kit.ended.is_none(), "{guard}: {:?}", told(&p));
}

#[test]
fn by_night_a_creeper_near_means_no_hunt_and_a_hut() {
    let mut w = night_world();
    add(&mut w, 51, EntityKind::Spider, [10.5, 64.0, 0.5]);
    add(&mut w, 52, EntityKind::Creeper, [-5.5, 64.0, 0.5]);
    hut_not_hunt(&w, "Creeper");
}

#[test]
fn by_night_under_danger_health_no_hunt_and_a_hut() {
    let mut w = night_world();
    add(&mut w, 51, EntityKind::Spider, [10.5, 64.0, 0.5]);
    w.player.health = Some(7.0);
    hut_not_hunt(&w, "under danger");
}

#[test]
fn by_night_without_the_armour_worn_no_hunt_and_a_hut() {
    let mut w = night_world();
    add(&mut w, 51, EntityKind::Spider, [10.5, 64.0, 0.5]);
    // The helmet carried, not worn.
    w.inventory.slots.remove(&5);
    w.inventory.slots.insert(16, (ItemKind::IronHelmet, 1));
    hut_not_hunt(&w, "armour not worn");
}

#[test]
fn by_night_with_no_hut_to_build_the_kit_ends() {
    let mut w = ready_world();
    at_time(&mut w, 18_000);
    add(&mut w, 52, EntityKind::Creeper, [-5.5, 64.0, 0.5]);
    let mut p = Plan::with_table(Aim::Race, table());
    for t in 100..110 {
        if p.bow_kit_task(&w, t).is_none() {
            break;
        }
    }
    assert_eq!(
        p.bow_kit.why.as_deref(),
        Some("night, no hut"),
        "{:?}",
        told(&p)
    );
}

#[test]
fn no_string_source_in_sight_ends_the_kit_early() {
    let mut w = ready_world();
    add(&mut w, 50, EntityKind::Chicken, [10.5, 64.0, 0.5]);
    let mut p = Plan::with_table(Aim::Race, table());
    assert!(p.bow_kit_task(&w, 100).is_some());
    assert!(p.bow_kit_task(&w, 600).is_some(), "{:?}", told(&p));
    assert!(p.bow_kit_task(&w, 800).is_none());
    assert_eq!(
        p.bow_kit.why.as_deref(),
        Some("no string in sight for 700 ticks"),
        "{:?}",
        told(&p)
    );
    assert!(
        p.events
            .iter()
            .any(|e| e.what.starts_with("bow kit: no string in sight")
                && e.why.contains("string by source: pickup 0, cobweb 0")),
        "{:?}",
        told(&p)
    );
}

#[test]
fn a_spider_in_sight_holds_the_give_up_clock() {
    let mut w = ready_world();
    add(&mut w, 51, EntityKind::Spider, [10.5, 64.0, 0.5]);
    let mut p = Plan::with_table(Aim::Race, table());
    assert!(p.bow_kit_task(&w, 100).is_some());
    let t = p.bow_kit_task(&w, 3_100);
    assert!(matches!(t, Some(Task::Hunt(_))), "{t:?} {:?}", told(&p));
    assert!(p.bow_kit.ended.is_none());
}

#[test]
fn string_gained_is_counted_by_the_source_begun_last() {
    let mut s = bow_kit::BowKitState::default();
    s.credit(0);
    s.last_source = Some(bow_kit::Source::Pickup);
    s.credit(2);
    s.last_source = Some(bow_kit::Source::NightHunt);
    s.credit(3);
    // A bow made takes 3: no gain.
    s.credit(0);
    s.last_source = Some(bow_kit::Source::Cobweb);
    s.credit(1);
    assert_eq!(
        s.by_source,
        bow_kit::BySource {
            pickup: 2,
            cobweb: 1,
            day_hunt: 0,
            night_hunt: 1,
            other: 0
        }
    );
}

/// A ready world by day (day time 1,000) with blocks for a hut, the kit begun at tick 100 and
/// its give-up clock run out at 3,200 with nothing in sight (wall 4c): by day the kit is closed
/// and the run goes on (4d, main's decision 2026-12-02).
fn waiting() -> (World, Plan) {
    let mut w = ready_world();
    at_time(&mut w, 1_000);
    w.inventory.slots.insert(15, (ItemKind::Cobblestone, 32));
    let mut p = Plan::with_table(Aim::Race, table());
    let _ = p.bow_kit_task(&w, 100);
    let t = p.bow_kit_task(&w, 3_200);
    assert!(t.is_none(), "the run goes on by day: {t:?} {:?}", told(&p));
    (w, p)
}

/// As `waiting`, but the clock runs out in the night (day time 18,000): the night hunt begins.
fn waiting_dark(armour: bool) -> (World, Plan) {
    let mut w = ready_world();
    at_time(&mut w, 1_000);
    w.inventory.slots.insert(15, (ItemKind::Cobblestone, 32));
    let mut p = Plan::with_table(Aim::Race, table());
    let _ = p.bow_kit_task(&w, 100);
    at_time(&mut w, 18_000);
    if !armour {
        for s in [5, 6, 7] {
            w.inventory.slots.remove(&s);
        }
    }
    let _ = p.bow_kit_task(&w, 3_200);
    (w, p)
}

#[test]
fn by_day_the_give_up_clock_closes_the_kit_and_the_run_goes_on() {
    let (_, p) = waiting();
    assert_eq!(p.bow_kit.ended, Some(3_200), "{:?}", told(&p));
    assert_eq!(p.bow_kit.why.as_deref(), Some("the run goes on by day"));
    assert!(p.bow_kit.day_free);
    let t = told(&p);
    assert!(
        t.iter().any(|x| x.starts_with(
            "bow kit: waiting for the night: no string in sight for 3100 ticks; day time 1000, 11542 ticks to dusk"
        )),
        "{t:?}"
    );
    assert!(
        notes(&p)
            .iter()
            .any(|x| x.starts_with("bow kit: the run goes on by day, bow 0")),
        "{t:?}"
    );
}

#[test]
fn at_night_the_clock_begins_the_night_hunt_with_the_guards_met() {
    let (mut w, mut p) = waiting_dark(true);
    assert!(p.bow_kit.ended.is_none(), "{:?}", told(&p));
    assert_eq!(p.bow_kit.night_begun, Some(3_200));
    assert!(
        told(&p)
            .iter()
            .any(|x| x.starts_with("bow kit: night hunt begun: 0 ticks waited; the guards met")),
        "{:?}",
        told(&p)
    );
    add(&mut w, 51, EntityKind::Spider, [10.5, 64.0, 0.5]);
    let t = p.bow_kit_task(&w, 3_400);
    assert!(matches!(t, Some(Task::Hunt(_))), "{t:?} {:?}", told(&p));
    // Without the armour worn: no hunt, the hut.
    let (_, p) = waiting_dark(false);
    assert!(
        told(&p)
            .iter()
            .any(|x| x.starts_with("bow kit: night hunt begun")
                && x.contains("the iron armour not worn: no hunt, the hut")),
        "{:?}",
        told(&p)
    );
}

#[test]
fn the_night_spent_with_no_string_ends_the_kit() {
    let (w, mut p) = waiting_dark(true);
    assert_eq!(p.bow_kit.night_begun, Some(3_200));
    assert!(p.bow_kit_task(&w, 3_200 + 10_918).is_none());
    assert_eq!(p.bow_kit.why.as_deref(), Some("the night gave no string"));
    assert!(
        notes(&p)
            .iter()
            .any(|x| x == "bow kit: night hunt over (10918 ticks spent)"),
        "{:?}",
        told(&p)
    );
    // Dawn ends it the same way.
    let (mut w, mut p) = waiting_dark(true);
    at_time(&mut w, 24_000 + 1_000);
    assert!(p.bow_kit_task(&w, 9_000).is_none());
    assert_eq!(p.bow_kit.why.as_deref(), Some("the night gave no string"));
    assert!(
        notes(&p)
            .iter()
            .any(|x| x == "bow kit: night hunt over (dawn)"),
        "{:?}",
        told(&p)
    );
}

#[test]
fn under_ground_at_the_clock_the_wait_still_starts() {
    // Race 46212315589: both bots were in their gravel digs when the clock ran out.
    let mut w = ready_world();
    at_time(&mut w, 1_000);
    let mut p = Plan::with_table(Aim::Race, table());
    let _ = p.bow_kit_task(&w, 100);
    set(&mut w, (0, 70, 0), BlockKind::Stone);
    let _ = p.bow_kit_task(&w, 3_200);
    assert!(p.bow_kit.ended.is_none(), "{:?}", told(&p));
    assert_eq!(p.bow_kit.night_from, Some(3_200));
    assert!(
        notes(&p)
            .iter()
            .any(|x| x == "bow kit: waiting for the night"),
        "{:?}",
        told(&p)
    );
}

#[test]
fn under_ground_with_no_hut_when_dark_the_kit_ends_at_once() {
    // Wall 4c faults 2 and the term: never climb into a dark surface, never sit out the night.
    let mut w = ready_world();
    at_time(&mut w, 1_000);
    let mut p = Plan::with_table(Aim::Race, table());
    let _ = p.bow_kit_task(&w, 100);
    set(&mut w, (0, 70, 0), BlockKind::Stone);
    let _ = p.bow_kit_task(&w, 3_200);
    assert_eq!(p.bow_kit.night_from, Some(3_200));
    at_time(&mut w, 18_000);
    assert!(p.bow_kit_task(&w, 3_400).is_none(), "{:?}", told(&p));
    assert!(p.bow_kit.night_begun.is_none());
    assert_eq!(
        p.bow_kit.why.as_deref(),
        Some("the night gave no string (dark, under ground)")
    );
    assert!(
        notes(&p)
            .iter()
            .any(|x| x == "bow kit: night up refused (dark, no hut)"),
        "{:?}",
        told(&p)
    );
}

/// The kit begun at tick 100 under the sky at y 64, then at tick 3,200 the bot 24 blocks down
/// (y 40, in the dirt) at day time `t` when the give-up clock runs out.
fn deep_at(t: i64) -> (World, Plan) {
    let mut w = ready_world();
    at_time(&mut w, 1_000);
    w.inventory.slots.insert(15, (ItemKind::Cobblestone, 32));
    let mut p = Plan::with_table(Aim::Race, table());
    let _ = p.bow_kit_task(&w, 100);
    assert_eq!(p.bow_kit.sky_y, Some(64));
    at_time(&mut w, t);
    let deep = [0.5, 40.0, 0.5];
    w.body = Some(physics::Body {
        pos: deep,
        on_ground: true,
        ..physics::Body::default()
    });
    w.player.pos = Some(deep);
    (w, p)
}

/// The eta in the note "bow kit: climbing for the night (eta N, ...)".
fn climb_eta(p: &Plan) -> Option<u64> {
    notes(p).iter().find_map(|x| {
        x.strip_prefix("bow kit: climbing for the night (eta ")?
            .split(',')
            .next()?
            .parse()
            .ok()
    })
}

#[test]
fn early_enough_the_wait_climbs_and_the_night_hunt_runs() {
    let (mut w, mut p) = deep_at(1_000);
    let t = p.bow_kit_task(&w, 3_200);
    assert!(t.is_none(), "the flow climbs: {t:?} {:?}", told(&p));
    assert!(p.bow_kit.ended.is_none());
    // 24 blocks of dirt up the column: never the stale sky height's 0.
    let eta = climb_eta(&p).unwrap_or(0);
    assert!(eta >= 24 * 90, "eta {eta}: {:?}", told(&p));
    // Up on the surface by night: the night hunt runs.
    w.body = Some(physics::Body {
        pos: FEET,
        on_ground: true,
        ..physics::Body::default()
    });
    w.player.pos = Some(FEET);
    at_time(&mut w, 18_000);
    add(&mut w, 51, EntityKind::Spider, [10.5, 64.0, 0.5]);
    let t = p.bow_kit_task(&w, 5_400);
    assert!(matches!(t, Some(Task::Hunt(_))), "{t:?} {:?}", told(&p));
    assert!(
        notes(&p).iter().any(|x| x == "bow kit: night hunt begun"),
        "{:?}",
        told(&p)
    );
}

#[test]
fn too_late_to_be_up_before_dark_the_kit_ends_with_no_climb() {
    // Day time 11,000: 1,542 ticks to dusk, 342 before the margin; 24 blocks up take more.
    let (w, mut p) = deep_at(11_000);
    assert!(p.bow_kit_task(&w, 3_200).is_none(), "{:?}", told(&p));
    let n = notes(&p);
    assert!(
        n.iter()
            .any(|x| x == "bow kit: night up refused (dark, no hut)"),
        "{n:?}"
    );
    assert!(
        !n.iter()
            .any(|x| x.starts_with("bow kit: climbing for the night")),
        "{n:?}"
    );
    assert_eq!(
        p.bow_kit.why.as_deref(),
        Some("the night gave no string (dark, under ground)")
    );
}

#[test]
fn when_the_land_rises_under_the_bot_the_eta_reads_the_column_not_the_stale_height() {
    // Race 46220686534 lane 1: the last sky height was y 68, the land rose to y 77, eta 0.
    let mut w = ready_world();
    at_time(&mut w, 1_000);
    let mut p = Plan::with_table(Aim::Race, table());
    let _ = p.bow_kit_task(&w, 100);
    assert_eq!(p.bow_kit.sky_y, Some(64));
    // A rise of 12 over the feet: stone from y 66 to y 75 over the column.
    for y in 66..=75 {
        set(&mut w, (0, y, 0), BlockKind::Stone);
    }
    assert!(plan::bow_kit::column_up(&w, (0, 64, 0)).is_none_or(|u| u == 12));
    let _ = p.bow_kit_task(&w, 3_200);
    let eta = climb_eta(&p).unwrap_or(0);
    assert!(eta >= 12 * 90, "eta {eta}: {:?}", told(&p));
    // The same rise too late in the day: refused early, the kit over.
    let mut w = ready_world();
    at_time(&mut w, 1_000);
    let mut p = Plan::with_table(Aim::Race, table());
    let _ = p.bow_kit_task(&w, 100);
    for y in 66..=75 {
        set(&mut w, (0, y, 0), BlockKind::Stone);
    }
    at_time(&mut w, 11_000);
    assert!(p.bow_kit_task(&w, 3_200).is_none());
    assert_eq!(
        p.bow_kit.why.as_deref(),
        Some("the night gave no string (dark, under ground)"),
        "{:?}",
        told(&p)
    );
}

#[test]
fn by_day_after_the_clock_a_seen_cobweb_is_left_and_the_kit_closed() {
    let mut w = ready_world();
    at_time(&mut w, 1_000);
    let mut p = Plan::with_table(Aim::Race, table());
    let _ = p.bow_kit_task(&w, 100);
    // The clock runs out with the bot under ground (the wait starts, the flow climbs), then a
    // cobweb comes in sight on the surface by day: it is not dug; the kit closes.
    set(&mut w, (0, 70, 0), BlockKind::Stone);
    let _ = p.bow_kit_task(&w, 3_200);
    assert_eq!(p.bow_kit.night_from, Some(3_200), "{:?}", told(&p));
    set(&mut w, (0, 70, 0), BlockKind::Air);
    set(&mut w, (4, 64, 0), BlockKind::Cobweb);
    let t = p.bow_kit_task(&w, 3_300);
    assert!(t.is_none(), "{t:?} {:?}", told(&p));
    assert_eq!(p.bow_kit.why.as_deref(), Some("the run goes on by day"));
}

// ---- 4d: the string fix on the sight rule (docs/problems/bow-mobs.md 4d)

/// A cave two high carved at (x, y, z) and (x, y + 1, z), sealed in the dirt; the feet there.
fn cave(w: &mut World, (x, y, z): (i32, i32, i32)) -> [f64; 3] {
    set(w, (x, y, z), BlockKind::Air);
    set(w, (x, y + 1, z), BlockKind::Air);
    [f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5]
}

/// Dirt round the two cells at (x, 64, z) and over them: a mob there is shut from sight.
fn box_in(w: &mut World, (x, z): (i32, i32)) {
    for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
        for y in [64, 65] {
            set(w, (x + dx, y, z + dz), BlockKind::Dirt);
        }
    }
    set(w, (x, 66, z), BlockKind::Dirt);
}

#[test]
fn a_spider_sealed_in_a_cave_under_the_bot_is_noted_and_never_hunted() {
    let mut w = ready_world();
    let deep = cave(&mut w, (5, 50, 0));
    add(&mut w, 51, EntityKind::Spider, deep);
    let mut p = Plan::with_table(Aim::Race, table());
    let t = p.bow_kit_task(&w, 100);
    assert!(!matches!(t, Some(Task::Hunt(_))), "{t:?} {:?}", told(&p));
    assert!(
        p.events
            .iter()
            .any(|e| e.what == "not in sight, never a target: Spider 51"
                && e.why.starts_with("a spider for string; 15 off, 14 below")),
        "{:?}",
        told(&p)
    );
    // Never asked a route: not refused, so seen later it may be hunted.
    assert!(!p.refused_prey.contains(&51));
    // A spider on the surface is hunted, by the sighted approach.
    add(&mut w, 52, EntityKind::Spider, [10.5, 64.0, 0.5]);
    let mut p = Plan::with_table(Aim::Race, table());
    let t = p.bow_kit_task(&w, 100);
    let Some(Task::Hunt(h)) = t else {
        panic!("{t:?} {:?}", told(&p));
    };
    assert_eq!(h.prey, 52);
    assert_eq!(h.approach, plan::hunt::Approach::Sighted);
    assert!(
        notes(&p)
            .iter()
            .any(|x| x == "bow kit: hunt Spider 52 for string"),
        "{:?}",
        told(&p)
    );
}

#[test]
fn a_sighted_hunt_walks_to_a_seen_stand_within_strike_reach() {
    let mut w = ready_world();
    let at = [10.5, 64.0, 0.5];
    let stands = plan::hunt::stand_cells(&w, at, FEET, 3);
    assert_eq!(stands.len(), 3, "{stands:?}");
    let reach = |c: (i32, i32, i32)| {
        let eye = [
            f64::from(c.0) + 0.5,
            f64::from(c.1) + physics::EYE_HEIGHT,
            f64::from(c.2) + 0.5,
        ];
        let mid = [at[0], at[1] + 0.5, at[2]];
        (0..3)
            .map(|i| (eye[i] - mid[i]).powi(2))
            .sum::<f64>()
            .sqrt()
    };
    for c in &stands {
        assert_eq!(c.1, 64, "on the grass: {c:?}");
        assert!(reach(*c) <= plan::hunt::STRIKE_REACH, "{c:?}");
    }
    // The nearest the bot first.
    assert_eq!(stands[0], (8, 64, 0), "{stands:?}");
    // A spider shut in rock under the bot has no seen stand: no route asked.
    let deep = cave(&mut w, (5, 50, 0));
    assert!(plan::hunt::stand_cells(&w, deep, FEET, 3).is_empty());
    add(&mut w, 51, EntityKind::Spider, deep);
    let mut h = plan::hunt::Hunt::sighted(&w, 51, EntityKind::Spider, 100);
    assert!(!h.reachable(&w, 100));
}

#[test]
fn a_sighted_hunt_follows_only_what_it_sees_and_ends_unseen() {
    let rules = table().survival.clone();
    let mut w = ready_world();
    add(&mut w, 52, EntityKind::Spider, [10.5, 64.0, 0.5]);
    let mut h = plan::hunt::Hunt::sighted(&w, 52, EntityKind::Spider, 100);
    assert!(h.reachable(&w, 100));
    let (_, _, s) = h.step(&w, &rules, 101);
    assert_eq!(s, plan::hunt::HuntStatus::Running);
    assert_eq!(h.seen_at, 101);
    // Shut in: still walked toward where it was last seen, for a while.
    box_in(&mut w, (10, 0));
    let (_, _, s) = h.step(&w, &rules, 150);
    assert_eq!(s, plan::hunt::HuntStatus::Running);
    assert_eq!(h.seen_at, 101, "not followed out of sight");
    let (_, _, s) = h.step(&w, &rules, 101 + plan::hunt::SIGHT_LOST_TICKS + 1);
    assert_eq!(
        s,
        plan::hunt::HuntStatus::Failed(plan::hunt::HuntFailure::Unseen)
    );
}

#[test]
fn a_lost_spider_is_followed_by_the_next_seen_one_with_a_retarget_note() {
    let mut w = ready_world();
    add(&mut w, 51, EntityKind::Spider, [10.5, 64.0, 0.5]);
    add(&mut w, 52, EntityKind::Spider, [-12.5, 64.0, 0.5]);
    let mut p = Plan::with_table(Aim::Race, table());
    let Some(Task::Hunt(h)) = p.bow_kit_task(&w, 100) else {
        panic!("{:?}", told(&p));
    };
    assert_eq!(h.prey, 51);
    // The hunt failed (the flow refuses its prey): the next seen spider.
    p.refused_prey.push(51);
    let t = p.bow_kit_task(&w, 200);
    assert!(
        matches!(&t, Some(Task::Hunt(h)) if h.prey == 52),
        "{t:?} {:?}",
        told(&p)
    );
    assert_eq!(p.bow_kit.retargets, 1);
    assert!(
        p.events
            .iter()
            .any(|e| e.what == "bow kit: retarget after Spider 51"
                && e.why.starts_with("now Spider 52, 13 off")),
        "{:?}",
        told(&p)
    );
}

#[test]
fn by_night_with_the_guards_met_and_no_spider_seen_the_bot_holds_ground() {
    let mut w = night_world();
    // A spider sealed under the feet is never a reason to leave.
    let deep = cave(&mut w, (5, 50, 0));
    add(&mut w, 51, EntityKind::Spider, deep);
    let mut p = Plan::with_table(Aim::Race, table());
    let t = p.bow_kit_task(&w, 100);
    assert!(matches!(t, Some(Task::Idle)), "{t:?} {:?}", told(&p));
    let t = p.bow_kit_task(&w, 200);
    assert!(matches!(t, Some(Task::Idle)), "{t:?} {:?}", told(&p));
    let held: Vec<String> = notes(&p)
        .into_iter()
        .filter(|x| x == "bow kit: holding ground for spiders")
        .collect();
    assert_eq!(held.len(), 1, "{:?}", told(&p));
    assert_eq!(p.bow_kit.holds, 1);
    assert_eq!(p.bow_kit.huts, 0, "no hut with the guards met");
    // A spider comes into sight: hunted from the stand.
    add(&mut w, 53, EntityKind::Spider, [6.5, 64.0, 0.5]);
    let t = p.bow_kit_task(&w, 300);
    assert!(
        matches!(&t, Some(Task::Hunt(h)) if h.prey == 53),
        "{t:?} {:?}",
        told(&p)
    );
    assert!(
        notes(&p)
            .iter()
            .any(|x| x == "bow kit: night hunt Spider 53 for string"),
        "{:?}",
        told(&p)
    );
}

#[test]
fn in_the_hut_with_the_guards_met_again_the_bot_digs_out_to_hold_ground() {
    let mut w = night_world();
    add(&mut w, 52, EntityKind::Creeper, [-5.5, 64.0, 0.5]);
    let mut p = Plan::with_table(Aim::Race, table());
    let _ = p.bow_kit_task(&w, 100);
    assert_eq!(p.bow_kit.huts, 1, "{:?}", told(&p));
    assert!(!p.bow_kit.holding);
    // The hut stands; the creeper is gone.
    for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
        for y in [64, 65] {
            set(&mut w, (dx, y, dz), BlockKind::Cobblestone);
        }
    }
    set(&mut w, (0, 66, 0), BlockKind::Cobblestone);
    p.hut_blocks = 9;
    p.hut_done = true;
    w.step(&Event::Packet(S2c::RemoveEntities { ids: vec![52] }));
    let t = p.bow_kit_task(&w, 200);
    assert!(matches!(t, Some(Task::Dig(_))), "{t:?} {:?}", told(&p));
    assert!(
        p.events
            .iter()
            .any(|e| e.what.starts_with("bow kit: out of the hut, dig")
                && e.why.starts_with("the guards met: out to hold ground")),
        "{:?}",
        told(&p)
    );
    assert_eq!(p.bow_kit.hut_exits, 1);
}

#[test]
fn an_explore_walk_not_found_is_noted_and_not_spent() {
    let mut w = ready_world();
    // Walled in two high by bedrock, the sky open: nothing in sight and no walk out.
    for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
        for y in [64, 65] {
            set(&mut w, (dx, y, dz), BlockKind::Bedrock);
        }
    }
    let mut p = Plan::with_table(Aim::Race, table());
    let t = p.bow_kit_task(&w, 100);
    assert!(matches!(t, Some(Task::Idle)), "{t:?} {:?}", told(&p));
    assert_eq!(p.bow_kit.walks, 0, "{:?}", told(&p));
    assert_eq!(p.bow_kit.walk_fails, 1);
    assert!(
        p.events
            .iter()
            .any(|e| e.what == "bow kit: no explore walk found"
                && e.why.starts_with("ask 1 (walks made 0 of 12)")),
        "{:?}",
        told(&p)
    );
}

// ---- 4d, main's decision 2026-12-02: string is opportunistic, the run never idles for it

// Wall 16: far-fortress 47227445477 b04 hunted one spider 109 times for no string.
#[test]
fn a_spider_hunted_three_times_is_left_alone() {
    let mut w = night_world();
    add(&mut w, 51, EntityKind::Spider, [5.5, 64.0, 0.5]);
    let mut p = Plan::with_table(Aim::Race, table());
    for i in 0..3 {
        let t = p.string_hunt(&w, 100 + i * 20);
        assert!(matches!(t, Some(Some(Task::Hunt(_)))), "{i}: {t:?}");
    }
    assert!(
        matches!(p.string_hunt(&w, 200), Some(None)),
        "{:?}",
        told(&p)
    );
    assert!(p.refused_prey.contains(&51));
    assert!(
        p.events
            .iter()
            .any(|e| e.what == "bow kit: string hunts spent on Spider 51"
                && e.why.starts_with("3 hunts, no string")),
        "{:?}",
        told(&p)
    );
    assert!(p.string_chance(&w, 220).is_none());
}

#[test]
fn a_seen_spider_in_the_dark_is_taken_off_task_by_any_task() {
    // Under a roof by day (no clock): dark enough, a spider 5 off in sight.
    let mut w = ready_world();
    set(&mut w, (0, 67, 0), BlockKind::Stone);
    add(&mut w, 51, EntityKind::Spider, [5.5, 64.0, 0.5]);
    let mut p = Plan::with_table(Aim::Race, table());
    assert_eq!(
        p.string_chance(&w, 100).map(|x| (x.0, x.1)),
        Some((51, EntityKind::Spider))
    );
    let Some(Some(Task::Hunt(h))) = p.string_hunt(&w, 100) else {
        panic!("{:?}", told(&p));
    };
    assert_eq!(h.prey, 51);
    assert_eq!(h.approach, plan::hunt::Approach::Sighted);
    assert!(h.extra.contains(&ItemKind::String));
    assert_eq!(p.bow_kit.off_task, 1);
    assert!(
        p.events
            .iter()
            .any(|e| e.what == "bow kit: string taken off-task"
                && e.why
                    .starts_with("hunt Spider 51, 5 off, under ground, during idle; off-task 1")),
        "{:?}",
        told(&p)
    );
    // By night under the open sky too.
    let mut w = night_world();
    add(&mut w, 51, EntityKind::Spider, [5.5, 64.0, 0.5]);
    let mut p = Plan::with_table(Aim::Race, table());
    assert!(p.string_chance(&w, 100).is_some(), "{:?}", told(&p));
}

// Wall 15: most spiders in reach were "not in sight"; a heard one is a place to cut toward.
#[test]
fn a_spider_heard_and_not_seen_is_tunnelled_toward_once_a_sound() {
    let mut w = night_world();
    // Its place, sealed in rock under the feet: the sound is all the bot has.
    let deep = cave(&mut w, (5, 54, 0));
    w.step(&Event::Packet(S2c::Sound {
        sound: protocol::SoundRef::Inline("minecraft:entity.spider.ambient".to_owned()),
        source: 5,
        pos: deep,
        volume: 1.0,
        pitch: 1.0,
    }));
    let mut p = Plan::with_table(Aim::Race, table());
    assert!(p.string_chance(&w, 100).is_none());
    assert!(p.bow_kit.heard.is_some(), "{:?}", told(&p));
    let t = p.string_hunt(&w, 100);
    assert!(
        matches!(t, Some(Some(Task::Stairs(_)))),
        "{t:?} {:?}",
        told(&p)
    );
    assert_eq!(p.bow_kit.heard_tunnels, 1);
    assert!(
        p.events
            .iter()
            .any(|e| e.what == "bow kit: string tunnel toward a heard spider at (5, 54, 0)"),
        "{:?}",
        told(&p)
    );
    // The same sound is spent: no second tunnel from it.
    p.task = Task::Idle;
    assert!(p.string_chance(&w, 120).is_none());
    assert!(p.bow_kit.heard.is_none(), "{:?}", told(&p));
}

// Wall 17: far-fortress 47227445477 b00 tunnelled toward a spider in a nest it could hear.
#[test]
fn a_spider_heard_in_a_heard_crowd_is_not_tunnelled_toward_and_the_refusal_noted() {
    let mut w = night_world();
    let deep = cave(&mut w, (5, 54, 0));
    let hear = |w: &mut World, name: &str, pos: [f64; 3]| {
        w.step(&Event::Packet(S2c::Sound {
            sound: protocol::SoundRef::Inline(format!("minecraft:{name}")),
            source: 5,
            pos,
            volume: 1.0,
            pitch: 1.0,
        }));
    };
    // Steps, and two calls from one place, are one mob: no crowd yet.
    hear(&mut w, "entity.zombie.step", [9.5, 54.0, 0.5]);
    hear(&mut w, "entity.zombie.step", [9.5, 54.0, 4.5]);
    hear(&mut w, "entity.skeleton.ambient", [5.5, 54.0, 6.5]);
    hear(&mut w, "entity.skeleton.ambient", [6.5, 54.0, 6.5]);
    let r = bow_kit::parse(bow_kit::GOALS_TOML).unwrap();
    assert_eq!(bow_kit::heard_crowd(&w, &r, deep), 1);
    hear(&mut w, "entity.zombie.ambient", [5.5, 54.0, -6.5]);
    hear(&mut w, "entity.spider.ambient", deep);
    assert_eq!(bow_kit::heard_crowd(&w, &r, deep), 3);
    let mut p = Plan::with_table(Aim::Race, table());
    assert!(p.string_chance(&w, 100).is_none());
    assert!(p.bow_kit.heard.is_some(), "{:?}", told(&p));
    let t = p.string_hunt(&w, 100);
    assert!(t.is_none(), "{t:?} {:?}", told(&p));
    assert_eq!(p.bow_kit.heard_tunnels, 0);
    assert_eq!(p.bow_kit.crowd_refused, 1);
    assert!(
        p.events
            .iter()
            .any(|e| e.what == "bow kit: string refused, a crowd heard about a heard spider"),
        "{:?}",
        told(&p)
    );
    // The nest's next call within 5 s asks nothing again.
    hear(&mut w, "entity.spider.ambient", deep);
    assert!(p.string_chance(&w, 120).is_none());
    assert!(p.bow_kit.heard.is_none(), "{:?}", told(&p));
}

// Wall 11: the fcc65bb9 races met spiders in reach and took none, with nothing noted.
#[test]
fn a_spider_in_reach_passed_is_noted_once_with_its_gate() {
    let passed = |w: &World, why: &str| {
        let mut p = Plan::with_table(Aim::Race, table());
        assert!(p.string_chance(w, 100).is_none(), "{why}");
        assert!(p.string_chance(w, 120).is_none(), "{why}");
        let notes: Vec<_> = p
            .events
            .iter()
            .filter(|e| e.what == "bow kit: spider in reach passed, Spider 51")
            .map(|e| e.why.clone())
            .collect();
        assert_eq!(notes.len(), 1, "{why}: {:?}", told(&p));
        assert!(notes[0].starts_with(why), "{why}: {notes:?}");
    };
    let mut w = ready_world();
    add(&mut w, 51, EntityKind::Spider, [5.5, 64.0, 0.5]);
    passed(&w, "daylight under the open sky");
    let mut w = night_world();
    let deep = cave(&mut w, (5, 50, 0));
    add(&mut w, 51, EntityKind::Spider, deep);
    passed(&w, "not in sight");
    let mut w = night_world();
    add(&mut w, 51, EntityKind::Spider, [5.5, 64.0, 0.5]);
    add(&mut w, 52, EntityKind::Creeper, [-5.5, 64.0, 0.5]);
    passed(&w, "a Creeper 6 off");
}

#[test]
fn no_string_off_task_by_day_in_the_open_out_of_sight_out_of_reach_or_unguarded() {
    let none = |w: &World, why: &str| {
        let mut p = Plan::with_table(Aim::Race, table());
        assert!(p.string_chance(w, 100).is_none(), "{why}");
        assert!(p.string_hunt(w, 100).is_none(), "{why}");
    };
    // By day under the open sky: a spider is not hostile there.
    let mut w = ready_world();
    add(&mut w, 51, EntityKind::Spider, [5.5, 64.0, 0.5]);
    none(&w, "by day in the open");
    // By night: sealed in a cave under the feet, 17 off, a creeper near, a bow held, 3 string.
    let mut w = night_world();
    let deep = cave(&mut w, (5, 50, 0));
    add(&mut w, 51, EntityKind::Spider, deep);
    none(&w, "unseen");
    let mut w = night_world();
    add(&mut w, 51, EntityKind::Spider, [17.5, 64.0, 0.5]);
    none(&w, "out of reach");
    let mut w = night_world();
    add(&mut w, 51, EntityKind::Spider, [5.5, 64.0, 0.5]);
    add(&mut w, 52, EntityKind::Creeper, [-5.5, 64.0, 0.5]);
    none(&w, "a creeper within the flee radius");
    let mut w = night_world();
    add(&mut w, 51, EntityKind::Spider, [5.5, 64.0, 0.5]);
    w.inventory.slots.insert(13, (ItemKind::Bow, 1));
    none(&w, "a bow held");
    let mut w = night_world();
    add(&mut w, 51, EntityKind::Spider, [5.5, 64.0, 0.5]);
    w.inventory.slots.insert(13, (ItemKind::String, 3));
    none(&w, "3 string held");
}

// ---- Wall 9: every spider met in string reach on the Dec 3 races came before the iron armour.

fn unarmoured_night() -> World {
    let mut w = night_world();
    for s in [5, 6, 7] {
        w.inventory.slots.remove(&s);
    }
    w.inventory.slots.insert(36, (ItemKind::StoneSword, 1));
    w
}

#[test]
fn without_the_iron_armour_a_lone_spider_is_taken_with_a_stone_sword_and_health() {
    let mut w = unarmoured_night();
    add(&mut w, 51, EntityKind::Spider, [5.5, 64.0, 0.5]);
    let mut p = Plan::with_table(Aim::Race, table());
    let Some(Some(Task::Hunt(h))) = p.string_hunt(&w, 100) else {
        panic!("{:?}", told(&p));
    };
    assert_eq!(h.prey, 51);
    assert_eq!(p.bow_kit.unarmoured, 1);
    assert!(
        p.events.iter().any(
            |e| e.what == "bow kit: string taken off-task, unarmoured (health 20)"
                && e.why.starts_with("hunt Spider 51, 5 off, by night")
        ),
        "{:?}",
        told(&p)
    );
}

// Wall 10: the 570cc73f races' 8 spider hunts all ended NoPath or NoStand.
#[test]
fn a_seen_spider_with_no_walk_is_tunnelled_toward_within_its_tries() {
    // A pit 7 deep (past path::MAX_FALL) from x 1 to 4, the spider at its floor, seen over the lip.
    let mut w = unarmoured_night();
    for x in 1..=4 {
        for z in -1..=1 {
            for y in 57..=63 {
                set(&mut w, (x, y, z), BlockKind::Air);
            }
        }
    }
    add(&mut w, 51, EntityKind::Spider, [3.5, 57.0, 0.5]);
    let mut p = Plan::with_table(Aim::Race, table());
    let t = p.string_hunt(&w, 100);
    let Some(Some(Task::Stairs(st))) = t else {
        panic!("{t:?} {:?}", told(&p));
    };
    assert_eq!(p.bow_kit.tunnels, 1);
    assert_eq!(p.bow_kit.tunnel_at, Some(st.started));
    assert!(
        p.events
            .iter()
            .any(|e| e.what == "bow kit: string tunnel toward Spider 51"
                && e.why
                    .starts_with("8 off, no walk; try 1 of 4, stretch 1 of 24")),
        "{:?}",
        told(&p)
    );
    // While its stretch runs, no new chance cuts it.
    p.task = Task::Stairs(st);
    assert!(p.string_chance(&w, 120).is_none(), "{:?}", told(&p));
    // Its tries spent: the spider is refused as before.
    p.task = Task::Idle;
    p.bow_kit.tunnel_tries = vec![(51, 4)];
    assert!(
        matches!(p.string_hunt(&w, 140), Some(None)),
        "{:?}",
        told(&p)
    );
    assert!(p.refused_prey.contains(&51));
}

#[test]
fn without_the_iron_armour_no_spider_unguarded_each_refusal_noted_once() {
    let refused = |w: &World, why: &str| {
        let mut p = Plan::with_table(Aim::Race, table());
        assert!(p.string_chance(w, 100).is_none(), "{why}");
        assert!(p.string_chance(w, 120).is_none(), "{why}");
        let notes: Vec<_> = p
            .events
            .iter()
            .filter(|e| e.what.starts_with("bow kit: string chance refused"))
            .map(|e| e.why.clone())
            .collect();
        assert_eq!(notes.len(), 1, "{why}: {:?}", told(&p));
        assert!(notes[0].starts_with(why), "{why}: {notes:?}");
    };
    let mut w = unarmoured_night();
    w.inventory.slots.remove(&36);
    w.inventory.slots.remove(&37);
    add(&mut w, 51, EntityKind::Spider, [5.5, 64.0, 0.5]);
    refused(&w, "no weapon held");
    // A stone pickaxe only: 6 swings at 1.2 a second, 100 ticks, 5 spider hits of 2.
    let mut w = unarmoured_night();
    w.inventory.slots.remove(&36);
    w.player.health = Some(16.0);
    add(&mut w, 51, EntityKind::Spider, [5.5, 64.0, 0.5]);
    refused(&w, "a StonePickaxe fight costs 10 of 16");
    let mut w = unarmoured_night();
    w.inventory.slots.remove(&36);
    add(&mut w, 51, EntityKind::Spider, [5.5, 64.0, 0.5]);
    let mut p = Plan::with_table(Aim::Race, table());
    assert!(
        p.string_chance(&w, 100).is_some(),
        "a stone pickaxe at full health: {:?}",
        told(&p)
    );
    let mut w = unarmoured_night();
    w.player.health = Some(14.0);
    add(&mut w, 51, EntityKind::Spider, [5.5, 64.0, 0.5]);
    refused(&w, "health 14 under 16");
    let mut w = unarmoured_night();
    add(&mut w, 51, EntityKind::CaveSpider, [5.5, 64.0, 0.5]);
    refused(&w, "a cave spider (poison)");
    let mut w = unarmoured_night();
    add(&mut w, 51, EntityKind::Spider, [5.5, 64.0, 0.5]);
    add(&mut w, 52, EntityKind::Zombie, [-9.5, 64.0, 0.5]);
    refused(&w, "Zombie 52 seen 10 off");
    // A zombie out of sight in a sealed cave is not a guard's (no X-ray for entities).
    let mut w = unarmoured_night();
    add(&mut w, 51, EntityKind::Spider, [5.5, 64.0, 0.5]);
    let deep = cave(&mut w, (-5, 50, 0));
    add(&mut w, 52, EntityKind::Zombie, deep);
    let mut p = Plan::with_table(Aim::Race, table());
    assert!(p.string_chance(&w, 100).is_some(), "{:?}", told(&p));
}

// Wall 5: 76 of 99 cobweb cuts of the Dec 2 spawn races were made with no sword and dropped nothing.
#[test]
fn with_no_sword_a_cobweb_is_not_cut_and_is_noted_once() {
    let mut w = ready_world();
    w.inventory.slots.remove(&36);
    set(&mut w, (4, 64, 0), BlockKind::Cobweb);
    assert!(!bow_kit::web_tool(&w));
    let mut p = Plan::with_table(Aim::Race, table());
    for tick in [100, 120] {
        let t = p.bow_kit_string_step(&w, tick);
        assert!(t.is_none(), "{t:?} {:?}", told(&p));
    }
    let said = |s: &str| notes(&p).iter().filter(|x| x.starts_with(s)).count();
    assert_eq!(said("bow kit: cobweb at (4, 64, 0) drops nothing"), 1);
    assert_eq!(said("bow kit: no sword for the cobweb"), 1);
    assert_eq!(said("bow kit: cut Cobweb"), 0);
    assert_eq!(p.bow_kit.webs, 0);
}

#[test]
fn with_stone_held_a_stone_sword_is_made_by_the_cobweb() {
    let mut w = ready_world();
    w.inventory.slots.insert(36, (ItemKind::Cobblestone, 4));
    set(&mut w, (4, 64, 0), BlockKind::Cobweb);
    let mut p = Plan::with_table(Aim::Race, table());
    let t = p.bow_kit_string_step(&w, 100);
    assert!(
        matches!(t, Some(Task::Place(_) | Task::Craft(_))),
        "{t:?} {:?}",
        told(&p)
    );
    assert_eq!(p.bow_kit.web_sword_acts, 1);
    // The acts spent: the cobweb waits.
    p.bow_kit.web_sword_acts = 8;
    assert!(p.bow_kit_string_step(&w, 120).is_none(), "{:?}", told(&p));
    // The sword in hand: cut.
    w.inventory.slots.insert(13, (ItemKind::StoneSword, 1));
    let t = p.bow_kit_string_step(&w, 140);
    assert!(matches!(t, Some(Task::ToLog(_))), "{t:?} {:?}", told(&p));
}

#[test]
fn shears_alone_are_no_tool_for_a_cobwebs_string() {
    let mut w = ready_world();
    w.inventory.slots.insert(36, (ItemKind::Shears, 1));
    assert!(!bow_kit::web_tool(&w));
    w.inventory.slots.insert(36, (ItemKind::WoodenSword, 1));
    assert!(bow_kit::web_tool(&w));
}

// Wall 7: 7 bows made after the kit, all with 0 arrows to the end of the run.
#[test]
fn with_a_bow_held_arrows_are_made_on_the_way() {
    let mut w = ready_world();
    w.inventory.slots.insert(13, (ItemKind::Bow, 1));
    w.inventory.slots.insert(14, (ItemKind::Feather, 2));
    let mut p = Plan::with_table(Aim::Race, table());
    let t = p.bow_kit_string_step(&w, 100);
    assert!(t.is_some(), "{:?}", told(&p));
    assert!(
        notes(&p).iter().any(|x| x == "bow kit: arrows on the way"),
        "{:?}",
        told(&p)
    );
    assert_eq!(p.bow_kit.arrow_acts, 1);
    // Enough arrows: nothing.
    w.inventory.slots.insert(15, (ItemKind::Arrow, 16));
    let mut p = Plan::with_table(Aim::Race, table());
    assert!(p.bow_kit_string_step(&w, 100).is_none(), "{:?}", told(&p));
}

#[test]
fn with_a_bow_held_arrows_lying_in_sight_are_picked_up() {
    let mut w = ready_world();
    w.inventory.slots.insert(13, (ItemKind::Bow, 1));
    item(&mut w, 62, ItemKind::Arrow, [6.5, 64.0, 0.5]);
    let mut p = Plan::with_table(Aim::Race, table());
    let t = p.bow_kit_string_step(&w, 100);
    assert!(matches!(t, Some(Task::Explore(_))), "{t:?} {:?}", told(&p));
    assert!(
        notes(&p)
            .iter()
            .any(|x| x == "bow kit: pick up Arrow at (6, 64, 0)"),
        "{:?}",
        told(&p)
    );
}

#[test]
fn with_no_feathers_and_nothing_lying_no_arrow_step() {
    let mut w = ready_world();
    w.inventory.slots.insert(13, (ItemKind::Bow, 1));
    let mut p = Plan::with_table(Aim::Race, table());
    assert!(p.bow_kit_string_step(&w, 100).is_none(), "{:?}", told(&p));
    assert_eq!(p.bow_kit.arrow_acts, 0);
}

// ---- wall 8: feathers before the descent

#[test]
fn a_chickens_food_hunt_picks_up_its_feathers() {
    let mut w = ready_world();
    w.inventory.slots.insert(41, (ItemKind::CookedBeef, 20));
    add(&mut w, 50, EntityKind::Chicken, [10.5, 64.0, 0.5]);
    let mut p = Plan::with_table(Aim::Race, table());
    p.step(&w);
    let Task::Hunt(h) = &p.task else {
        panic!("{:?}", told(&p));
    };
    assert_eq!(h.prey, 50);
    assert!(h.extra.contains(&ItemKind::Feather), "{:?}", h.extra);
}

#[test]
fn gravel_for_flint_is_put_into_a_snow_layer_beside_the_feet() {
    // Snowy ground: one snow layer on every cell round the feet (race 47054631291 b04 failed 48
    // redigs "in snow"). The layer is replaced, as vanilla does with layers 1.
    let mut w = ready_world();
    for dx in -1..=1 {
        for dz in -1..=1 {
            if (dx, dz) != (0, 0) {
                set(&mut w, (dx, 64, dz), BlockKind::Snow);
            }
        }
    }
    w.inventory.slots.insert(36, (ItemKind::Gravel, 2));
    w.held = 0;
    let mut p = plan::place::Place::new(BlockKind::Gravel, 100).unwrap();
    let (act, status) = p.step(&w, 100);
    assert_eq!(status, plan::place::PlaceStatus::Running);
    assert!(
        matches!(act, Some(world::Act::UseOn { pos, face: 1 }) if pos.y == 63),
        "{act:?}"
    );
}

// ---- walls 24 to 26: the bow and arrows into the readiness stock (supply)

fn supply(p: &mut Plan, on: bool) {
    let r = bow_kit::parse(bow_kit::GOALS_TOML).expect("the goal table's [bow_kit]");
    assert!(r.supply, "supply is on in config/goals.toml");
    p.bow_kit.rules = Some(BowKitRules { supply: on, ..r });
}

// Wall 24: typecraft 47292498798 b11's bow craft put 2 string in the grid and a heard spider's
// tunnel cut it.
#[test]
fn a_bow_craft_running_is_never_cut_for_string() {
    let mut w = ready_world();
    set(&mut w, (0, 67, 0), BlockKind::Stone);
    add(&mut w, 51, EntityKind::Spider, [5.5, 64.0, 0.5]);
    w.inventory.slots.insert(13, (ItemKind::String, 1));
    let bow = data::generated::recipes::RECIPES
        .iter()
        .find(|r| r.id == "bow")
        .expect("the bow's recipe");
    let mut p = Plan::with_table(Aim::Race, table());
    supply(&mut p, true);
    p.task = Task::Craft(plan::craft::Craft::new(bow, 90));
    assert!(p.string_chance(&w, 100).is_none(), "{:?}", told(&p));
    assert!(p.string_chance(&w, 101).is_none(), "{:?}", told(&p));
    let waits = notes(&p)
        .iter()
        .filter(|x| *x == "bow kit: string hunt waits for the craft")
        .count();
    assert_eq!(waits, 1, "{:?}", told(&p));
    // Off: the spider is taken as before.
    let mut p = Plan::with_table(Aim::Race, table());
    supply(&mut p, false);
    p.task = Task::Craft(plan::craft::Craft::new(bow, 90));
    assert!(p.string_chance(&w, 100).is_some(), "{:?}", told(&p));
}

// Wall 25: far-fortress 47295301754 b03 spent its 48 arrow acts in a craft waiting for a table it
// had no wood for, and held a bow, feathers, flint and sticks to the cap with no arrow.
#[test]
fn arrows_with_no_table_wait_without_spending_acts_and_begin_again() {
    let mut w = ready_world();
    w.inventory.slots.remove(&12);
    w.inventory.slots.remove(&9);
    w.inventory.slots.insert(13, (ItemKind::Bow, 1));
    w.inventory.slots.insert(14, (ItemKind::Feather, 2));
    w.inventory.slots.insert(15, (ItemKind::Flint, 1));
    let mut p = Plan::with_table(Aim::Race, table());
    supply(&mut p, true);
    assert!(p.bow_kit_string_step(&w, 100).is_none(), "{:?}", told(&p));
    assert!(p.bow_kit_string_step(&w, 101).is_none(), "{:?}", told(&p));
    assert_eq!(p.bow_kit.arrow_acts, 0);
    let waits = notes(&p)
        .iter()
        .filter(|x| *x == "bow kit: arrows wait for a table")
        .count();
    assert_eq!(waits, 1, "{:?}", told(&p));
    // A table held again: the act goes on.
    w.inventory.slots.insert(12, (ItemKind::CraftingTable, 1));
    assert!(p.bow_kit_string_step(&w, 102).is_some(), "{:?}", told(&p));
    assert_eq!(p.bow_kit.arrow_acts, 1);
    // The acts spent: over, noted once, and begun again bow_retry on.
    let r = p.bow_kit.rules.clone().expect("rules");
    p.bow_kit.arrow_acts = r.arrow_acts;
    assert!(p.bow_kit_string_step(&w, 200).is_none(), "{:?}", told(&p));
    assert!(p.bow_kit_string_step(&w, 201).is_none(), "{:?}", told(&p));
    assert_eq!(
        notes(&p)
            .iter()
            .filter(|x| *x == "bow kit: arrows over")
            .count(),
        1
    );
    assert!(
        p.bow_kit_string_step(&w, 200 + r.bow_retry).is_some(),
        "{:?}",
        told(&p)
    );
    assert!(notes(&p).iter().any(|x| x == "bow kit: arrows begun again"));
    assert_eq!(p.bow_kit.arrow_acts, 1);
}

// Wall 26: a kill's arrows lay when no bow was held (42 skeletons killed within 6, arrows gained
// after 16).
#[test]
fn with_no_bow_a_kills_bow_and_arrows_are_picked_up() {
    let mut w = ready_world();
    item(&mut w, 62, ItemKind::Arrow, [6.5, 64.0, 0.5]);
    item(&mut w, 63, ItemKind::Bow, [4.5, 64.0, 0.5]);
    let mut p = Plan::with_table(Aim::Race, table());
    supply(&mut p, true);
    let t = p.bow_kit_string_step(&w, 100);
    assert!(matches!(t, Some(Task::Explore(_))), "{t:?} {:?}", told(&p));
    let n = notes(&p);
    assert!(n.iter().any(|x| x == "bow kit: drop pickup"), "{n:?}");
    assert!(
        n.iter().any(|x| x == "bow kit: pick up Bow at (4, 64, 0)"),
        "{:?}",
        told(&p)
    );
    assert_eq!(p.bow_kit.drop_picks, 1);
    // Off: a kill's arrows lie with no bow held.
    let mut p = Plan::with_table(Aim::Race, table());
    supply(&mut p, false);
    let _ = p.bow_kit_string_step(&w, 100);
    assert!(
        !notes(&p).iter().any(|x| x.starts_with("bow kit: pick up")),
        "{:?}",
        told(&p)
    );
}

// Wall 27: one night hunt began of 17 kit waits for the night; at the lit portal by night with
// no bow, the kit is taken up for that night, once.
#[test]
fn at_the_portal_by_night_with_no_bow_the_kit_takes_the_night() {
    let w = night_world();
    let mut p = Plan::with_table(Aim::Race, table());
    supply(&mut p, true);
    let t = p.portal_night(&w, 100);
    assert!(t.is_some(), "{:?}", told(&p));
    let _ = p.portal_night(&w, 101);
    let n = notes(&p);
    assert_eq!(
        n.iter()
            .filter(|x| *x == "bow kit: the night at the portal")
            .count(),
        1,
        "{n:?}"
    );
    assert!(n.iter().any(|x| x == "bow kit: night hunt begun"), "{n:?}");
    assert_eq!(p.bow_kit.portal_night, Some(100));
    // By day the bot goes in; with a bow held too; and off, as before.
    let mut day = ready_world();
    at_time(&mut day, 6_000);
    let mut p = Plan::with_table(Aim::Race, table());
    supply(&mut p, true);
    assert!(p.portal_night(&day, 100).is_none(), "{:?}", told(&p));
    let mut armed = night_world();
    armed.inventory.slots.insert(13, (ItemKind::Bow, 1));
    let mut p = Plan::with_table(Aim::Race, table());
    supply(&mut p, true);
    assert!(p.portal_night(&armed, 100).is_none(), "{:?}", told(&p));
    let mut p = Plan::with_table(Aim::Race, table());
    supply(&mut p, false);
    assert!(p.portal_night(&w, 100).is_none(), "{:?}", told(&p));
    assert_eq!(p.bow_kit.portal_night, None);
}
