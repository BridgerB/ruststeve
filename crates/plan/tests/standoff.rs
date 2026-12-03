//! G3, the standoff (docs/problems/iron-search.md): a retreat from a never-fought foe that stays
//! past `flee_radius` and comes no nearer ends. In race 47056591081, rs-l01-b05 (pale-garden)
//! stood at (-9, 79, -81) in one defend from tick 7,720 to 32,040 with Creeper 2185 parked at 18
//! to 19, starving to 1 health; rs-l00-b00 (jungle) did the same for 18,920 ticks with its
//! creeper at 20 and died to it.
//!
//! Black box: a `Defend` stepped tick by tick on a world with the bot on a stone column five high
//! (the body held where it stands, as the stuck bots stood), and a creeper on the floor below.

use std::sync::Arc;

use data::{BlockKind, EntityKind, ItemKind};
use plan::defend::{Defend, DefendStatus, Stance};
use plan::home;
use plan::make::{Goals, SurvivalRules, Table};
use protocol::S2c;
use protocol::chunk::{Column, Paletted, Section};
use world::{Event, World};

const FOE: i32 = 2185;
/// The feet on the column's top: the column is stone at (0, 64..=68, 0), the floor round it 63.
const FEET: [f64; 3] = [0.5, 69.0, 0.5];
/// The creeper on the floor 16 west and 5 under: 16.8 off, past `flee_radius` (8) and inside
/// the retreat's reach (`flee_clear` 20), as Creeper 2185 stood at 18 to 19.
const PARKED: [f64; 3] = [-15.5, 64.0, 0.5];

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

fn column(foe: [f64; 3]) -> World {
    let mut sections = vec![section(BlockKind::Stone); 4];
    sections.extend(std::iter::repeat_n(section(BlockKind::Air), 12));
    let col = Arc::new(Column { min_y: 0, sections });
    let mut w = World::new();
    w.step(&Event::Packet(S2c::Login {
        entity_id: 1,
        view_distance: 8,
        simulation_distance: 3,
        dimension_type: 0,
        dimension: home::OVERWORLD.to_owned(),
        game_type: 0,
    }));
    for x in -2..=1 {
        for z in -2..=1 {
            w.step(&Event::Packet(S2c::LevelChunkWithLight {
                x,
                z,
                column: Arc::clone(&col),
            }));
        }
    }
    for y in 64..=68 {
        w.step(&Event::Packet(S2c::BlockUpdate {
            pos: (0, y, 0),
            state: state(BlockKind::Stone),
        }));
    }
    w.body = Some(physics::Body {
        pos: FEET,
        on_ground: true,
        ..physics::Body::default()
    });
    w.player.pos = Some(FEET);
    w.player.health = Some(20.0);
    w.player.food = Some(20);
    w.inventory.slots.insert(36, (ItemKind::StonePickaxe, 1));
    w.held = 0;
    w.step(&Event::Packet(S2c::AddEntity {
        id: FOE,
        uuid: [0; 16],
        kind: EntityKind::Creeper.id(),
        x: foe[0],
        y: foe[1],
        z: foe[2],
        velocity: [0.0; 3],
    }));
    w
}

/// Step `d` for `ticks` ticks, the body held still; `hook` moves the world at each tick's top.
/// The notes and the tick it ended, if it did.
fn drive(
    w: &mut World,
    d: &mut Defend,
    r: &SurvivalRules,
    ticks: u64,
    hook: &mut dyn FnMut(&mut World, u64),
) -> (Vec<(u64, String)>, Option<u64>) {
    let mut notes = Vec::new();
    for t in 1..=ticks {
        w.ticks = t;
        hook(w, t);
        let (_c, _act, status) = d.step(w, r, t);
        notes.extend(std::mem::take(&mut d.notes).into_iter().map(|n| (t, n)));
        if status == DefendStatus::Done {
            return (notes, Some(t));
        }
    }
    (notes, None)
}

fn standoff(notes: &[(u64, String)]) -> Option<&(u64, String)> {
    notes.iter().find(|(_, n)| n.starts_with("standoff:"))
}

#[test]
fn a_creeper_parked_past_the_flee_radius_ends_the_retreat_with_its_note() {
    let r = rules();
    let mut w = column(PARKED);
    let mut d = Defend::new(&w, FOE, EntityKind::Creeper, &r, 0);
    assert_eq!(d.stance, Stance::Retreat, "a creeper is retreated from");
    let (notes, done) = drive(&mut w, &mut d, &r, 4000, &mut |_, _| {});
    let done = done.unwrap_or_else(|| panic!("the standoff never ended: {notes:?}"));
    let (at, note) = standoff(&notes).expect("the end is noted");
    assert_eq!(*at, done, "noted the tick it ends: {note}");
    assert!(note.contains("Creeper 2185"), "{note}");
    assert!(
        (r.flee_standoff..=r.flee_standoff + 2).contains(&done),
        "ends after flee_standoff ({}) ticks: {done}",
        r.flee_standoff
    );
}

#[test]
fn a_creeper_closing_in_never_ends_it_as_a_standoff() {
    let r = rules();
    let mut w = column([-19.5, 64.0, 0.5]);
    let mut d = Defend::new(&w, FOE, EntityKind::Creeper, &r, 0);
    // Two blocks nearer every 400 ticks: always a block nearer within `flee_standoff`.
    let (notes, _) = drive(&mut w, &mut d, &r, 2400, &mut |w, t| {
        if t % 400 == 0
            && let Some(e) = w.entities.get_mut(&FOE)
        {
            e.pos[0] = (e.pos[0] + 2.0).min(-4.5);
        }
    });
    assert!(standoff(&notes).is_none(), "{notes:?}");
}

#[test]
fn inside_the_flee_radius_there_is_no_standoff() {
    let r = rules();
    // 7.07 off: inside `flee_radius`, the creeper's own retreat.
    let mut w = column([-4.5, 64.0, 0.5]);
    let mut d = Defend::new(&w, FOE, EntityKind::Creeper, &r, 0);
    let (notes, _) = drive(&mut w, &mut d, &r, 2000, &mut |_, _| {});
    assert!(standoff(&notes).is_none(), "{notes:?}");
}
