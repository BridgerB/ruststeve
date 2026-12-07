//! Bot-failure #171 (race 47668462141, rs-l02-b06): a stash's chest opened in the tick a defend
//! cut the stash, and nothing closed it. Every weapon hold waits while a window is open, so the
//! bot held the chest, swung 0 times and stood through 7 zombie blows to its death. On a
//! hand-built world (stone to y 63, the bot on it at (0.5, 64, 0.5), a zombie 2 blocks east, a
//! chest window open and the chest in hand): the defend closes the window first, notes it, and
//! then takes the sword in hand.

use std::sync::Arc;

use data::{BlockKind, EntityKind, ItemKind};
use plan::{Aim, Plan, Task};
use protocol::S2c;
use protocol::chunk::{Column, Paletted, Section};
use world::{Act, Event, World};

const FEET: [f64; 3] = [0.5, 64.0, 0.5];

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
    w
}

fn table() -> Arc<plan::make::Table> {
    let goals: plan::make::Goals =
        toml::from_str(include_str!("../../../config/goals.toml")).unwrap();
    Arc::new(plan::make::Table::new(&goals).unwrap())
}

fn notes(p: &Plan) -> Vec<String> {
    p.events.iter().map(|e| e.what.clone()).collect()
}

#[test]
fn a_window_left_open_is_closed_before_the_defend_takes_its_weapon() {
    let mut w = world();
    // The sword in hotbar slot 0, the chest held in slot 1 (the stash's hand).
    w.inventory.slots.insert(36, (ItemKind::IronSword, 1));
    w.inventory.slots.insert(37, (ItemKind::Chest, 1));
    w.held = 1;
    // A chest's generic_9x3 window (menu 2), open with no click in flight.
    w.window = Some(world::Window {
        id: 3,
        menu: 2,
        size: 63,
        ..world::Window::default()
    });
    w.step(&Event::Packet(S2c::AddEntity {
        id: 7,
        uuid: [0; 16],
        kind: EntityKind::Zombie.id(),
        x: 2.5,
        y: 64.0,
        z: 0.5,
        velocity: [0.0; 3],
    }));
    let mut p = Plan::with_table(Aim::Race, table());
    p.stocked = true;
    let mut sent: Vec<Act> = Vec::new();
    for t in 1..=20u64 {
        w.ticks = t;
        w.session.server_ticks = t;
        let _ = p.step(&w);
        for a in p.take_acts() {
            sent.push(a);
            w.step(&Event::Act(a));
        }
    }
    let all = notes(&p);
    assert!(
        matches!(p.task, Task::Defend(_)),
        "the zombie is defended against: {all:#?}"
    );
    assert!(
        all.iter()
            .any(|n| n.starts_with("a window left open closed (window 3, menu 2)")),
        "{all:#?}"
    );
    assert!(w.window.is_none(), "the window is shut");
    let close = sent.iter().position(|a| *a == Act::CloseWindow);
    let hold = sent.iter().position(|a| *a == Act::Hold { slot: 0 });
    assert!(
        matches!((close, hold), (Some(c), Some(h)) if c < h),
        "closed, then the sword held: {sent:?}"
    );
    assert_eq!(
        sent.iter().filter(|a| **a == Act::CloseWindow).count(),
        1,
        "closed once: {sent:?}"
    );
}
