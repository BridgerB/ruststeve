//! Issue 78 wall 6 (docs/problems/food.md): after dusk the wood gather never walks to a log; it
//! shelters with what the bot has. Hand-built worlds; a small stand-in for the server applies
//! the planner's digs and placings between steps.

use std::sync::Arc;

use data::{BlockKind, ItemKind};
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

/// Sections from y 0 up: `ground` (16 blocks each) then air; chunks -4 to 4; an oak tree's log
/// 20 blocks off; the bot at (0.5, top, 0.5), the clock at `day_time`.
fn world(ground: &[BlockKind], day_time: i64) -> World {
    let mut sections: Vec<Section> = ground.iter().map(|k| section(*k)).collect();
    sections.extend(std::iter::repeat_n(
        section(BlockKind::Air),
        16 - ground.len(),
    ));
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
    let top = 16.0 * ground.len() as f64;
    for y in 0..4 {
        w.step(&Event::Packet(S2c::BlockUpdate {
            pos: (20, top as i32 + y, 0),
            state: state(BlockKind::OakLog),
        }));
    }
    w.step(&Event::Packet(S2c::SetTime {
        game_time: day_time,
        clocks: vec![protocol::ClockUpdate {
            clock: protocol::OVERWORLD_CLOCK,
            total_ticks: day_time,
            partial_tick: 0.0,
            rate: 1.0,
        }],
    }));
    stand(&mut w, [0.5, top, 0.5]);
    // The sight rule's looks, as the world runs them on the bot's moves: the log is seen by a
    // ray (no X-ray), so the wood gather has it.
    for _ in 0..64 {
        w.look_round();
    }
    w.player.health = Some(20.0);
    w.player.food = Some(20);
    w.player.saturation = Some(5.0);
    w
}

fn stand(w: &mut World, pos: [f64; 3]) {
    w.body = Some(physics::Body {
        pos,
        on_ground: true,
        ..physics::Body::default()
    });
    w.player.pos = Some(pos);
}

fn race_plan() -> plan::Plan {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let goals: plan::make::Goals = toml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let mut p = plan::Plan::with_table(
        plan::Aim::Race,
        Arc::new(plan::make::Table::new(&goals).unwrap()),
    );
    p.stocked = true;
    p
}

fn notes(p: &plan::Plan) -> Vec<String> {
    p.events_since(0)
        .iter()
        .map(|e| format!("{}: {} ({})", e.tick, e.what, e.why))
        .collect()
}

/// By day the wood gather walks to the log it has seen.
#[test]
fn by_day_the_log_walk_is_taken() {
    let w = world(&[BlockKind::Stone; 4], 1_000);
    let mut p = race_plan();
    for t in 0..3 {
        let mut w = w.clone();
        w.ticks = t;
        let _ = p.step(&w);
    }
    let all = notes(&p);
    assert!(
        all.iter()
            .any(|n| n.contains(": walk to log (20, 64, 0) (")),
        "{all:#?}"
    );
    assert!(
        !all.iter()
            .any(|n| n.contains("wood: no log walk after dusk")),
        "{all:#?}"
    );
}

/// At dusk the log walk is refused, noted once, and with nothing to shelter in on stone and
/// nothing held the bot waits where it stands.
#[test]
fn at_dusk_the_log_walk_is_refused_and_noted_once() {
    let w = world(&[BlockKind::Stone; 4], 11_800);
    let mut p = race_plan();
    for t in 0..20 {
        let mut w = w.clone();
        w.ticks = t;
        let _ = p.step(&w);
    }
    let all = notes(&p);
    assert_eq!(
        all.iter()
            .filter(|n| n.contains(": wood: no log walk after dusk (Some((20, 64, 0)) at 20) ("))
            .count(),
        1,
        "{all:#?}"
    );
    assert!(
        !all.iter()
            .any(|n| n.contains("walk to log") || n.contains("no log in view at least")),
        "{all:#?}"
    );
    assert!(
        all.iter().any(|n| n.contains(": night: no shelter (")),
        "{all:#?}"
    );
}

/// The stand-in server: a dig the planner chose is done at once (the block gone, its drop in the
/// held slot, the bot down a block when it was under the feet); a walk to a cell puts the body
/// there; a placing sets the block on the clicked face.
fn serve(w: &mut World, p: &mut plan::Plan, dug: &mut Vec<(i32, i32, i32)>) {
    match &p.task {
        plan::Task::Dig(d) => {
            let c = d.target;
            let k = w.block_at(world::BlockPos::new(c.0, c.1, c.2));
            w.step(&Event::Packet(S2c::BlockUpdate {
                pos: c,
                state: state(BlockKind::Air),
            }));
            if let Some(item) = k.and_then(|k| ItemKind::from_name(k.name()?)) {
                let n = w.inventory.slots.get(&36).map_or(0, |s| s.1);
                w.inventory.slots.insert(36, (item, n + 1));
                w.held = 0;
            }
            let body = w.body.unwrap();
            let feet = plan::path::feet_cell(body.pos);
            if c == (feet.0, feet.1 - 1, feet.2) {
                stand(w, [body.pos[0], body.pos[1] - 1.0, body.pos[2]]);
            }
            dug.push(c);
            p.task = plan::Task::Idle;
        }
        plan::Task::Explore(walk) => {
            let c = walk.target;
            stand(
                w,
                [f64::from(c.0) + 0.5, f64::from(c.1), f64::from(c.2) + 0.5],
            );
            p.task = plan::Task::Idle;
        }
        _ => {}
    }
    for a in p.take_acts() {
        if let world::Act::UseOn { pos, face } = a {
            let (dx, dy, dz) = match face {
                0 => (0, -1, 0),
                1 => (0, 1, 0),
                2 => (0, 0, -1),
                3 => (0, 0, 1),
                4 => (-1, 0, 0),
                _ => (1, 0, 0),
            };
            let cell = (pos.x + dx, pos.y + dy, pos.z + dz);
            let Some((item, n)) = w.inventory.slots.get(&36).copied() else {
                continue;
            };
            let Some(b) = item.name().and_then(BlockKind::from_name) else {
                continue;
            };
            w.step(&Event::Packet(S2c::BlockUpdate {
                pos: cell,
                state: state(b),
            }));
            if n > 1 {
                w.inventory.slots.insert(36, (item, n - 1));
            } else {
                w.inventory.slots.remove(&36);
            }
        }
    }
}

/// Main's case: empty hands at dusk on seen red sand over terracotta. Dirt and sand break by
/// hand in under 40 ticks, terracotta does not; red sand falls, so no pocket opens beside the
/// shaft and no red sand goes over the head. The bot digs in three deep, and the note says it
/// is uncovered; all of it well before night (fewer steps than the 742 ticks to dusk).
#[test]
fn empty_hands_on_red_sand_dig_in_by_hand_before_night() {
    let mut w = world(
        &[
            BlockKind::Terracotta,
            BlockKind::Terracotta,
            BlockKind::Terracotta,
            BlockKind::RedSand,
        ],
        11_800,
    );
    let mut p = race_plan();
    let mut dug = Vec::new();
    let mut steps = 0;
    for t in 0..400 {
        w.ticks = t;
        let _ = p.step(&w);
        serve(&mut w, &mut p, &mut dug);
        steps = t;
        if notes(&p)
            .iter()
            .any(|n| n.contains(": night: dug in by hand ("))
        {
            break;
        }
    }
    let all = notes(&p);
    assert!(
        all.iter()
            .any(|n| n.contains(": night: dug in by hand (") && n.contains("RedSand")),
        "{all:#?}"
    );
    assert_eq!(dug, [(0, 63, 0), (0, 62, 0), (0, 61, 0)], "{all:#?}");
    assert!(steps < 742, "{steps}");
    assert!(!all.iter().any(|n| n.contains("walk to log")), "{all:#?}");
}

/// On dirt, which stays put, the shaft gets its pocket and the mouth is sealed with the dug dirt:
/// three down, two beside, two placed on the shaft's floor.
#[test]
fn on_dirt_the_pocket_is_dug_and_sealed() {
    let mut w = world(
        &[
            BlockKind::Stone,
            BlockKind::Stone,
            BlockKind::Stone,
            BlockKind::Dirt,
        ],
        11_800,
    );
    let mut p = race_plan();
    let mut dug = Vec::new();
    for t in 0..400 {
        w.ticks = t;
        let _ = p.step(&w);
        serve(&mut w, &mut p, &mut dug);
        if notes(&p)
            .iter()
            .any(|n| n.contains(": night: dug in by hand ("))
        {
            break;
        }
    }
    let all = notes(&p);
    assert!(
        all.iter()
            .any(|n| n.contains(": night: dug in by hand (") && n.contains("sealed with 2 blocks")),
        "{all:#?}"
    );
    assert_eq!(dug.len(), 5, "{dug:?}");
    for c in [(0, 61, 0), (0, 62, 0)] {
        assert_eq!(
            w.block_at(world::BlockPos::new(c.0, c.1, c.2)),
            Some(BlockKind::Dirt),
            "{c:?} sealed: {all:#?}"
        );
    }
}

/// Approach 12 (issue 81, docs/problems/recovery.md): a pickaxe held at dusk in the wood gather
/// works the night under ground (its mine row's stairs down) instead of sheltering or waiting.
fn night_with(item: ItemKind) -> Vec<String> {
    let mut w = world(&[BlockKind::Stone; 4], 11_800);
    w.inventory.slots.insert(36, (item, 1));
    w.held = 0;
    let mut p = race_plan();
    for t in 0..20 {
        let mut w = w.clone();
        w.ticks = t;
        let _ = p.step(&w);
    }
    notes(&p)
}

#[test]
fn a_stone_pickaxe_mines_iron_through_the_night() {
    let all = night_with(ItemKind::StonePickaxe);
    assert_eq!(
        all.iter()
            .filter(|n| n.contains(": night: mining (mine-iron) ("))
            .count(),
        1,
        "{all:#?}"
    );
    assert!(
        !all.iter()
            .any(|n| n.contains(": night: no shelter (") || n.contains("walk to log")),
        "{all:#?}"
    );
}

/// Approach 12b (issue 81): a tree beside the bot is still dug after dusk; the far one is not.
#[test]
fn a_near_log_is_dug_after_dusk() {
    let mut w = world(&[BlockKind::Stone; 4], 11_800);
    for y in 0..4 {
        w.step(&Event::Packet(S2c::BlockUpdate {
            pos: (3, 64 + y, 0),
            state: state(BlockKind::OakLog),
        }));
    }
    for _ in 0..64 {
        w.look_round();
    }
    let mut p = race_plan();
    for t in 0..5 {
        let mut w = w.clone();
        w.ticks = t;
        let _ = p.step(&w);
    }
    let all = notes(&p);
    assert!(
        all.iter()
            .any(|n| n.contains(": night: near log (3, 64, 0) at 3 (")),
        "{all:#?}"
    );
    assert!(
        !all.iter().any(|n| n.contains(": night: no shelter (")),
        "{all:#?}"
    );
}

/// Approach 12 (issue 81): grass drops dirt, not itself; it is still dug in by hand (8 of 13 bare
/// nights in race 47365763085 stood on grass).
#[test]
fn on_grass_the_bot_digs_in_by_hand() {
    let mut w = world(
        &[
            BlockKind::Stone,
            BlockKind::Stone,
            BlockKind::Stone,
            BlockKind::GrassBlock,
        ],
        11_800,
    );
    let mut p = race_plan();
    let mut dug = Vec::new();
    for t in 0..400 {
        w.ticks = t;
        let _ = p.step(&w);
        serve(&mut w, &mut p, &mut dug);
        if notes(&p)
            .iter()
            .any(|n| n.contains(": night: dug in by hand ("))
        {
            break;
        }
    }
    let all = notes(&p);
    assert!(
        all.iter().any(|n| n.contains(": night: dug in by hand (")),
        "{all:#?}"
    );
    assert!(
        !all.iter().any(|n| n.contains(": night: no shelter (")),
        "{all:#?}"
    );
}

/// Under the travel reserve (a stone pickaxe with 40 uses left) the night is not mined: the digs
/// to get back out are kept (race 47372149200 rs-l00-b04 mined its pickaxes to none at y 18).
#[test]
fn a_worn_pickaxe_keeps_its_digs_and_shelters() {
    let mut w = world(&[BlockKind::Stone; 4], 11_800);
    w.inventory.slots.insert(36, (ItemKind::StonePickaxe, 1));
    w.inventory.wear.insert(
        36,
        protocol::slot::Wear {
            damage: Some(91),
            max_damage: Some(131),
        },
    );
    w.held = 0;
    let mut p = race_plan();
    for t in 0..20 {
        let mut w = w.clone();
        w.ticks = t;
        let _ = p.step(&w);
    }
    let all = notes(&p);
    let held_back: Vec<&String> = all
        .iter()
        .filter(|n| n.contains(": night: mining held back (mine-iron) ("))
        .collect();
    assert_eq!(held_back.len(), 1, "{all:#?}");
    assert!(
        !all.iter()
            .any(|n| n.contains(": night: mining (mine-iron) (")),
        "{all:#?}"
    );
}

/// Approach 12b's guard: just hurt (an arrow from a shooter unseen), the near log is not walked to.
#[test]
fn a_near_log_is_held_while_hurt() {
    let mut w = world(&[BlockKind::Stone; 4], 11_800);
    for y in 0..4 {
        w.step(&Event::Packet(S2c::BlockUpdate {
            pos: (3, 64 + y, 0),
            state: state(BlockKind::OakLog),
        }));
    }
    for _ in 0..64 {
        w.look_round();
    }
    w.hurt_from = Some((w.session.server_ticks, 0.0));
    let mut p = race_plan();
    for t in 0..5 {
        let mut w = w.clone();
        w.ticks = t;
        let _ = p.step(&w);
    }
    let all = notes(&p);
    assert!(
        all.iter()
            .any(|n| n.contains(": night: near log held (hurt at ")),
        "{all:#?}"
    );
    assert!(
        !all.iter().any(|n| n.contains(": night: near log (")),
        "{all:#?}"
    );
}

/// fx-ready (#167, docs/problems/ready-night.md wall 1): the race's kit held (the gear, a water
/// bucket, a bucket, flint and steel) and a pickaxe, not yet readied: the clean flow's second
/// stocking under the open sky.
fn kit_world(day_time: i64) -> World {
    let mut w = world(&[BlockKind::Stone; 4], day_time);
    for (slot, item) in [
        (36, ItemKind::StonePickaxe),
        (37, ItemKind::IronSword),
        (38, ItemKind::WaterBucket),
        (39, ItemKind::Bucket),
        (40, ItemKind::FlintAndSteel),
        (9, ItemKind::IronHelmet),
        (10, ItemKind::IronChestplate),
        (11, ItemKind::IronLeggings),
        // The lean route's gear (config/route.toml): the kit is made with the iron pickaxe held;
        // without it the planner works the gear-lean row and the kit's stocking never begins.
        (41, ItemKind::IronPickaxe),
    ] {
        w.inventory.slots.insert(slot, (item, 1));
    }
    w.held = 0;
    w
}

/// Race 47885744408's rs-l00-b03: at dusk the night's mine cut a stair down under rock, the kit's
/// climb cut one back up to the sky, 38 times over 7,000 ticks. With the kit's stocking under way
/// the night is not mined: held back, noted once a night.
#[test]
fn the_kit_stocking_is_not_mined_at_night() {
    // Raw meat held: the stocking is at its cook, whose fuel is the wood gather the night meets.
    let mut w = kit_world(11_800);
    w.inventory.slots.insert(12, (ItemKind::Mutton, 4));
    let mut p = race_plan();
    for t in 0..20 {
        let mut w = w.clone();
        w.ticks = t;
        let _ = p.step(&w);
    }
    let all = notes(&p);
    assert_eq!(
        all.iter()
            .filter(|n| n.contains(": night: mining held back, kit stocking (mine-iron) ("))
            .count(),
        1,
        "{all:#?}"
    );
    assert!(
        !all.iter()
            .any(|n| n.contains(": night: mining (mine-iron) (") || n.contains(": stairs down (")),
        "{all:#?}"
    );
}

/// The night's hut has a roof, so the feet are under rock: the kit's climb waits for dawn rather
/// than cut up through it. With no shelter begun the same roof is climbed out of, as before.
#[test]
fn the_kit_climb_waits_in_the_night_shelter() {
    let mut w = kit_world(13_000);
    let top = 64;
    w.step(&Event::Packet(S2c::BlockUpdate {
        pos: (0, top + 2, 0),
        state: state(BlockKind::Stone),
    }));
    let run = |p: &mut plan::Plan| {
        for t in 0..20 {
            let mut w = w.clone();
            w.ticks = t;
            let _ = p.step(&w);
        }
        notes(p)
    };
    let mut held = race_plan();
    held.food_up.night.phase = plan::food::night::Phase::Sheltered;
    let all = run(&mut held);
    assert_eq!(
        all.iter()
            .filter(|n| n.contains(": night: climb waits ("))
            .count(),
        1,
        "{all:#?}"
    );
    assert!(
        !all.iter()
            .any(|n| n.contains("the kit is made: up under the open sky before the cast")),
        "{all:#?}"
    );
    let mut open = race_plan();
    let all = run(&mut open);
    assert!(
        all.iter()
            .any(|n| n.contains("the kit is made: up under the open sky before the cast")),
        "{all:#?}"
    );
}

/// Two nights: the note is once a night, not once a run. `World::day_time` is the time of day
/// (0 to 23,999), so the day read from it was always 0 and the second night wrote nothing; the
/// day is `World::day_count`.
#[test]
fn the_second_night_is_noted_again() {
    let mut p = race_plan();
    let mut tick = 0;
    for (day_time, nights) in [(11_800, 1), (24_000 + 11_800, 2), (24_000 + 11_900, 2)] {
        let w = world(&[BlockKind::Stone; 4], day_time);
        assert_eq!(w.day_time(), Some(day_time % 24_000));
        for _ in 0..20 {
            let mut w = w.clone();
            w.ticks = tick;
            tick += 1;
            let _ = p.step(&w);
        }
        let all = notes(&p);
        assert_eq!(
            all.iter()
                .filter(|n| n.contains(": wood: no log walk after dusk ("))
                .count(),
            nights,
            "day time {day_time}: {all:#?}"
        );
    }
}
