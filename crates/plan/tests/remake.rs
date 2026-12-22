//! fx-ready (#167, docs/problems/lean-gate.md wall 5): on cast first's descent the wood is not
//! spent on remakes: no new crafting table while one placed stands at hand (it is taken up), and
//! no new stone pickaxe toward the nether kit while one with spare uses is held. Hand-built
//! worlds (the helpers are tests/cast_first.rs's).

use std::sync::Arc;

use data::{BlockKind, ItemKind};
use protocol::S2c;
use protocol::chunk::{Column, Paletted, Section};
use protocol::slot::Wear;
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

/// Four sections of stone, then air; chunks -4 to 4; the bot at (0.5, 64, 0.5) by day, under
/// the open sky.
fn world() -> World {
    let mut sections: Vec<Section> = (0..4).map(|_| section(BlockKind::Stone)).collect();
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
    for x in -4..=4 {
        for z in -4..=4 {
            w.step(&Event::Packet(S2c::LevelChunkWithLight {
                x,
                z,
                column: Arc::clone(&col),
            }));
        }
    }
    w.step(&Event::Packet(S2c::SetTime {
        game_time: 1_000,
        clocks: vec![protocol::ClockUpdate {
            clock: protocol::OVERWORLD_CLOCK,
            total_ticks: 1_000,
            partial_tick: 0.0,
            rate: 1.0,
        }],
    }));
    let pos = [0.5, 64.0, 0.5];
    w.body = Some(physics::Body {
        pos,
        on_ground: true,
        ..physics::Body::default()
    });
    w.player.pos = Some(pos);
    w.player.health = Some(20.0);
    w.player.food = Some(20);
    w.player.saturation = Some(5.0);
    w
}

/// The cast's kit whole on the lean route (tests/cast_first.rs), the stocking's logs, and the
/// makings of stone pickaxes (sticks, cobblestone): the bot on cast first's descent.
fn kit_world() -> World {
    let mut w = world();
    for (slot, item, n) in [
        (36, ItemKind::StonePickaxe, 1),
        (37, ItemKind::IronSword, 1),
        (38, ItemKind::WaterBucket, 1),
        (39, ItemKind::Bucket, 1),
        (40, ItemKind::FlintAndSteel, 1),
        (41, ItemKind::IronPickaxe, 1),
        (14, ItemKind::OakLog, world::stage::READY_LOGS as i32),
        (15, ItemKind::Stick, 8),
        (16, ItemKind::Cobblestone, 32),
    ] {
        w.inventory.slots.insert(slot, (item, n));
    }
    w.held = 0;
    w
}

/// A crafting table placed at `pos`, seen.
fn place_table(w: &mut World, pos: (i32, i32, i32)) {
    w.step(&Event::Packet(S2c::BlockUpdate {
        pos,
        state: state(BlockKind::CraftingTable),
    }));
    for _ in 0..64 {
        w.look_round();
    }
}

/// The stone pickaxe in slot 36 worn under `spare_uses` (no spare).
fn worn(mut w: World) -> World {
    w.inventory.wear.insert(
        36,
        Wear {
            damage: Some(120),
            max_damage: None,
        },
    );
    w
}

fn table() -> Arc<plan::make::Table> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let goals: plan::make::Goals = toml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    Arc::new(plan::make::Table::new(&goals).unwrap())
}

/// A race plan on cast first's descent: the second stocking skipped (`readied`).
fn descent_plan(cast_first: bool) -> plan::Plan {
    let mut p = plan::Plan::with_table(plan::Aim::Race, table());
    p.stocked = true;
    p.cast_first = cast_first;
    // The portal gate off (config/route.toml portal_gate is on since Dec 22): its rows come
    // before what these tests are of, and have their own tests (plan::portal_gate).
    p.portal_gate = false;
    p
}

fn notes(p: &plan::Plan) -> Vec<String> {
    p.events_since(0)
        .iter()
        .map(|e| format!("{}: {} ({})", e.tick, e.what, e.why))
        .collect()
}

fn run(w: &World, p: &mut plan::Plan, ticks: u64) -> Vec<String> {
    for t in 0..ticks {
        let mut w = w.clone();
        w.ticks = t;
        let _ = p.step(&w);
    }
    notes(p)
}

fn has(all: &[String], part: &str) -> usize {
    all.iter().filter(|n| n.contains(part)).count()
}

/// The needs planner's crafting-table step (config/goals.toml's recipes).
fn craft_table_row(t: &plan::make::Table) -> plan::make::Row {
    t.producers
        .iter()
        .find(|r| r.id == "craft:crafting_table")
        .cloned()
        .unwrap()
}

/// One fresh stone pickaxe held (the old count, `spare_pickaxes` 2, began the spare row here and
/// made up to the nether kit's 4): no spare row on the descent, the refusal noted once.
#[test]
fn one_fresh_pickaxe_is_no_reason_for_another_on_the_descent() {
    let w = kit_world();
    let rules = table().survival.clone();
    assert_eq!(plan::fresh_pickaxes(&w, rules.spare_uses), 1);
    assert!(plan::spares_due(&w, &rules, false), "the old count");
    let mut p = descent_plan(true);
    let all = run(&w, &mut p, 20);
    assert!(p.readied, "{all:#?}");
    assert_eq!(has(&all, ": spare pickaxes ("), 0, "{all:#?}");
    assert_eq!(
        has(
            &all,
            ": remake refused: stone pickaxe, one with spare uses held ("
        ),
        1,
        "{all:#?}"
    );
    assert!(!p.sparing);
}

/// None with spare uses held: the spare row begins (under 1), and stops at the first one made;
/// the table its craft was made at is taken up.
#[test]
fn with_none_fresh_one_is_made_and_the_row_stops_there() {
    let w = worn(kit_world());
    let mut p = descent_plan(true);
    let all = run(&w, &mut p, 1);
    assert_eq!(
        has(
            &all,
            ": spare pickaxes (0 stone pickaxes with 40 uses or more held, under 1"
        ),
        1,
        "{all:#?}"
    );
    assert!(p.sparing);
    // The pickaxe is made at a placed table, none held now; the new one in the hand (so the
    // step is not spent putting it there), the worn one in the pack.
    let mut after = kit_world();
    after
        .inventory
        .slots
        .insert(17, (ItemKind::StonePickaxe, 1));
    after.inventory.wear.insert(
        17,
        Wear {
            damage: Some(120),
            max_damage: None,
        },
    );
    place_table(&mut after, (2, 64, 0));
    // The first phase's craft is done (the world here does not run it): the planner chooses again.
    p.task = plan::Task::Idle;
    let all = run(&after, &mut p, 20);
    assert_eq!(
        has(
            &all,
            ": remake refused: stone pickaxe, one with spare uses held (1 of the nether kit's 4"
        ),
        1,
        "{all:#?}"
    );
    assert_eq!(has(&all, ": spare pickaxes held ("), 1, "{all:#?}");
    assert!(has(&all, ": dig the table (2, 64, 0)") >= 1, "{all:#?}");
    assert!(!p.sparing);
}

/// The switch off: the row's old count (one fresh held is no spare).
#[test]
fn off_cast_first_the_old_count_stands() {
    let w = kit_world();
    let mut p = descent_plan(false);
    p.readied = true;
    let all = run(&w, &mut p, 20);
    assert_eq!(has(&all, ": remake refused: stone pickaxe"), 0, "{all:#?}");
}

/// The planner's next step a new table with one placed in reach and none held: the placed one
/// is dug instead (a log saved); a little further, walked back to; none placed, or one held, or
/// before the descent, the craft stands.
#[test]
fn a_table_at_hand_is_taken_up_not_crafted_again() {
    let t = table();
    let row = craft_table_row(&t);
    let craft = plan::make::Choice::Act(&row);

    let mut w = kit_world();
    place_table(&mut w, (2, 64, 0));
    let mut p = descent_plan(true);
    p.readied = true;
    let task = p.table_remake_refused(&w, &craft, 5);
    assert!(matches!(task, Some(plan::Task::Dig(_))), "{task:?}");
    let all = notes(&p);
    assert_eq!(
        has(&all, ": remake refused: crafting table, one at hand ("),
        1,
        "{all:#?}"
    );

    // Beyond a dig's reach but at hand: walked back to.
    let mut far = kit_world();
    place_table(&mut far, (5, 64, 0));
    let mut p = descent_plan(true);
    p.readied = true;
    let task = p.table_remake_refused(&far, &craft, 5);
    assert!(matches!(task, Some(plan::Task::Explore(_))), "{task:?}");

    // None placed.
    let mut p = descent_plan(true);
    p.readied = true;
    assert!(p.table_remake_refused(&kit_world(), &craft, 5).is_none());
    // One held already.
    let mut held = w.clone();
    held.inventory
        .slots
        .insert(18, (ItemKind::CraftingTable, 1));
    assert!(p.table_remake_refused(&held, &craft, 5).is_none());
    // Not on the descent yet (the kit not whole), or the switch off.
    let mut p = descent_plan(true);
    assert!(p.table_remake_refused(&w, &craft, 5).is_none());
    let mut p = descent_plan(false);
    p.readied = true;
    assert!(p.table_remake_refused(&w, &craft, 5).is_none());
    // Another craft (a stone pickaxe) is never refused here.
    let pick = t
        .producers
        .iter()
        .find(|r| r.id == "craft:stone_pickaxe")
        .cloned()
        .unwrap();
    let mut p = descent_plan(true);
    p.readied = true;
    assert!(
        p.table_remake_refused(&w, &plan::make::Choice::Act(&pick), 5)
            .is_none()
    );
}
