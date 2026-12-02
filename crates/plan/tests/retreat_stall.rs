//! Wall L6 (issue 70, docs/problems/strafe.md): a retreat held back with no gain and no blow
//! ends. In race 46803680664 (the L3 pair, seed cold, stone_pickaxe lane 2), rs-l00-b01, b03 and
//! b07 walled themselves in with the way out. Each then stood on its own one-wide wall block,
//! (36, 41, -47), with a drop on every side. A fight on Spider 30 went stale and turned to
//! Retreat. Every tick after that was "held back" with the spider at 7.2, 19,000 ticks to the cap.
//!
//! Black box: a `Defend` driven tick by tick on a one-wide column five high, the body moved by
//! `physics::step_fed`, and the foe standing on the floor below, out of reach.

use std::sync::Arc;

use data::{BlockKind, EntityKind, ItemKind};
use plan::defend::{Defend, DefendStatus, Stance};
use plan::home;
use plan::make::{Goals, SurvivalRules, Table};
use protocol::S2c;
use protocol::chunk::{Column, Paletted, Section};
use world::{Event, World};

const FOE: i32 = 30;
/// The feet on the column's top: the column is stone at (0, 64..=68, 0), the floor round it 63.
const FEET: [f64; 3] = [0.5, 69.0, 0.5];
/// The foe on the floor, 5 west and 5 under the feet: 7.07 off, inside a spider's reach plus
/// its margin (`defend_radius` 4 + `CLEAR_MARGIN` 4), as Spider 30 stood at 7.2.
const BELOW: [f64; 3] = [-4.5, 64.0, 0.5];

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

/// Stone to y 63, air over it, and the column: the bot on its top, whole and fed, a stone
/// pickaxe held; the foe of `kind` on the floor at `foe`.
fn column(kind: EntityKind, foe: [f64; 3]) -> World {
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
        kind: kind.id(),
        x: foe[0],
        y: foe[1],
        z: foe[2],
        velocity: [0.0; 3],
    }));
    w
}

#[derive(Default)]
struct Run {
    notes: Vec<(u64, String)>,
    done_at: Option<u64>,
    /// The first tick the defend stood in Retreat.
    retreat_at: Option<u64>,
    /// The lowest the feet went: the column's top is 69.
    lowest: f64,
}

/// Drive `d` for `ticks` ticks from tick 1; `hook` runs on the world at the top of each tick.
fn drive(
    w: &mut World,
    d: &mut Defend,
    r: &SurvivalRules,
    ticks: u64,
    hook: &mut dyn FnMut(&mut World, u64),
) -> Run {
    let mut run = Run {
        lowest: FEET[1],
        ..Run::default()
    };
    for t in 1..=ticks {
        w.ticks = t;
        hook(w, t);
        let Some(body) = w.body else { break };
        let (c, _act, status) = d.step(w, r, t);
        for n in std::mem::take(&mut d.notes) {
            run.notes.push((t, n));
        }
        if d.stance == Stance::Retreat && run.retreat_at.is_none() {
            run.retreat_at = Some(t);
        }
        if status == DefendStatus::Done {
            run.done_at = Some(t);
            break;
        }
        let next = {
            let solid = |x, y, z| w.solid(x, y, z);
            let fluid = |x, y, z| w.fluid(x, y, z);
            let surface = |x, y, z| w.surface(x, y, z);
            physics::step_fed(&solid, &fluid, &surface, &body, &c, w.player.food)
        };
        w.body = Some(next);
        w.player.pos = Some(next.pos);
        run.lowest = run.lowest.min(next.pos[1]);
    }
    run
}

fn given_up(run: &Run) -> Option<&(u64, String)> {
    run.notes
        .iter()
        .find(|(_, n)| n.starts_with("retreat given up: held back"))
}

#[test]
fn a_held_back_retreat_from_an_unreachable_spider_ends_with_its_note() {
    let r = rules();
    let mut w = column(EntityKind::Spider, BELOW);
    let mut d = Defend::new(&w, FOE, EntityKind::Spider, &r, 0);
    assert_eq!(d.stance, Stance::Fight, "a spider is fought first");
    let run = drive(&mut w, &mut d, &r, 4000, &mut |_, _| {});
    let retreat = run.retreat_at.expect("the stale fight turns to Retreat");
    let done = run.done_at.unwrap_or_else(|| {
        panic!(
            "the held-back retreat never ended; retreat from {retreat}, notes {:?}",
            run.notes
        )
    });
    let (at, note) = given_up(&run).expect("the end is noted");
    assert_eq!(*at, done, "the note is written the tick it ends: {note}");
    assert!(
        note.contains("Spider 30") && note.contains("no gain and no blow either way"),
        "{note}"
    );
    assert!(
        done >= retreat + r.retreat_stall_ticks,
        "not before retreat_stall_ticks held back: retreat {retreat}, done {done}"
    );
    assert!(
        done <= retreat + r.retreat_stall_ticks + 40,
        "held back from the start of the retreat: retreat {retreat}, done {done}, notes {:?}",
        run.notes
    );
    assert!(run.lowest > 68.9, "never stepped off the column");
}

#[test]
fn a_blow_on_the_bot_marks_the_stall_again() {
    let r = rules();
    let mut w = column(EntityKind::Spider, BELOW);
    let mut d = Defend::new(&w, FOE, EntityKind::Spider, &r, 0);
    let plain = drive(&mut w, &mut d, &r, 4000, &mut |_, _| {});
    let plain_done = plain.done_at.expect("ends with no blow");
    let retreat = plain.retreat_at.expect("a retreat");
    // A hit on the bot halfway through the stall (its health 20 to 17).
    let hit_at = retreat + r.retreat_stall_ticks / 2;
    let mut w = column(EntityKind::Spider, BELOW);
    let mut d = Defend::new(&w, FOE, EntityKind::Spider, &r, 0);
    let hit = drive(&mut w, &mut d, &r, 4000, &mut |w, t| {
        if t == hit_at {
            w.player.health = Some(17.0);
        }
    });
    let hit_done = hit.done_at.expect("ends after the blow too");
    assert!(
        hit_done >= hit_at + r.retreat_stall_ticks,
        "the blow at {hit_at} marks again: done {hit_done} (with no blow {plain_done})"
    );
}

#[test]
fn a_creeper_is_never_given_up_held_back() {
    let r = rules();
    let mut w = column(EntityKind::Creeper, BELOW);
    let mut d = Defend::new(&w, FOE, EntityKind::Creeper, &r, 0);
    assert_eq!(d.stance, Stance::Retreat, "a creeper is retreated from");
    let run = drive(&mut w, &mut d, &r, 2000, &mut |_, _| {});
    assert!(
        given_up(&run).is_none(),
        "a never-fought kind's retreat is the only answer: {:?}",
        run.notes
    );
}
