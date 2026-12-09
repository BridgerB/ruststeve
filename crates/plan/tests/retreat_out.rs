//! A retreat's way out of a pocket (issue 70, docs/problems/strafe.md wall L3, item d). Race
//! 46157448809 rs-l00-b12 stood 3,600 ticks in its smelting pocket, a creeper 5 off up its one
//! tunnel, no route away (the stairs down began under stone), and died. With no route away from
//! a never-fought foe the retreat digs the one block that opens a step away, or walls the foe's
//! way in with a carried block, or pillars one up: bounded, noted, never idle.
//!
//! Black box: a `Defend` driven tick by tick on b12's pocket (probe 46196836347's cells), the
//! acts it sends played back on the world as the server would (a finished dig breaks the block,
//! a click places one), the body moved by `physics::step_fed`.

use std::sync::Arc;

use data::{BlockKind, EntityKind, ItemKind};
use plan::defend::{Defend, DefendStatus, Stance};
use plan::home;
use plan::make::{Goals, SurvivalRules, Table};
use protocol::S2c;
use protocol::chunk::{Column, Paletted, Section};
use world::{Act, DigStep, Event, World};

const CREEPER: i32 = 145;
/// The block over the stairs' first step: its dig opens the way down (b12's way out).
const STAIRS_HEAD: (i32, i32, i32) = (62, 20, -56);
/// b12's feet, in the cell (61, 19, -55).
const FEET: [f64; 3] = [61.5, 19.0, -54.5];
/// b12's creeper, in its tunnel's tip (the race's 5.1).
const TIP: [f64; 3] = [62.5, 22.0, -50.8];
/// A creeper 2.5 off, in the tunnel's neck.
const NECK: [f64; 3] = [62.5, 21.0, -53.5];
/// A creeper past the dig's bound (`creeper_pace` x 17 ticks + `fuse_range` = 6.7), in the
/// tunnel lengthened north.
const FAR: [f64; 3] = [62.5, 21.0, -46.5];

fn rules() -> SurvivalRules {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let goals: Goals = toml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    Table::new(&goals).unwrap().survival
}

/// A number of the way out from config/goals.toml [survival] (`way_out_tries`, `way_out_ticks`),
/// read by name so this file builds before `SurvivalRules` has the fields.
fn way_out_number(key: &str) -> u64 {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let all: toml::Table = toml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    all.get("survival")
        .and_then(|s| s.get(key))
        .and_then(toml::Value::as_integer)
        .and_then(|n| u64::try_from(n).ok())
        .unwrap_or_else(|| panic!("config/goals.toml [survival] {key}"))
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

fn set(w: &mut World, pos: (i32, i32, i32), k: BlockKind) {
    w.step(&Event::Packet(S2c::BlockUpdate {
        pos,
        state: state(k),
    }));
}

/// b12's pocket (probe 46196836347), every other cell stone (all of it in loaded chunks, so
/// every cell by an air cell is seen exposed):
/// - the pocket: air at y 19-20, x 61-62, z -55..-54, and (60, 19, -54);
/// - the tunnel up at x 62: y 21 at z -54..-52, y 22 at z -57..-51, and the creeper's head room
///   over the tip, y 23 at z -52..-51 (it stood at y 22 there, so those cells were air);
/// - the stairs down south from (62, 19, -56) (air, no floor), each level three long:
///   y 18 z -56..-57, y 17 z -56..-58, y 16 z -57..-59, on to y 12, and from their foot a
///   tunnel on south, two high, to z -80;
/// - (62, 20, -56), over the first step, stone: the dig that opens the stairs.
///
/// `long`: the tunnel runs on north, two high, to z -46 (case i's creeper past the dig's bound).
/// The bot is whole and fed, holding a stone pickaxe; `blocks` cobblestone in the hotbar.
fn pocket(creeper: [f64; 3], blocks: i32, long: bool) -> World {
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
    for x in 2..=5 {
        for z in -6..=-1 {
            w.step(&Event::Packet(S2c::LevelChunkWithLight {
                x,
                z,
                column: Arc::clone(&col),
            }));
        }
    }
    let mut air = vec![(60, 19, -54)];
    for x in 61..=62 {
        for y in 19..=20 {
            for z in -55..=-54 {
                air.push((x, y, z));
            }
        }
    }
    air.extend((-54..=-52).map(|z| (62, 21, z)));
    air.extend((-57..=-51).map(|z| (62, 22, z)));
    air.extend((-52..=-51).map(|z| (62, 23, z)));
    air.push((62, 19, -56));
    air.extend([(62, 18, -56), (62, 18, -57)]);
    for y in 12..=17 {
        let top = -(73 - y);
        air.extend((top - 2..=top).map(|z| (62, y, z)));
    }
    // The stairs' foot runs on south, two high, as b12's stairs did (probe 46196194530: on past
    // y 11 out of the slice): out of reach the defend ends, rather than the bot standing at a
    // dead end the test world made (CI 46199297361, case i: idle at the foot, 17.7 off).
    air.push((62, 13, -63));
    for z in -80..=-64 {
        air.extend([(62, 12, z), (62, 13, z)]);
    }
    if long {
        for z in -51..=-46 {
            air.extend([(62, 21, z), (62, 22, z)]);
        }
    }
    for c in air {
        set(&mut w, c, BlockKind::Air);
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
    if blocks > 0 {
        w.inventory
            .slots
            .insert(37, (ItemKind::Cobblestone, blocks));
    }
    w.held = 0;
    w.step(&Event::Packet(S2c::AddEntity {
        id: CREEPER,
        uuid: [0; 16],
        kind: EntityKind::Creeper.id(),
        x: creeper[0],
        y: creeper[1],
        z: creeper[2],
        velocity: [0.0; 3],
    }));
    w
}

/// The cell a click on `pos`'s `face` places into (the protocol's faces: 0 down, 1 up, 2 north,
/// 3 south, 4 west, 5 east).
fn beside(pos: (i32, i32, i32), face: i8) -> Option<(i32, i32, i32)> {
    let (x, y, z) = pos;
    match face {
        0 => Some((x, y - 1, z)),
        1 => Some((x, y + 1, z)),
        2 => Some((x, y, z - 1)),
        3 => Some((x, y, z + 1)),
        4 => Some((x - 1, y, z)),
        5 => Some((x + 1, y, z)),
        _ => None,
    }
}

/// What a way-out note is: a try begun, a dig refused before it began, a try's result, or none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Said {
    Begun,
    Refused,
    Result,
    None,
}

/// A "retreat way out: ..." note's kind, by its words: "<what> (x, y, z)" (a pillar's "pillar at
/// (x, y, z)"), then ", <label>" or " on (...)" or " with <item>" when begun, " refused, " when a
/// dig is refused before it begins, else a result ("broken", "placed", "budget spent ...").
fn said(note: &str) -> Option<Said> {
    let rest = note.strip_prefix("retreat way out: ")?;
    if rest.starts_with("none (") {
        return Some(Said::None);
    }
    let after = &rest[rest.find(')')? + 1..];
    Some(
        if after.starts_with(',') || after.starts_with(" on (") || after.starts_with(" with ") {
            Said::Begun
        } else if after.starts_with(" refused, ") {
            Said::Refused
        } else {
            Said::Result
        },
    )
}

/// The integer triples in a note, in order: "wall (62, 21, -53) on (62, 22, -53) face 0 ..." is
/// [(62, 21, -53), (62, 22, -53)].
fn cells(note: &str) -> Vec<(i32, i32, i32)> {
    note.split('(')
        .skip(1)
        .filter_map(|s| {
            let inner = s.split(')').next()?;
            let n: Vec<i32> = inner
                .split(',')
                .map(|p| p.trim().parse().ok())
                .collect::<Option<_>>()?;
            match n[..] {
                [x, y, z] => Some((x, y, z)),
                _ => None,
            }
        })
        .collect()
}

/// A run of the defend: every act sent with its tick, every note in order, and the ticks it
/// stood idle (running, no key, no jump, no act, no way-out try under way) once the way out had
/// first spoken.
#[derive(Default)]
struct Run {
    acts: Vec<(u64, Act)>,
    notes: Vec<String>,
    /// The tick each note was said in, by index.
    noted_at: Vec<u64>,
    idle: Vec<u64>,
    /// The least feet-to-creeper distance after any tick.
    closest: Option<f64>,
    /// Each idle tick as the body had it: the tick, the feet, the velocity, on the ground, the
    /// yaw sent (to tell a fall down a stair from a stand).
    trace: Vec<String>,
    done_at: Option<u64>,
}

impl Run {
    fn way_out(&self) -> Vec<&str> {
        self.notes
            .iter()
            .map(String::as_str)
            .filter(|n| n.starts_with("retreat way out: "))
            .collect()
    }

    fn digs(&self) -> Vec<&Act> {
        self.acts
            .iter()
            .map(|(_, a)| a)
            .filter(|a| matches!(a, Act::Dig { .. }))
            .collect()
    }
}

/// Under this a body's horizontal speed (blocks a tick) is a stand: a walk released slows by
/// the ground's friction, 0.6 × 0.91 a tick (`LivingEntity.travel`), from a walk's 0.216
/// (config/sprint.toml) to under this in about 5 ticks.
const STILL: f64 = 0.01;

/// A tick stood idle: no key, no act, and the body not moving: on the ground and under `STILL`
/// across. A body off the ground is falling (probe 46204401947: the ticks that read idle in
/// cases i and v were each stair step's fall and landing, y 18.92 to 12.23). Its vertical speed
/// on the ground is no sign of a move: gravity's 0.08 × 0.98, collided away each tick, leaves
/// -0.0784 there (b12's server truth: a creeper standing, Motion [0.0, -0.0784, 0.0]).
fn idle(c: &physics::Controls, act: Option<&Act>, body: &physics::Body) -> bool {
    let keys = c.forward || c.back || c.left || c.right || c.jump;
    let across = body.vel[0].hypot(body.vel[2]);
    !keys && act.is_none() && body.on_ground && across < STILL
}

/// The idle rule still catches a stand: a body on the ground, still, no key and no act near a
/// creeper is idle; the same body falling down a step, or landing with its speed across, is not
/// (probe 46204401947, case i: t 33 falling, t 38 landing).
#[test]
fn a_bot_standing_still_with_no_key_is_idle_and_a_fall_is_not() {
    let still = physics::Controls::default();
    let stand = physics::Body {
        pos: FEET,
        vel: [0.0, -0.0784, 0.0],
        on_ground: true,
        ..physics::Body::default()
    };
    assert!(
        idle(&still, None, &stand),
        "standing still with no key is idle"
    );
    let falling = physics::Body {
        pos: [62.40, 17.41, -55.65],
        vel: [-0.019, -0.517, 0.015],
        on_ground: false,
        ..physics::Body::default()
    };
    assert!(!idle(&still, None, &falling), "a fall down a step moves");
    let landing = physics::Body {
        pos: [62.48, 17.00, -56.41],
        vel: [0.023, -0.078, -0.136],
        on_ground: true,
        ..physics::Body::default()
    };
    assert!(
        !idle(&still, None, &landing),
        "a landing with speed across moves"
    );
    let walk = physics::Controls {
        forward: true,
        ..still
    };
    assert!(!idle(&walk, None, &stand), "a key held is no stand");
    assert!(
        !idle(&still, Some(&Act::Swing), &stand),
        "an act is no stand"
    );
}

/// Drive `d` for `ticks` ticks from tick 1, playing its acts back on `w`: a hold selects the
/// slot, a finished dig breaks its block, and (when `place`) a click places a cobblestone where
/// it points. The creeper stands where it was put.
fn drive(w: &mut World, d: &mut Defend, r: &SurvivalRules, ticks: u64, place: bool) -> Run {
    drive_with(w, d, r, ticks, place, &mut |_, _| {})
}

/// `drive`, with `hook` run on the world at the top of each tick (a block taken away mid-run).
fn drive_with(
    w: &mut World,
    d: &mut Defend,
    r: &SurvivalRules,
    ticks: u64,
    place: bool,
    hook: &mut dyn FnMut(&mut World, u64),
) -> Run {
    let mut run = Run::default();
    let mut in_try = false;
    let mut spoken = false;
    for t in 1..=ticks {
        w.ticks = t;
        hook(w, t);
        let Some(body) = w.body else { break };
        let (c, act, status) = d.step(w, r, t);
        for n in std::mem::take(&mut d.notes) {
            match said(&n) {
                Some(Said::Begun) => in_try = true,
                Some(Said::Result | Said::None) => in_try = false,
                Some(Said::Refused) | None => {}
            }
            spoken |= said(&n).is_some();
            run.notes.push(n);
            run.noted_at.push(t);
        }
        if status == DefendStatus::Done {
            run.done_at = Some(t);
            break;
        }
        if spoken && !in_try && idle(&c, act.as_ref(), &body) {
            run.idle.push(t);
            run.trace.push(format!(
                "t {t} pos {:.2},{:.2},{:.2} vel {:.3},{:.3},{:.3} ground {} yaw {:.0}",
                body.pos[0],
                body.pos[1],
                body.pos[2],
                body.vel[0],
                body.vel[1],
                body.vel[2],
                body.on_ground,
                c.yaw
            ));
        }
        if let Some(a) = act {
            match a {
                Act::Hold { slot } => w.held = slot,
                Act::Dig {
                    step: DigStep::Finish,
                    pos,
                    ..
                } => set(w, (pos.x, pos.y, pos.z), BlockKind::Air),
                Act::UseOn { pos, face } if place => {
                    if let Some(cell) = beside((pos.x, pos.y, pos.z), face) {
                        set(w, cell, BlockKind::Cobblestone);
                    }
                }
                _ => {}
            }
            run.acts.push((t, a));
        }
        let next = {
            let solid = |x, y, z| w.solid(x, y, z);
            let fluid = |x, y, z| w.fluid(x, y, z);
            let surface = |x, y, z| w.surface(x, y, z);
            physics::step_fed(&solid, &fluid, &surface, &body, &c, w.player.food)
        };
        w.body = Some(next);
        w.player.pos = Some(next.pos);
        if let Some(e) = w.entities.get(&CREEPER) {
            let gap = distance(next.pos, e.pos);
            if run.closest.is_none_or(|g| gap < g) {
                run.closest = Some(gap);
            }
        }
    }
    run
}

fn retreat(w: &World, r: &SurvivalRules) -> Defend {
    let d = Defend::new(w, CREEPER, EntityKind::Creeper, r, 0);
    assert_eq!(d.stance, Stance::Retreat, "a creeper is retreated from");
    d
}

fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

fn feet(w: &World) -> [f64; 3] {
    w.body.map(|b| b.pos).unwrap_or_default()
}

/// The index of the first note at or after `from` that starts with `prefix` and holds every one
/// of `parts`.
fn find(notes: &[&str], from: usize, prefix: &str, parts: &[&str]) -> Option<usize> {
    notes
        .iter()
        .enumerate()
        .skip(from)
        .find(|(_, n)| n.starts_with(prefix) && parts.iter().all(|p| n.contains(p)))
        .map(|(i, _)| i)
}

fn is_dig_at(a: &Act, step: DigStep, cell: (i32, i32, i32)) -> bool {
    matches!(a, Act::Dig { step: s, pos, .. } if *s == step && (pos.x, pos.y, pos.z) == cell)
}

/// (i) The creeper 8.3 off, past the dig's bound: no route away, so the dig over the stairs'
/// first step begins at once, the only block dug, broken; the flee then walks the stairs down and
/// the bot ends farther from the creeper.
#[test]
fn a_far_creeper_and_no_route_digs_the_stairs_open_and_walks_them() {
    let r = rules();
    let mut w = pocket(FAR, 16, true);
    let mut d = retreat(&w, &r);
    let before = distance(feet(&w), FAR);
    let run = drive(&mut w, &mut d, &r, 400, true);
    let notes = run.way_out();
    let begun = find(
        &notes,
        0,
        "retreat way out: dig (62, 20, -56), Creeper 145 at ",
        &[", dig "],
    )
    .unwrap_or_else(|| panic!("the dig begins: {:?}", run.notes));
    assert_eq!(
        notes[..begun]
            .iter()
            .filter(|n| said(n) == Some(Said::Begun))
            .count(),
        0,
        "the dig is the first try: {notes:?}"
    );
    find(
        &notes,
        begun,
        "retreat way out: dig (62, 20, -56) broken",
        &[],
    )
    .unwrap_or_else(|| panic!("the dig ends broken: {notes:?}"));
    // The dig's acts: started and finished at the stairs' head, and nothing else dug.
    let digs = run.digs();
    assert!(
        digs.iter()
            .any(|a| is_dig_at(a, DigStep::Start, STAIRS_HEAD)),
        "{digs:?}"
    );
    assert!(
        digs.iter()
            .any(|a| is_dig_at(a, DigStep::Finish, STAIRS_HEAD)),
        "{digs:?}"
    );
    assert!(
        digs.iter().all(|a| matches!(
            a,
            Act::Dig { pos, .. } if (pos.x, pos.y, pos.z) == STAIRS_HEAD
        )),
        "only the block that opens the way away is dug: {digs:?}"
    );
    assert!(
        !run.acts.iter().any(|(_, a)| matches!(a, Act::UseOn { .. })),
        "no wall when the dig can end in time: {:?}",
        run.acts
    );
    // #178: a way to run is run, the creeper never struck (a strike ends the sprint).
    assert!(
        !run.acts
            .iter()
            .any(|(_, a)| matches!(a, Act::Attack { .. })),
        "no strike with a way out: {:?}",
        run.acts
    );
    let end = feet(&w);
    assert!(end[1] < 19.0, "down the stairs: {end:?}, {:?}", run.notes);
    assert!(
        distance(end, FAR) > before,
        "farther from the creeper: {end:?} ({before:.1} at the start)"
    );
    assert!(
        run.idle.is_empty(),
        "idle at {:?}: {:?}; trace {:?}",
        run.idle,
        run.notes,
        run.trace
    );
}

/// (ii) The creeper 2.5 off, in the tunnel's neck, inside the fuse range: no dig; a cobblestone
/// goes into a cell of its way in, clicked against the face the note names, and is placed.
#[test]
fn a_creeper_inside_the_fuse_range_is_walled_off_and_nothing_is_dug() {
    let r = rules();
    let mut w = pocket(NECK, 16, false);
    let mut d = retreat(&w, &r);
    let run = drive(&mut w, &mut d, &r, 80, true);
    let notes = run.way_out();
    let wall = find(
        &notes,
        0,
        "retreat way out: wall (",
        &[" with Cobblestone, Creeper 145 at "],
    )
    .unwrap_or_else(|| panic!("a wall begins: {:?}", run.notes));
    let named = cells(notes[wall]);
    let [cell, on] = named[..] else {
        panic!(
            "a wall note names its cell and the block it goes on: {}",
            notes[wall]
        );
    };
    let face: i8 = notes[wall]
        .split(" face ")
        .nth(1)
        .and_then(|s| s.split(' ').next())
        .and_then(|s| s.parse().ok())
        .unwrap_or_else(|| panic!("a face: {}", notes[wall]));
    assert_eq!(beside(on, face), Some(cell), "{}", notes[wall]);
    let placed_at = find(
        &notes,
        wall,
        &format!("retreat way out: wall {cell:?} placed"),
        &[],
    )
    .unwrap_or_else(|| panic!("the wall is placed: {notes:?}"));
    // The click: on the named block's named face.
    assert!(
        run.acts.iter().any(|(_, a)| matches!(
            a,
            Act::UseOn { pos, face: f } if (pos.x, pos.y, pos.z) == on && *f == face
        )),
        "{:?}",
        run.acts
    );
    // Never a dig, up to the wall placed: the dig over the stairs is refused, never begun.
    assert!(run.digs().is_empty(), "{:?}", run.acts);
    assert!(
        find(&notes[..=placed_at], 0, "retreat way out: dig (", &[])
            .is_none_or(|i| said(notes[i]) == Some(Said::Refused)),
        "{notes:?}"
    );
    assert!(
        run.idle.is_empty(),
        "idle at {:?}: {:?}; trace {:?}",
        run.idle,
        run.notes,
        run.trace
    );
}

/// (iii) The creeper 2.5 off and no full block carried: it pillars up one, or says why it cannot
/// ("none (...)"); either way it never stands idle.
#[test]
fn no_block_to_wall_with_pillars_or_says_none_and_is_never_idle() {
    let r = rules();
    let mut w = pocket(NECK, 0, false);
    let mut d = retreat(&w, &r);
    let run = drive(&mut w, &mut d, &r, 80, true);
    let notes = run.way_out();
    let pillar = find(&notes, 0, "retreat way out: pillar at (", &[]);
    let none = find(&notes, 0, "retreat way out: none (", &["Creeper 145 at "]);
    assert!(
        pillar.is_some() || none.is_some(),
        "a pillar or a none with its why: {:?}",
        run.notes
    );
    if let Some(i) = none {
        let why = notes[i]
            .strip_prefix("retreat way out: none (")
            .and_then(|s| s.split(')').next())
            .unwrap_or_default();
        assert!(!why.is_empty(), "the none says why: {}", notes[i]);
    }
    assert!(
        !run.acts.iter().any(|(_, a)| matches!(a, Act::UseOn { .. })) || pillar.is_some(),
        "no click without a block: {:?}",
        run.acts
    );
    assert!(
        run.idle.is_empty(),
        "idle at {:?}: {:?}; trace {:?}",
        run.idle,
        run.notes,
        run.trace
    );
}

/// (iv) Every try fails (the server never confirms a placed block): at most `way_out_tries`
/// begin, then "none (... tries spent)", said once.
#[test]
fn the_tries_are_capped_then_none() {
    let r = rules();
    let mut w = pocket(NECK, 16, false);
    let mut d = retreat(&w, &r);
    let tries = way_out_number("way_out_tries");
    let ticks = (tries + 2) * (way_out_number("way_out_ticks") + 5);
    let run = drive(&mut w, &mut d, &r, ticks, false);
    let notes = run.way_out();
    let begun = notes
        .iter()
        .filter(|n| said(n) == Some(Said::Begun))
        .count();
    assert!(begun >= 1, "a try begins: {notes:?}");
    assert!(
        begun as u64 <= tries,
        "{begun} tries, the cap {tries}: {notes:?}"
    );
    let spent: Vec<&&str> = notes
        .iter()
        .filter(|n| n.starts_with("retreat way out: none (") && n.contains("tries spent"))
        .collect();
    assert_eq!(spent.len(), 1, "{notes:?}");
    assert!(
        run.idle.is_empty(),
        "idle at {:?}: {:?}; trace {:?}",
        run.idle,
        run.notes,
        run.trace
    );
}

/// (v) b12 as it was: the creeper 5.1 off in the tunnel's tip. The dig is refused (it could not
/// end before the creeper was in its fuse range), said once; the tunnel is walled; with its way
/// in shut the dig begins, ends broken, and the flee walks the stairs, farther from the creeper.
/// The defend is not lifted on the way, and never idle.
#[test]
fn b12_walls_the_tunnel_then_digs_the_stairs_open() {
    let r = rules();
    let mut w = pocket(TIP, 16, false);
    let mut d = retreat(&w, &r);
    let before = distance(feet(&w), TIP);
    let run = drive(&mut w, &mut d, &r, 500, true);
    let notes = run.way_out();
    let refused = "retreat way out: dig (62, 20, -56) refused, Creeper 145 at ";
    let refusals: Vec<usize> = (0..notes.len())
        .filter(|i| notes[*i].starts_with(refused))
        .collect();
    assert_eq!(refusals.len(), 1, "refused once: {notes:?}");
    assert!(notes[refusals[0]].ends_with(", dig 14 ticks"), "{notes:?}");
    let wall = find(
        &notes,
        refusals[0],
        "retreat way out: wall (",
        &[" with Cobblestone, "],
    )
    .unwrap_or_else(|| panic!("then a wall: {notes:?}"));
    let cell = cells(notes[wall])[0];
    let placed = find(
        &notes,
        wall,
        &format!("retreat way out: wall {cell:?} placed, "),
        &[],
    )
    .unwrap_or_else(|| panic!("then placed: {notes:?}"));
    let dig = find(
        &notes,
        placed,
        "retreat way out: dig (62, 20, -56), Creeper 145 at ",
        &[", dig 14 ticks, its way in shut"],
    )
    .unwrap_or_else(|| panic!("then the dig, the way in shut: {notes:?}"));
    let broken = find(
        &notes,
        dig,
        "retreat way out: dig (62, 20, -56) broken, ",
        &[],
    )
    .unwrap_or_else(|| panic!("then broken: {notes:?}"));
    assert!(broken > dig);
    assert!(
        run.acts
            .iter()
            .any(|(_, a)| is_dig_at(a, DigStep::Finish, STAIRS_HEAD)),
        "{:?}",
        run.acts
    );
    let broke_at = run
        .acts
        .iter()
        .find(|(_, a)| is_dig_at(a, DigStep::Finish, STAIRS_HEAD))
        .map(|(t, _)| *t);
    assert!(
        run.done_at.is_none_or(|t| broke_at.is_some_and(|b| t > b)),
        "not lifted before the way out: done at {:?}, dug at {broke_at:?}",
        run.done_at
    );
    let end = feet(&w);
    assert!(end[1] < 19.0, "down the stairs: {end:?}, {:?}", run.notes);
    assert!(
        distance(end, TIP) > before,
        "farther from the creeper: {end:?} ({before:.1} at the start)"
    );
    assert!(
        run.idle.is_empty(),
        "idle at {:?}: {:?}; trace {:?}",
        run.idle,
        run.notes,
        run.trace
    );
}

/// The wall case (v) placed: CI 46210049272's run, "wall (62, 21, -52) … placed".
const WALL: (i32, i32, i32) = (62, 21, -52);

/// The closing check stands down only while the creeper's way in stays shut (the director's
/// terms, 6:28 PM): case (v)'s wall placed and the stairs dug, the bot climbing down; the wall
/// taken away mid-climb (as a blast or another way would), the check is read again that very
/// tick, and no tick comes inside the fuse range.
#[test]
fn the_closing_check_comes_back_the_tick_the_wall_goes() {
    let r = rules();
    let mut w = pocket(TIP, 16, false);
    let mut d = retreat(&w, &r);
    let mut taken: Option<u64> = None;
    let run = drive_with(&mut w, &mut d, &r, 500, true, &mut |w, t| {
        let climbing = w.body.is_some_and(|b| b.pos[1] < 18.0);
        let walled = w.block_at(world::BlockPos::new(WALL.0, WALL.1, WALL.2))
            == Some(BlockKind::Cobblestone);
        if taken.is_none() && climbing && walled {
            set(w, WALL, BlockKind::Air);
            taken = Some(t);
        }
    });
    let at = taken.unwrap_or_else(|| panic!("never mid-climb under the wall: {:?}", run.notes));
    let ignored = run
        .notes
        .iter()
        .position(|n| n == "retreat path: route closing ignored: way in shut by (62, 21, -52)");
    assert!(ignored.is_some(), "the stand-down noted: {:?}", run.notes);
    let again = run
        .notes
        .iter()
        .position(|n| n.starts_with("retreat path: route closing checked again: way in open, "));
    let again = again.unwrap_or_else(|| panic!("the check back: {:?}", run.notes));
    assert_eq!(
        run.noted_at[again], at,
        "the same tick the wall went: {:?}",
        run.notes
    );
    assert!(ignored < Some(again), "{:?}", run.notes);
    let closest = run.closest.unwrap_or(f64::MAX);
    assert!(
        closest > r.fuse_range,
        "inside the fuse range, {closest:.3}: {:?}",
        run.notes
    );
}

/// #178 (docs/problems/creeper-standoff.md wall 2): cornered. The creeper in the tunnel's neck,
/// no block to wall or pillar with and nothing to dig in time: the way out says none, and from
/// then the creeper in reach is struck (its knock-back keeps the blast off), each blow noted.
/// Before the none it is never struck. Race 48090188041 rs-l00-b01 and rs-l05-b02 backed into
/// their dead ends, never struck, and were blown up at 14.3 and 19 health.
#[test]
fn a_cornered_bot_strikes_the_creeper_once_the_way_out_says_none() {
    let r = rules();
    let mut w = pocket(NECK, 0, false);
    let mut d = retreat(&w, &r);
    let run = drive(&mut w, &mut d, &r, 80, true);
    let none = run
        .notes
        .iter()
        .position(|n| n.starts_with("retreat way out: none ("))
        .unwrap_or_else(|| panic!("cornered, the way out says none: {:?}", run.notes));
    let none_at = run.noted_at[none];
    let strikes: Vec<u64> = run
        .acts
        .iter()
        .filter(|(_, a)| matches!(a, Act::Attack { entity } if *entity == CREEPER))
        .map(|(t, _)| *t)
        .collect();
    assert!(
        !strikes.is_empty(),
        "the creeper is struck: {:?}; {:?}",
        run.acts,
        run.notes
    );
    assert!(
        strikes.iter().all(|t| *t >= none_at),
        "never struck before the none (tick {none_at}): {strikes:?}"
    );
    let noted = run
        .notes
        .iter()
        .filter(|n| n.starts_with("cornered: strike Creeper 145 at ") && n.contains("no way out ("))
        .count();
    assert_eq!(noted, strikes.len(), "each blow noted: {:?}", run.notes);
    assert_eq!(d.cornered_strikes as usize, strikes.len());
    // Blows are a swing apart, not one a tick.
    assert!(
        strikes.windows(2).all(|p| p[1] - p[0] >= 10),
        "paced: {strikes:?}"
    );
}
