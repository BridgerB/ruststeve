//! Issue 85 (docs/problems/potions.md wall 28): the deltas' rods_7 snapshot (race 47511076420,
//! 16 bots) stood 120 to 200 ticks beside the blaze spawner with seven rods held and no task,
//! burning, then ate to heal and cut the walk away: 12 of 16 burned to death there. The pack was
//! full and the full pack's wait asked the goals.toml junk list (the bed's wool), while the drop
//! rule kept that wool for the bed and dropped nothing.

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

/// Nether bricks up to y 64 over chunks -4 to 4 of the Nether, the fortress reached, a spawner
/// at (6, 64, 0) seen; the bot at (0.5, 64, 0.5) holding seven blaze rods and a pack with no
/// main slot free: six white wool (the bed's), the rest stacks no rule drops.
fn by_the_spawner() -> World {
    let mut sections: Vec<Section> = (0..4).map(|_| section(BlockKind::NetherBricks)).collect();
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
    w.step(&Event::Packet(S2c::BlockUpdate {
        pos: (6, 64, 0),
        state: state(BlockKind::Spawner),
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
    w.stage_reached = Some(world::stage::Stage::Fortress);
    for s in 9i16..=44 {
        w.inventory.slots.insert(s, (ItemKind::Diamond, 1));
    }
    w.inventory.slots.insert(9, (ItemKind::WhiteWool, 6));
    w.inventory.slots.insert(10, (ItemKind::BlazeRod, 7));
    w.inventory.slots.insert(11, (ItemKind::Mutton, 8));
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

/// A full pack whose only junk by the goals.toml list is the bed's wool, which the drop rule
/// keeps: no wait, the skip noted, and the leave walk begins.
#[test]
fn a_full_pack_with_nothing_to_drop_does_not_hold_the_leave_walk() {
    let mut w = by_the_spawner();
    assert!(plan::cover::unsafe_to_work(&w).is_some());
    let mut p = race_plan();
    run(&mut w, &mut p, 3);
    let all = notes(&p);
    assert!(
        all.iter()
            .any(|n| n.contains("full pack: no wait, nothing the keep rule drops")),
        "{all:#?}"
    );
    assert!(
        all.iter()
            .any(|n| n.contains("rods held: away from the spawner")),
        "{all:#?}"
    );
    assert!(
        !all.iter().any(|n| n.contains("drop WhiteWool")),
        "{all:#?}"
    );
}

/// Hurt, not hungry, food under the heal line and meat held, the rods held beside the spawner:
/// no meal, the hold noted and counted; the leave walk begins. Hungry, the meal goes.
#[test]
fn a_heal_eat_waits_for_the_leave_walk_beside_the_spawner() {
    let mut w = by_the_spawner();
    w.player.health = Some(12.0);
    w.player.food = Some(17);
    let mut p = race_plan();
    run(&mut w, &mut p, 3);
    let all = notes(&p);
    assert!(
        all.iter()
            .any(|n| n.contains("heal-eat held: rods held, unsafe ground")),
        "{all:#?}"
    );
    assert!(p.heal_holds > 0, "{all:#?}");
    assert!(!all.iter().any(|n| n.contains(": eat ")), "{all:#?}");
    assert!(
        all.iter()
            .any(|n| n.contains("rods held: away from the spawner")),
        "{all:#?}"
    );

    let mut w = by_the_spawner();
    w.player.health = Some(12.0);
    w.player.food = Some(10);
    let mut p = race_plan();
    run(&mut w, &mut p, 3);
    let all = notes(&p);
    assert!(all.iter().any(|n| n.contains(": eat ")), "{all:#?}");
    assert_eq!(p.heal_holds, 0, "{all:#?}");
}
