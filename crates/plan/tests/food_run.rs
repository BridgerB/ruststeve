//! Wall 24 (docs/problems/fortress-search.md, `plan::food_run`) on hand-built Nether worlds: at or
//! under the danger line with the food bar under 18 and nothing to eat, no rest heals, so the bot
//! goes home through the nether portal on record; with food held, or with no portal on record,
//! it does not; and the run is over once the feet are back in the Nether.

use std::sync::Arc;

use data::{BlockKind, ItemKind};
use plan::{Aim, Plan, Task, food_run, home, make};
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

fn table() -> Arc<make::Table> {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../config/goals.toml"
    ))
    .unwrap_or_default();
    let goals: make::Goals = toml::from_str(&text).unwrap_or_else(|e| panic!("goals.toml: {e}"));
    Arc::new(make::Table::new(&goals).unwrap_or_else(|e| panic!("table: {e}")))
}

/// Netherrack to y 63, open air over it; the feet at y 64; hurt, food 17, nothing to eat.
fn nether(pos: [f64; 3]) -> World {
    world_in(home::NETHER, pos)
}

fn world_in(dim: &str, pos: [f64; 3]) -> World {
    let mut sections = vec![section(BlockKind::Netherrack); 4];
    sections.extend(std::iter::repeat_n(section(BlockKind::Air), 12));
    let col = Arc::new(Column { min_y: 0, sections });
    let mut w = World::new();
    w.step(&Event::Packet(S2c::Login {
        entity_id: 1,
        view_distance: 8,
        simulation_distance: 3,
        dimension_type: 3,
        dimension: dim.to_owned(),
        game_type: 0,
    }));
    for x in -3..=3 {
        for z in -3..=3 {
            w.step(&Event::Packet(S2c::LevelChunkWithLight {
                x,
                z,
                column: Arc::clone(&col),
            }));
        }
    }
    w.body = Some(physics::Body {
        pos,
        on_ground: true,
        ..physics::Body::default()
    });
    w.player.pos = Some(pos);
    w.player.health = Some(6.2);
    w.player.food = Some(17);
    w.inventory.slots.insert(36, (ItemKind::IronSword, 1));
    w.inventory.slots.insert(37, (ItemKind::StonePickaxe, 1));
    w.inventory.slots.insert(38, (ItemKind::Netherrack, 64));
    w.held = 0;
    w
}

/// A two-wide, three-high column of portal blocks at x 40..41, z 0, on the floor, seen.
fn portal(w: &mut World) {
    for x in 40..=41 {
        for y in 64..=66 {
            w.step(&Event::Packet(S2c::BlockUpdate {
                pos: (x, y, 0),
                state: state(BlockKind::NetherPortal),
            }));
            let seen = memory::Seen::check(
                home::NETHER,
                (x, y, 0),
                state(BlockKind::NetherPortal),
                [Some(0); 6],
                Some(memory::sight::Source::Walked),
            )
            .unwrap_or_else(|| panic!("seen"));
            w.memory.record(seen, 1);
        }
    }
}

fn notes(p: &Plan) -> Vec<String> {
    p.events
        .iter()
        .map(|e| format!("{} ({})", e.what, e.why))
        .collect()
}

#[test]
fn no_rest_heals_so_the_run_goes_to_the_portal() {
    let mut w = nether([0.5, 64.0, 0.5]);
    portal(&mut w);
    let mut p = Plan::with_table(Aim::Race, table());
    let t = p.food_run_task(&w, 100);
    let n = notes(&p);
    assert!(
        n.iter()
            .any(|n| n.starts_with("food run: back through the portal at (40, 64, 0)")),
        "{n:#?}"
    );
    assert_eq!(p.food_run.begun, 1);
    // A leg toward it (the way home's: `portal_way`, a far walk or the tunnel), never the rest.
    assert!(t.is_some_and(|t| !matches!(t, Task::Idle)), "{n:#?}");
}

#[test]
fn food_held_or_over_the_danger_line_is_no_run() {
    let mut w = nether([0.5, 64.0, 0.5]);
    portal(&mut w);
    w.inventory.slots.insert(10, (ItemKind::CookedBeef, 2));
    let mut p = Plan::with_table(Aim::Race, table());
    assert!(p.food_run_task(&w, 100).is_none());
    assert_eq!(p.food_run.begun, 0);
    w.inventory.slots.remove(&10);
    w.player.health = Some(12.0);
    assert!(p.food_run_task(&w, 120).is_none());
    assert_eq!(p.food_run.begun, 0);
    assert!(food_run::wanted(Some(8.0), 8.0, Some(17), false));
    assert!(!food_run::wanted(Some(8.0), 8.0, Some(18), false));
}

#[test]
fn no_portal_on_record_is_the_cover_rest() {
    let w = nether([0.5, 64.0, 0.5]);
    let mut p = Plan::with_table(Aim::Race, table());
    assert!(p.food_run_task(&w, 100).is_none());
    let n = notes(&p);
    assert!(
        n.iter()
            .any(|n| n.starts_with("food run: no portal on record")),
        "{n:#?}"
    );
    assert_eq!(p.food_run.begun, 0);
    assert!(p.food_run.refused_until > 100);
}

#[test]
fn back_in_the_nether_the_run_is_over() {
    let mut w = nether([0.5, 64.0, 0.5]);
    portal(&mut w);
    w.player.health = Some(20.0);
    w.player.food = Some(20);
    let mut p = Plan::with_table(Aim::Race, table());
    p.food_run.since = Some(10);
    p.food_run.out_at = Some(500);
    p.food_run.back = true;
    assert!(p.food_run_task(&w, 900).is_none());
    assert_eq!(p.food_run.returned, 1);
    assert!(p.food_run.since.is_none());
    let n = notes(&p);
    assert!(
        n.iter()
            .any(|n| n.starts_with("food run: back in the Nether")),
        "{n:#?}"
    );
}

#[test]
fn a_run_that_comes_no_nearer_is_given_up() {
    let mut w = nether([0.5, 64.0, 0.5]);
    portal(&mut w);
    let mut p = Plan::with_table(Aim::Race, table());
    let _ = p.food_run_task(&w, 100);
    assert_eq!(p.food_run.begun, 1);
    let _ = p.food_run_task(&w, 100 + food_run::LEG_STALL_TICKS + 20);
    assert_eq!(p.food_run.given_up, 1);
    assert!(p.food_run.since.is_none());
    // Not again before `RETRY_AFTER`.
    let _ = p.food_run_task(&w, 100 + food_run::LEG_STALL_TICKS + 40);
    assert_eq!(p.food_run.begun, 1);
}

/// Race 48116257575 (why probe 48128526863): lava behind the portal, so no route enters it; from
/// the front's tunnel cell the run steps in straight, the route not asked.
#[test]
fn lava_behind_the_portal_the_front_steps_in_straight() {
    let mut w = nether([40.5, 64.0, 2.5]);
    portal(&mut w);
    for x in 39..=42 {
        w.step(&Event::Packet(S2c::BlockUpdate {
            pos: (x, 64, -1),
            state: state(BlockKind::Lava),
        }));
    }
    for y in 64..=66 {
        for x in [39, 42] {
            w.step(&Event::Packet(S2c::BlockUpdate {
                pos: (x, y, 0),
                state: state(BlockKind::Obsidian),
            }));
        }
    }
    let mut p = Plan::with_table(Aim::Race, table());
    let t = p.food_run_task(&w, 100);
    let n = notes(&p);
    assert!(matches!(t, Some(Task::Enter(_))), "{n:#?}");
    assert_eq!(p.food_run.step_ins, 1);
    assert!(
        n.iter()
            .any(|n| n.starts_with("food run: step into the portal at (40, 64, 0)")),
        "{n:#?}"
    );
}

fn set(w: &mut World, c: (i32, i32, i32), k: BlockKind) {
    w.step(&Event::Packet(S2c::BlockUpdate {
        pos: c,
        state: state(k),
    }));
}

/// Race 48140663006 (why probe 48148097858): the overworld portal at (-366, -53, -30) has
/// deepslate south and a pit north whose floor is a block down; out of the portal over the drop.
#[test]
fn out_of_a_portal_facing_a_pit_the_run_steps_down_into_it() {
    let mut w = world_in(home::OVERWORLD, [0.5, 64.0, 0.5]);
    for y in 64..=66 {
        set(&mut w, (0, y, 0), BlockKind::NetherPortal);
        set(&mut w, (1, y, 0), BlockKind::NetherPortal);
        set(&mut w, (-1, y, 0), BlockKind::Obsidian);
        set(&mut w, (2, y, 0), BlockKind::Obsidian);
        set(&mut w, (0, y, 1), BlockKind::Netherrack);
        set(&mut w, (1, y, 1), BlockKind::Netherrack);
    }
    set(&mut w, (0, 63, 0), BlockKind::Obsidian);
    set(&mut w, (0, 63, -1), BlockKind::Air);
    let mut p = Plan::with_table(Aim::Race, table());
    p.food_run.since = Some(10);
    let t = p.food_run_task(&w, 100);
    let n = notes(&p);
    assert!(matches!(t, Some(Task::Explore(_))), "{n:#?}");
    assert!(
        n.iter()
            .any(|n| n.starts_with("home: out of the portal to (0, 63, -1)")),
        "{n:#?}"
    );
    assert_eq!(p.food_run.arrived, 1);
}

/// Race 48151366480 (wall 25): five stairs up from the overworld portal the bot stood in a cave
/// pocket, air over the head and round it on every side, more than `stairs::ROCK_FROM` from where
/// the climb began; every heading refused as a cave and the bot idled 24,000 ticks. The climb
/// begins again at the feet, its refused ways up forgotten, and the stairs go up from there.
#[test]
fn boxed_in_a_cave_pocket_the_climb_begins_again_at_the_feet() {
    let col = Arc::new(Column {
        min_y: 0,
        sections: vec![section(BlockKind::Stone); 16],
    });
    let mut w = world_in(home::OVERWORLD, [0.5, 64.0, 0.5]);
    for x in -3..=3 {
        for z in -3..=3 {
            w.step(&Event::Packet(S2c::LevelChunkWithLight {
                x,
                z,
                column: Arc::clone(&col),
            }));
        }
    }
    // A tall cave over the head (no ceiling within 8, so no shaft pillars through it: the
    // race's "arrival: no shaft from (-361, -49, -31)").
    for y in 66..=73 {
        set(&mut w, (0, y, 0), BlockKind::Air);
    }
    for c in [
        (0, 64, 0),
        (0, 65, 0),
        (1, 65, 0),
        (-1, 65, 0),
        (0, 65, 1),
        (0, 65, -1),
    ] {
        set(&mut w, c, BlockKind::Air);
    }
    let mut p = Plan::with_table(Aim::Race, table());
    p.food_run.since = Some(10);
    p.ender.home.arrived_at = Some(10);
    p.ender.home.climb_begun = true;
    p.ender.home.climb_from = Some((-6, 64, 0));
    // The arrival first (its counters start fresh), then every way up spent here, the first of
    // them refused for good.
    let _ = p.food_run_task(&w, 100);
    p.surface_tries = 8;
    p.surface_target = None;
    p.refused.insert((24, 88, 0), (u64::MAX, 3));
    p.events.clear();
    let t = p.food_run_task(&w, 120);
    let n = notes(&p);
    let Some(Task::Stairs(s)) = t else {
        panic!("{t:?} {n:#?}");
    };
    assert_eq!(s.rock, Some((0, 64, 0)), "{n:#?}");
    assert!(
        n.iter()
            .any(|n| n.starts_with("home: the climb begun again at (0, 64, 0)")),
        "{n:#?}"
    );
    assert!(
        n.iter()
            .any(|n| n.starts_with("stairs up toward the surface at (24, 88, 0)")),
        "{n:#?}"
    );
    assert_eq!(p.ender.home.climb_restarts, 1);
}
