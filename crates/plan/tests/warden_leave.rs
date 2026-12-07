//! Issue #201 (docs/problems/warden.md): a warden heard near under rock sends the next choice up
//! toward the open sky; an old sound, a far one, or another mob's does not.
//!
//! Hand-built world: stone to y 63, air above, chunks -4 to 4; a two-high pocket at y 40 in the
//! stone, the bot in it, the run begun on the surface at y 64.

use std::sync::Arc;

use data::BlockKind;
use plan::make::{Goals, Table};
use protocol::S2c;
use protocol::chunk::{Column, Paletted, Section};
use world::{Event, Heard, World};

fn table() -> Table {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let goals: Goals = toml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    Table::new(&goals).unwrap()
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

fn pocket() -> World {
    let mut sections = vec![section(BlockKind::Stone); 4];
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
    for y in [40, 41] {
        w.step(&Event::Packet(S2c::BlockUpdate {
            pos: (0, y, 0),
            state: state(BlockKind::Air),
        }));
    }
    let pos = [0.5, 40.0, 0.5];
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

fn plan() -> plan::Plan {
    let mut p = plan::Plan::with_table(plan::Aim::Race, Arc::new(table()));
    p.stocked = true;
    p.origin = Some([0.5, 64.0, 0.5]);
    p
}

fn notes(p: &plan::Plan) -> Vec<String> {
    p.events_since(0)
        .iter()
        .map(|e| format!("{}: {} ({})", e.tick, e.what, e.why))
        .collect()
}

fn heard(w: &mut World, name: &str, at_tick: u64, pos: [f64; 3]) {
    w.sounds.push(Heard {
        at_tick,
        name: name.to_owned(),
        pos: Some(pos),
        entity: None,
        volume: 1.0,
    });
}

/// Race 47778094173 rs-l06-b04: "warden nearby close" at 10 blocks, then ten stairs tasks dug
/// on. Now the next choice leaves: noted, and the task is the stairs up with the warden's reason.
#[test]
fn a_warden_heard_near_under_rock_sends_the_bot_up() {
    // The warden itself, and a shrieker set off.
    for name in ["entity.warden.nearby_close", "block.sculk_shrieker.shriek"] {
        leaves_on(name);
    }
}

fn leaves_on(name: &str) {
    let mut w = pocket();
    w.ticks = 2000;
    heard(&mut w, name, 1900, [8.5, 40.0, 0.5]);
    let mut p = plan();
    let _ = p.step(&w);
    let all = notes(&p);
    assert!(
        all.iter()
            .any(|n| n.contains(": warden: leave the deep dark (")),
        "{all:#?}"
    );
    assert!(
        all.iter().any(|n| n.contains(plan::warden::WARDEN_WHY)),
        "the stairs up say why: {all:#?}"
    );
}

/// An alarm too old (past `ALARM_TICKS`), too far (past `ALARM_RANGE`), another mob's sound, or
/// a sculk sensor's click alone (race 47869359016: 125 climbs on clicks, no warden heard) leaves
/// the choice alone.
#[test]
fn an_old_far_or_other_sound_is_no_alarm() {
    let cases: [(&str, u64, [f64; 3]); 4] = [
        ("entity.warden.nearby_close", 100, [10.5, 40.0, 0.5]),
        ("entity.warden.nearby_close", 1900, [40.5, 40.0, 0.5]),
        ("entity.zombie.ambient", 1900, [10.5, 40.0, 0.5]),
        ("block.sculk_sensor.clicking", 1900, [8.5, 40.0, 0.5]),
    ];
    for (name, at, pos) in cases {
        let mut w = pocket();
        w.ticks = 2000;
        heard(&mut w, name, at, pos);
        let mut p = plan();
        let _ = p.step(&w);
        let all = notes(&p);
        assert!(
            !all.iter().any(|n| n.contains("warden:")),
            "{name} at {at}, {pos:?}: {all:#?}"
        );
    }
}
