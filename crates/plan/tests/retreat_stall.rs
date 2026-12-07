//! Wall L6 (issue 70, docs/problems/strafe.md): a retreat held back with no gain and no blow
//! ends. In race 46803680664 (the L3 pair, seed cold, stone_pickaxe lane 2), rs-l00-b01, b03 and
//! b07 walled themselves in with the way out. Each then stood on its own wall block,
//! (36, 41, -47), a drop ahead of its way away. A fight on Spider 30 went stale and turned to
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

// >>> #178 (docs/problems/creeper-standoff.md): race 47626280828 rs-l06-b09 stood 6,700 ticks
// in a dead end "retreating" from an idle creeper 8 to 10 off, until it came round and blew.

fn standoff(run: &Run) -> Option<&(u64, String)> {
    run.notes
        .iter()
        .find(|(_, n)| n.starts_with("standoff left:"))
}

#[test]
fn a_creeper_standoff_with_no_gain_ends_with_its_note() {
    let r = rules();
    let mut w = column(EntityKind::Creeper, BELOW);
    let mut d = Defend::new(&w, FOE, EntityKind::Creeper, &r, 0);
    assert_eq!(d.stance, Stance::Retreat, "a creeper is retreated from");
    let run = drive(&mut w, &mut d, &r, 4000, &mut |_, _| {});
    let done = run.done_at.unwrap_or_else(|| {
        panic!(
            "the standoff never ended; notes {:?}",
            run.notes.iter().rev().take(5).collect::<Vec<_>>()
        )
    });
    let (at, note) = standoff(&run).expect("the end is noted");
    assert_eq!(*at, done, "noted the tick it ends: {note}");
    assert!(note.contains("Creeper 30"), "{note}");
    assert!(
        (r.standoff_ticks..=r.standoff_ticks + 40).contains(&done),
        "ends standoff_ticks from the retreat's start: done {done}"
    );
    let left = d
        .standoff_left
        .expect("the distance kept for the planner's hold");
    assert!((left - 7.07).abs() < 0.2, "left at {left}");
    assert!(run.lowest > 68.9, "never stepped off the column");
}

#[test]
fn a_still_creeper_inside_the_blast_reach_ends_the_retreat_held_where_it_stands() {
    let r = rules();
    // 3 west and 5 under the feet: 5.83 off, inside standoff_min (6, a creeper's blast reach),
    // standing still with no way up: race 47706391904 rs-l00-b09 backed off 23,800 ticks from
    // Creeper 1592 standing still at 5.2.
    let near = [-2.5, 64.0, 0.5];
    let mut w = column(EntityKind::Creeper, near);
    let mut d = Defend::new(&w, FOE, EntityKind::Creeper, &r, 0);
    let run = drive(&mut w, &mut d, &r, r.standoff_ticks * 2, &mut |_, _| {});
    let (_, note) = standoff(&run).expect("a still foe is left");
    assert!(note.contains("stays put"), "{note}");
    assert_eq!(d.standoff_at, Some(near), "where it stood, for the hold");
}

#[test]
fn a_moving_creeper_inside_the_blast_reach_never_ends_the_retreat() {
    let r = rules();
    // It paces 2 across the floor: 5.83 and 6.16 off, never new ground, but not still.
    let mut w = column(EntityKind::Creeper, [-2.5, 64.0, 0.5]);
    let mut d = Defend::new(&w, FOE, EntityKind::Creeper, &r, 0);
    let run = drive(&mut w, &mut d, &r, r.standoff_ticks * 3, &mut |w, t| {
        shuttle(w, t, [-2.5, 64.0, 2.5], [-2.5, 64.0, 0.5]);
    });
    assert!(
        standoff(&run).is_none() && run.done_at.is_none(),
        "inside the blast reach a foe that moves may find its way: {:?}",
        run.notes.iter().rev().take(5).collect::<Vec<_>>()
    );
}

#[test]
fn a_creeper_inside_its_fuse_reach_and_the_gain_never_ends_the_retreat() {
    let r = rules();
    // On a level with the feet, 3 off: inside fuse_range (3) plus the gain.
    let mut w = column(EntityKind::Creeper, [0.5, 69.0, 3.5]);
    let mut d = Defend::new(&w, FOE, EntityKind::Creeper, &r, 0);
    let run = drive(&mut w, &mut d, &r, r.standoff_ticks * 2, &mut |_, _| {});
    assert!(standoff(&run).is_none(), "{:?}", run.notes.last());
}

/// Moves the foe between `near` and `far` every 200 ticks, the way race 47689762507 rs-l00-b04
/// shuttled between two spots 5 apart.
fn shuttle(w: &mut World, t: u64, near: [f64; 3], far: [f64; 3]) {
    if t.is_multiple_of(200)
        && let Some(e) = w.entities.get_mut(&FOE)
    {
        e.pos = if (t / 200) % 2 == 1 { near } else { far };
    }
}

#[test]
fn a_shuttle_that_gains_no_ground_still_ends_and_keeps_the_nearest() {
    let r = rules();
    let mut w = column(EntityKind::Creeper, BELOW);
    let mut d = Defend::new(&w, FOE, EntityKind::Creeper, &r, 0);
    // From 7.07 (the mark) the distance swings 6.22 (3.7 west, 5 under) to 7.81 (6 west): a
    // close of 1.6 and back, never the gain past the mark, never inside the blast reach.
    let run = drive(&mut w, &mut d, &r, 4000, &mut |w, t| {
        shuttle(w, t, [-3.2, 64.0, 0.5], [-5.5, 64.0, 0.5]);
    });
    let done = run
        .done_at
        .expect("a swing in the distance is not progress");
    assert!(
        (r.standoff_ticks..=r.standoff_ticks + 40).contains(&done),
        "done {done}"
    );
    let left = d.standoff_left.expect("kept");
    assert!(
        (left - 6.22).abs() < 0.3,
        "the nearest, not the last: {left}"
    );
    assert!(standoff(&run).is_some(), "noted");
}

#[test]
fn new_ground_on_the_creeper_marks_the_standoff_again() {
    let r = rules();
    let mut w = column(EntityKind::Creeper, BELOW);
    let mut d = Defend::new(&w, FOE, EntityKind::Creeper, &r, 0);
    let half = r.standoff_ticks / 2;
    // At half the clock the distance grows past the gain: 7.07 to 8.60 (7 west, 5 under).
    let run = drive(&mut w, &mut d, &r, 4000, &mut |w, t| {
        if t == half
            && let Some(e) = w.entities.get_mut(&FOE)
        {
            e.pos = [-6.5, 64.0, 0.5];
        }
    });
    let done = run.done_at.expect("ends once no more ground is gained");
    assert!(
        done >= half + r.standoff_ticks,
        "the gain at {half} marks again: done {done}"
    );
    assert!(standoff(&run).is_some(), "noted");
}

#[test]
fn a_creeper_that_walks_in_marks_the_standoff_again() {
    let r = rules();
    // From 11.18 (10 west, 5 under) it steps in every 500 ticks, each step more than the gain:
    // 9.43, 7.81, 6.73. Race 47695483525 left one that walked in from 16.1 to 7.8.
    let steps: [(u64, f64); 3] = [(500, -7.5), (1000, -5.5), (1500, -4.0)];
    let mut w = column(EntityKind::Creeper, [-9.5, 64.0, 0.5]);
    let mut d = Defend::new(&w, FOE, EntityKind::Creeper, &r, 0);
    let run = drive(&mut w, &mut d, &r, 4000, &mut |w, t| {
        if let Some((_, x)) = steps.iter().find(|(at, _)| *at == t)
            && let Some(e) = w.entities.get_mut(&FOE)
        {
            e.pos = [*x, 64.0, 0.5];
        }
    });
    let done = run.done_at.expect("ends once it stops coming on");
    assert!(
        done >= 1500 + r.standoff_ticks,
        "each step in marks again: done {done}"
    );
}

#[test]
fn the_planner_holds_a_standoff_creeper_while_it_stays_out_and_breaks_when_it_closes() {
    let r = rules();
    let table = std::sync::Arc::new(
        Table::new(&{
            let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
            toml::from_str::<Goals>(&std::fs::read_to_string(path).unwrap()).unwrap()
        })
        .unwrap(),
    );
    let mut p = plan::Plan::with_table(plan::Aim::Race, table);
    let mut w = column(EntityKind::Creeper, BELOW);
    p.standoff_holds.push((FOE, 5000, 7.07, None));
    p.standoffs = 1;
    assert_eq!(p.standoff_held(&w, &r, 10), vec![FOE], "held at 7.07");
    assert_eq!(
        plan::defend::foe_except_held(&w, &r, &[], &[], &[FOE]),
        None,
        "a held creeper is not fled from"
    );
    assert_eq!(
        plan::defend::foe_except(&w, &r, &[], &[]),
        Some((FOE, EntityKind::Creeper)),
        "unheld it is"
    );
    // It closes to 5.83: inside its line (6.07) and the blast reach.
    if let Some(e) = w.entities.get_mut(&FOE) {
        e.pos = [-2.5, 64.0, 0.5];
    }
    assert!(p.standoff_held(&w, &r, 20).is_empty(), "the hold breaks");
    assert!(p.standoff_holds.is_empty() && p.standoff_breaks == 1);
    let broke = p
        .events_since(0)
        .iter()
        .any(|e| e.what.starts_with("standoff hold broken: Creeper 30"));
    assert!(broke, "the break is noted");
    // Past its clock a hold is dropped.
    p.standoff_holds.push((FOE, 30, 9.0, None));
    assert!(p.standoff_held(&w, &r, 30).is_empty());
    // A still creeper left at 5.83 is held while it stays put (its line 4.83), and the hold
    // breaks, noted, when it moves 2 though it comes no nearer.
    let at = [-2.5, 64.0, 0.5];
    p.standoff_holds.push((FOE, 5000, 5.83, Some(at)));
    assert_eq!(p.standoff_held(&w, &r, 40), vec![FOE], "held while put");
    if let Some(e) = w.entities.get_mut(&FOE) {
        e.pos = [-2.5, 64.0, -1.5];
    }
    assert!(p.standoff_held(&w, &r, 41).is_empty(), "it moved");
    let moved = p
        .events_since(0)
        .iter()
        .any(|e| e.why.starts_with("moved 2.0 from where it stood still"));
    assert!(moved, "the move is the noted reason");
}
// <<< #178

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

// >>> fx-stall (#206, docs/problems/retreat-unmoved.md): a retreat that never moves, though never
// "held back" (no drop ahead), ends too. Race 47861298367 rs-l01-b00 stood at one cell 23,960
// ticks "retreating" from Spider 1165 at 4.0, its legs straight and routed into stone.

/// The column's world with the feet shut in on its floor: stone round the feet's cell at (0, 64,
/// 0) and the head's, a roof over; the foe outside at `foe`.
fn boxed(kind: EntityKind, foe: [f64; 3]) -> World {
    let mut w = column(kind, foe);
    for y in 64..=68 {
        w.step(&Event::Packet(S2c::BlockUpdate {
            pos: (0, y, 0),
            state: state(BlockKind::Air),
        }));
    }
    let walls = [(1, 0), (-1, 0), (0, 1), (0, -1)];
    for (x, z) in walls {
        for y in 64..=65 {
            w.step(&Event::Packet(S2c::BlockUpdate {
                pos: (x, y, z),
                state: state(BlockKind::Stone),
            }));
        }
    }
    w.step(&Event::Packet(S2c::BlockUpdate {
        pos: (0, 66, 0),
        state: state(BlockKind::Stone),
    }));
    let feet = [0.5, 64.0, 0.5];
    w.body = Some(physics::Body {
        pos: feet,
        on_ground: true,
        ..physics::Body::default()
    });
    w.player.pos = Some(feet);
    w
}

#[test]
fn an_unmoved_retreat_that_is_never_held_back_ends_with_its_note() {
    let r = rules();
    let mut w = boxed(EntityKind::Spider, [4.5, 64.0, 0.5]);
    let mut d = Defend::new(&w, FOE, EntityKind::Spider, &r, 0);
    let run = drive(&mut w, &mut d, &r, 6000, &mut |_, _| {});
    let retreat = run.retreat_at.expect("the stale fight turns to Retreat");
    let done = run.done_at.unwrap_or_else(|| {
        panic!(
            "the unmoved retreat never ended; retreat from {retreat}, last notes {:?}",
            run.notes.iter().rev().take(6).collect::<Vec<_>>()
        )
    });
    let (at, note) = run
        .notes
        .iter()
        .find(|(_, n)| n.starts_with("retreat given up:"))
        .expect("the end is noted");
    assert_eq!(*at, done, "noted the tick it ends: {note}");
    assert!(note.contains("Spider 30"), "{note}");
    assert!(
        done <= retreat + 2 * r.retreat_stall_ticks + 40,
        "retreat {retreat}, done {done}: {note}"
    );
}
// <<< fx-stall (#206)
