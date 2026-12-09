//! fx-late (blaze defend, lane 4 of race 48235950907): the rods held, a blaze 2.2 to 2.4 off was
//! "in touch struck" and then "left alone" in turn, each defend over after 0 ticks, and the
//! retreat never struck it (a blaze counts as a shooter, and the danger line held the strike):
//! three blows took 12.9 health to 2.1. On a hand-built world: stone to y 63, air over it, the
//! bot at (0.5, 64, 0.5) with an iron sword in hand and nine blaze rods, a blaze 2.7 off.

use std::sync::Arc;

use data::{BlockKind, EntityKind, ItemKind};
use plan::defend::Defend;
use plan::make::{Goals, SurvivalRules, Table};
use protocol::S2c;
use protocol::chunk::{Column, Paletted, Section};
use world::{Act, Event, World};

const BLAZE: i32 = 20;
const FEET: [f64; 3] = [0.5, 64.0, 0.5];

fn rules() -> SurvivalRules {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let goals: Goals = toml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    Table::new(&goals).unwrap().survival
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

/// The bot hurt (health 6, under the shooters' retreat line) with the rods held, Blaze 20 at
/// (3.2, 64, 0.5): 2.7 off, past `KEEP_OFF` and within a strike's reach.
fn by_a_blaze() -> World {
    let mut sections = vec![section(BlockKind::Stone); 4];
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
    for x in -2..=2 {
        for z in -2..=2 {
            w.step(&Event::Packet(S2c::LevelChunkWithLight {
                x,
                z,
                column: Arc::clone(&col),
            }));
        }
    }
    w.inventory.slots.insert(36, (ItemKind::IronSword, 1));
    w.inventory.slots.insert(37, (ItemKind::BlazeRod, 9));
    w.held = 0;
    w.body = Some(physics::Body {
        pos: FEET,
        on_ground: true,
        ..physics::Body::default()
    });
    w.player.pos = Some(FEET);
    w.player.health = Some(6.0);
    w.player.food = Some(20);
    w.step(&Event::Packet(S2c::AddEntity {
        id: BLAZE,
        uuid: [0; 16],
        kind: EntityKind::Blaze.id(),
        x: 3.2,
        y: 64.0,
        z: 0.5,
        velocity: [0.0; 3],
    }));
    w
}

/// Up to `ticks` of the defend from tick 10: its acts and notes.
fn run(w: &mut World, d: &mut Defend, r: &SurvivalRules, ticks: u64) -> (Vec<Act>, Vec<String>) {
    let mut acts = Vec::new();
    for t in 10..10 + ticks {
        w.ticks = t;
        w.session.server_ticks = t;
        let (_, a, _) = d.step(w, r, t);
        acts.extend(a);
    }
    (acts, d.notes.clone())
}

/// No blow landed: the blaze past `KEEP_OFF` is left alone, as before.
#[test]
fn a_blaze_past_its_touch_with_no_blow_is_left_alone() {
    let r = rules();
    let mut w = by_a_blaze();
    let mut d = Defend::new(&w, BLAZE, EntityKind::Blaze, &r, 10);
    let (acts, notes) = run(&mut w, &mut d, &r, 4);
    assert!(
        notes
            .iter()
            .any(|n| n.contains("rods held: Blaze 20 left alone")),
        "{notes:#?}"
    );
    assert!(
        !acts.iter().any(|a| matches!(a, Act::Attack { .. })),
        "{acts:?}"
    );
}

/// A blaze's blow landed 8 ticks ago: the blaze 2.7 off is in touch, and the retreat strikes it,
/// under the danger line too, the strike noted.
#[test]
fn a_retreat_strikes_a_blaze_whose_blow_just_landed() {
    let r = rules();
    let mut w = by_a_blaze();
    w.hits.push(world::Hit {
        at_tick: 2,
        damage_type: "mob_attack".to_owned(),
        cause: Some(EntityKind::Blaze),
        direct: Some(EntityKind::Blaze),
    });
    let mut d = Defend::new(&w, BLAZE, EntityKind::Blaze, &r, 10);
    let (acts, notes) = run(&mut w, &mut d, &r, 4);
    assert!(
        acts.iter()
            .any(|a| matches!(a, Act::Attack { entity } if *entity == BLAZE)),
        "{acts:?} {notes:#?}"
    );
    assert!(
        notes
            .iter()
            .any(|n| n.contains("retreat strikes Blaze 20 in touch")),
        "{notes:#?}"
    );
    assert!(
        !notes.iter().any(|n| n.contains("left alone")),
        "{notes:#?}"
    );
}
