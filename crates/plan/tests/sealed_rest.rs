//! Fortress-search wall 26 (#218, `Plan::sealed_rest_step`): at or under the danger line with no
//! rest that heals (food under 18, no safe food held), the bot walls itself in with held blocks
//! before it rests; with food held, or over the danger line, it does not.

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

/// Netherrack up to y 64 over chunks -4 to 4 of the Nether, open air over it, the fortress
/// reached, no spawner and no shooter: race 48264784559's rest at 4.6 health and food 17, with
/// cobbled deepslate held and nothing to eat.
fn resting(health: f32, food: i32) -> World {
    let mut sections: Vec<Section> = (0..4).map(|_| section(BlockKind::Netherrack)).collect();
    sections.extend(std::iter::repeat_n(section(BlockKind::Air), 12));
    let col = Arc::new(Column { min_y: 0, sections });
    let mut w = World::new();
    w.step(&Event::Packet(S2c::Login {
        entity_id: 1,
        view_distance: 8,
        simulation_distance: 3,
        dimension_type: 0,
        dimension: "minecraft:the_nether".to_owned(),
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
    let pos = [0.5, 64.0, 0.5];
    w.body = Some(physics::Body {
        pos,
        on_ground: true,
        ..physics::Body::default()
    });
    w.player.pos = Some(pos);
    w.player.health = Some(health);
    w.player.food = Some(food);
    w.player.saturation = Some(0.0);
    w.stage_reached = Some(world::stage::Stage::Fortress);
    // The block in hand: in this world no click is answered, so a hold that moves a stack to
    // the hotbar would wait for ever.
    w.inventory
        .slots
        .insert(36, (ItemKind::CobbledDeepslate, 61));
    w.held = 0;
    w.inventory.slots.insert(37, (ItemKind::IronSword, 1));
    w.inventory.slots.insert(10, (ItemKind::BlazeRod, 1));
    for _ in 0..64 {
        w.look_round();
    }
    w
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

fn run(w: &mut World, p: &mut plan::Plan, steps: u64) {
    for t in 0..steps {
        w.ticks = t;
        w.session.server_ticks = t;
        p.step(w);
    }
}

fn sealed_notes(all: &[String]) -> usize {
    all.iter()
        .filter(|n| n.contains("sealed rest: block"))
        .count()
}

#[test]
fn with_no_rest_that_heals_the_bot_walls_itself_in_first() {
    let mut w = resting(4.6, 17);
    let mut p = race_plan();
    let mut tasks = Vec::new();
    for t in 0..40 {
        w.ticks = t;
        w.session.server_ticks = t;
        p.step(&w);
        tasks.push(
            format!(
                "{t}: {:?} rows {:?} retry_at {}",
                p.task, p.dragon.rows, p.retry_at
            )
            .chars()
            .take(160)
            .collect::<String>(),
        );
    }
    let all = notes(&p);
    assert!(sealed_notes(&all) >= 1, "{all:#?}\n{tasks:#?}");
    assert!(p.sealed_blocks >= 1 && p.sealed_blocks <= plan::SEALED_MAX);
}

#[test]
fn with_food_held_or_over_the_danger_line_no_wall() {
    let mut w = resting(4.6, 17);
    w.inventory.slots.insert(11, (ItemKind::CookedPorkchop, 4));
    let mut p = race_plan();
    run(&mut w, &mut p, 40);
    assert_eq!(sealed_notes(&notes(&p)), 0, "food held: the rest heals");

    let mut w = resting(12.0, 17);
    let mut p = race_plan();
    run(&mut w, &mut p, 40);
    assert_eq!(
        sealed_notes(&notes(&p)),
        0,
        "over the danger line: on with it"
    );
}
