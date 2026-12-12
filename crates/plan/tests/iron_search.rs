//! The iron search (docs/problems/iron-search.md) on hand-built worlds: each choice of
//! `plan::iron` once. A heading into the bot's own tunnel is turned from, a strip turns after
//! its length and after stalling, a strip the feet left is ended, a box of open cells has no fresh
//! heading, a cave beyond view is found and a one-wide tunnel is not, the rise under the band and
//! the stairs' way with no fresh rock, and `[iron]` in config/goals.toml equal to the defaults.
//!
//! G3 (the honest search): a look sees iron on a cliff and not the ore one block inside it, a
//! ravine's floor from its edge and not a sealed cave; the planner walks to ore a look saw and
//! never to ore inside rock; each mode's budget spends it and hands over (ore given up, caves
//! rested, the strip relocated); ore seen is counted once and is progress; the strip counts the
//! blocks it cuts; and the whole search, run on a world of sealed caves and sealed ore round a
//! chamber, never holds a target in rock it has not seen.

use std::sync::Arc;

use data::BlockKind;
use plan::iron::{self, IronRules, IronSearch, Mode, Run, StripPlan};
use plan::{Aim, Plan, Task};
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

/// Stone from y 0 to 63, air over it, 7 by 7 chunk columns round the origin; the feet at
/// (0, 20, 0) in a carved cell.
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
    for x in -3..=3 {
        for z in -3..=3 {
            w.step(&Event::Packet(S2c::LevelChunkWithLight {
                x,
                z,
                column: Arc::clone(&col),
            }));
        }
    }
    let pos = [0.5, 20.0, 0.5];
    w.body = Some(physics::Body {
        pos,
        on_ground: true,
        ..physics::Body::default()
    });
    w.player.pos = Some(pos);
    carve(&mut w, (0, 20, 0));
    carve(&mut w, (0, 21, 0));
    w
}

fn set(w: &mut World, (x, y, z): (i32, i32, i32), k: BlockKind) {
    w.step(&Event::Packet(S2c::BlockUpdate {
        pos: (x, y, z),
        state: state(k),
    }));
}

fn carve(w: &mut World, c: (i32, i32, i32)) {
    set(w, c, BlockKind::Air);
}

/// A one-wide, two-high tunnel along x from `x0` to `x1` at z, feet at y.
fn tunnel_x(w: &mut World, x0: i32, x1: i32, y: i32, z: i32) {
    for x in x0..=x1 {
        carve(w, (x, y, z));
        carve(w, (x, y + 1, z));
    }
}

#[test]
fn a_heading_into_its_own_tunnel_is_turned_from() {
    let mut w = world();
    // The bot's own tunnel runs west from the feet: walking it again cuts nothing.
    tunnel_x(&mut w, -8, 0, 20, 0);
    let feet = (0, 20, 0);
    assert!(!iron::fresh(&w, feet, (-1, 0), 3));
    assert!(iron::fresh(&w, feet, (1, 0), 3));
    let dir = iron::fresh_heading(&w, feet, (-1, 0), 3);
    assert_eq!(dir, Some((0, -1)), "a quarter right of west, into rock");
}

#[test]
fn a_strip_turns_after_its_length() {
    let mut w = world();
    let rules = IronRules::default();
    let mut s = IronSearch::default();
    let (plan, notes) = s.next_strip(&w, (0, 20, 0), (1, 0), 0, &rules);
    assert_eq!(plan, StripPlan::Cut((1, 0)));
    assert!(
        notes
            .iter()
            .any(|(what, _)| what.starts_with("iron search: strip: begun"))
    );
    // The strip cut 24 blocks east and showed nothing.
    tunnel_x(&mut w, 0, 24, 20, 0);
    let (plan, notes) = s.next_strip(&w, (24, 20, 0), (1, 0), 0, &rules);
    assert_eq!(plan, StripPlan::Cut((0, 1)), "a quarter right of east");
    assert!(
        notes
            .iter()
            .any(|(what, _)| what == "iron search: strip: turned after 24 blocks")
    );
    assert_eq!(s.counts.turned_empty, 1);
    // The next turn is the other way: strips step across new ground, never round a square.
    assert!(s.left);
}

#[test]
fn a_stalled_strip_turns() {
    let w = world();
    let rules = IronRules::default();
    let mut s = IronSearch::default();
    let feet = (0, 20, 0);
    assert_eq!(
        s.next_strip(&w, feet, (1, 0), 0, &rules).0,
        StripPlan::Cut((1, 0))
    );
    // One tunnel no further along: kept.
    assert_eq!(
        s.next_strip(&w, feet, (1, 0), 0, &rules).0,
        StripPlan::Cut((1, 0))
    );
    // Two: turned.
    let (plan, notes) = s.next_strip(&w, feet, (1, 0), 0, &rules);
    assert_eq!(plan, StripPlan::Cut((0, 1)));
    assert!(
        notes
            .iter()
            .any(|(what, _)| what.starts_with("iron search: strip: stalled"))
    );
    assert_eq!(s.counts.turned_stalled, 1);
}

#[test]
fn a_strip_the_feet_left_is_ended_with_its_iron() {
    let mut w = world();
    let rules = IronRules::default();
    let mut s = IronSearch::default();
    s.next_strip(&w, (0, 20, 0), (1, 0), 2, &rules);
    // The bot walked off to ore five blocks to the side and came back with three more.
    carve(&mut w, (0, 20, 5));
    carve(&mut w, (0, 21, 5));
    let (plan, notes) = s.next_strip(&w, (0, 20, 5), (1, 0), 5, &rules);
    assert_eq!(plan, StripPlan::Cut((1, 0)));
    assert!(notes.iter().any(
        |(what, why)| what == "iron search: strip: left after 0 blocks"
            && why.contains("it gave 3 raw iron")
    ));
    assert_eq!(s.strip.map(|st| st.from), Some((0, 20, 5)));
}

#[test]
fn open_cells_on_every_side_leave_no_fresh_heading() {
    let mut w = world();
    tunnel_x(&mut w, -3, 3, 20, 0);
    for z in -3..=3 {
        carve(&mut w, (0, 20, z));
        carve(&mut w, (0, 21, z));
    }
    let rules = IronRules::default();
    let mut s = IronSearch::default();
    let (plan, notes) = s.next_strip(&w, (0, 20, 0), (1, 0), 0, &rules);
    assert_eq!(plan, StripPlan::NoFresh);
    assert!(
        notes
            .iter()
            .any(|(what, _)| what == "iron search: strip: no fresh rock on any heading")
    );
    // Then stairs to another level: down from the depth, up from just over the rise line.
    assert!(iron::no_fresh_down((0, 16, 0), Some(16), &rules));
    assert!(!iron::no_fresh_down((0, 5, 0), Some(16), &rules));
}

/// The eye over the feet at (0, 20, 0).
const EYE: [f64; 3] = [0.5, 21.62, 0.5];

/// A room 5 by 5 by 3 (feet y 20 to 22) round (cx, 20, cz).
fn room(w: &mut World, cx: i32, cz: i32) {
    for x in cx - 2..=cx + 2 {
        for z in cz - 2..=cz + 2 {
            for y in 20..=22 {
                carve(w, (x, y, z));
            }
        }
    }
}

#[test]
fn a_cave_sealed_behind_rock_is_not_sought() {
    let mut w = world();
    let rules = IronRules::default();
    // A room 30 south, in the chunk data, behind 27 blocks of rock no face of which was seen.
    room(&mut w, 0, 30);
    assert!(iron::cave_cell(&w, (0, 20, 30)), "a cave by its shape");
    assert!(!iron::cave_seen(&w, EYE, (0, 20, 30)), "but not seen");
    assert_eq!(iron::cave_near(&w, (0, 20, 0), EYE, &rules, &[]), None);
}

#[test]
fn a_cave_seen_beyond_view_is_found_and_a_tunnel_is_not() {
    let mut w = world();
    let rules = IronRules::default();
    // A one-wide tunnel 30 east: no cross of open cells, not a cave.
    tunnel_x(&mut w, 26, 34, 20, 0);
    assert_eq!(iron::cave_near(&w, (0, 20, 0), EYE, &rules, &[]), None);
    // A room 30 south, open to the feet along a corridor: seen.
    room(&mut w, 0, 30);
    for z in 0..=28 {
        carve(&mut w, (0, 20, z));
        carve(&mut w, (0, 21, z));
    }
    // A second room 30 west, sealed: never chosen, though as near.
    room(&mut w, -30, 0);
    assert!(iron::cave_seen(&w, EYE, (0, 20, 30)));
    assert!(!iron::cave_seen(&w, EYE, (-30, 20, 0)));
    assert!(!iron::cave_cell(&w, (30, 20, 0)));
    // The room's nearest cave cell: its edge where the corridor comes in, open on all four sides.
    assert_eq!(
        iron::cave_near(&w, (0, 20, 0), EYE, &rules, &[]),
        Some((0, 20, 28))
    );
    // Taken already: not sought again.
    assert_eq!(
        iron::cave_near(&w, (0, 20, 0), EYE, &rules, &[(0, 20, 31)]),
        None
    );
    // Nearer than `cave_from`: its walls are already in view, not sought.
    let eye = [0.5, 21.62, 20.5];
    assert_eq!(iron::cave_near(&w, (0, 20, 20), eye, &rules, &[]), None);
}

#[test]
fn unseen_air_ahead_is_rock_to_a_strip() {
    let mut w = world();
    // A pocket two blocks east, sealed: never seen, so no reason to turn from it.
    for y in 20..=21 {
        carve(&mut w, (2, y, 0));
        carve(&mut w, (3, y, 0));
    }
    assert!(iron::fresh(&w, (0, 20, 0), (1, 0), 3));
    // Opened to the feet, it is seen, and the strip turns from it.
    carve(&mut w, (1, 20, 0));
    carve(&mut w, (1, 21, 0));
    assert!(!iron::fresh(&w, (0, 20, 0), (1, 0), 3));
}

#[test]
fn no_fresh_rock_twice_at_one_place_hands_it_to_the_relocation() {
    let rules = IronRules::default();
    let mut s = IronSearch::default();
    assert!(
        !s.boxed_again((0, 12, 0), 0, &rules),
        "the first: stairs to another level"
    );
    assert!(
        s.boxed_again((0, 12, 0), 20, &rules),
        "the second there: relocate"
    );
    assert!(
        !s.boxed_again((0, 12, 0), 40, &rules),
        "and the count starts again"
    );
    // A place far off is another place.
    assert!(!s.boxed_again((30, 12, 0), 60, &rules));
    // Race 46231410438's round: no fresh rock at a cell, stairs down six, a strip begun, the mine
    // walked the bot back up, and no fresh rock two blocks from the first, 1,000 ticks on.
    let mut s = IronSearch::default();
    assert!(!s.boxed_again((9, 15, -99), 6820, &rules));
    assert!(
        !s.boxed_again((9, 9, -105), 7200, &rules),
        "six down: another level"
    );
    assert!(
        s.boxed_again((11, 15, -100), 7820, &rules),
        "back near the first, though a strip was begun between"
    );
    // Long after, the same place is judged again.
    let mut s = IronSearch::default();
    assert!(!s.boxed_again((0, 12, 0), 0, &rules));
    assert!(!s.boxed_again((0, 12, 0), rules.boxed_ticks + 1, &rules));
}

#[test]
fn under_the_band_the_search_rises() {
    let rules = IronRules::default();
    assert!(iron::below_band((0, -23, 0), &rules));
    assert!(
        iron::below_band((0, 7, 0), &rules),
        "deepslate mixes in up to y 8"
    );
    assert!(!iron::below_band((0, 8, 0), &rules));
    assert!(iron::is_iron_row(&[
        BlockKind::IronOre,
        BlockKind::DeepslateIronOre
    ]));
    assert!(!iron::is_iron_row(&[BlockKind::CoalOre]));
}

#[test]
fn the_config_holds_the_defaults() {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../config/goals.toml"
    ))
    .unwrap_or_default();
    let v: toml::Value = toml::from_str(&text).unwrap_or_else(|e| panic!("goals.toml: {e}"));
    let r: IronRules = v
        .get("iron")
        .cloned()
        .unwrap_or_else(|| panic!("no [iron] in goals.toml"))
        .try_into()
        .unwrap_or_else(|e| panic!("[iron]: {e}"));
    assert_eq!(r, IronRules::default());
}

// >>> G3: the honest search (looks, ore in sight, the modes' budgets, the no-X-ray guards).

const IRON: [BlockKind; 2] = [BlockKind::IronOre, BlockKind::DeepslateIronOre];

fn place_body(w: &mut World, pos: [f64; 3]) {
    w.body = Some(physics::Body {
        pos,
        on_ground: true,
        ..physics::Body::default()
    });
    w.player.pos = Some(pos);
}

fn eye(pos: [f64; 3]) -> [f64; 3] {
    [pos[0], pos[1] + physics::EYE_HEIGHT, pos[2]]
}

/// Every look round from `eye` for the turns `0..turns`, together: a still bot's looks fill in
/// between each other.
fn looks(w: &World, eye: [f64; 3], turns: u64) -> iron::Look {
    let rules = IronRules::default();
    let mut all = iron::Look::default();
    for t in 0..turns {
        let l = iron::look(w, eye, t, &rules, &IRON);
        for c in l.ore {
            if !all.ore.contains(&c) {
                all.ore.push(c);
            }
        }
        for c in l.caves {
            if !all.caves.contains(&c) {
                all.caves.push(c);
            }
        }
    }
    all
}

/// A cliff on the surface at x 30 to 33 (stone from y 64 to 72, z -6 to 6): iron ore in its west
/// face at `face`, and iron ore one block inside it, behind the face's stone.
fn cliff(w: &mut World, face: &[(i32, i32, i32)]) -> (i32, i32, i32) {
    for x in 30..=33 {
        for y in 64..=72 {
            for z in -6..=6 {
                set(w, (x, y, z), BlockKind::Stone);
            }
        }
    }
    for c in face {
        set(w, *c, BlockKind::IronOre);
    }
    let inside = (32, 66, 0);
    set(w, inside, BlockKind::IronOre);
    inside
}

#[test]
fn a_look_sees_iron_on_a_cliff_and_never_the_ore_inside_it() {
    let mut w = world();
    let pos = [0.5, 64.0, 0.5];
    place_body(&mut w, pos);
    let face = [(30, 66, 0), (30, 67, 0), (30, 66, 1), (30, 67, 1)];
    let inside = cliff(&mut w, &face);
    let seen = looks(&w, eye(pos), 128);
    assert!(
        seen.ore.iter().any(|c| face.contains(c)),
        "the cliff's face ore is in some look: {:?}",
        seen.ore
    );
    assert!(
        !seen.ore.contains(&inside),
        "the ore inside the cliff is never in a look"
    );
    assert!(seen.ore.iter().all(|c| face.contains(c)));
}

#[test]
fn a_look_sees_a_ravine_floor_from_its_edge_and_never_a_sealed_cave() {
    let mut w = world();
    // A ravine open to the sky: x 20 to 50, z -2 to 2, its floor at y 40.
    for x in 20..=50 {
        for z in -2..=2 {
            for y in 40..=63 {
                carve(&mut w, (x, y, z));
            }
        }
    }
    // A cave sealed in the rock on the other side, in the band.
    for x in -32..=-28 {
        for z in -2..=2 {
            for y in 40..=42 {
                carve(&mut w, (x, y, z));
            }
        }
    }
    assert!(iron::cave_cell(&w, (-30, 40, 0)), "a cave by its shape");
    let pos = [19.5, 64.0, 0.5];
    place_body(&mut w, pos);
    let seen = looks(&w, eye(pos), 64);
    assert!(
        seen.caves.iter().any(|c| c.0 >= 43 && c.1 == 40),
        "the ravine's floor, 24 or more off, is in some look: {:?}",
        seen.caves
    );
    assert!(
        seen.caves.iter().all(|c| c.0 >= 20 && c.1 <= 56),
        "only the ravine, inside the band: {:?}",
        seen.caves
    );
}

/// The cells the planner aims at now.
fn aims(p: &Plan) -> Vec<(i32, i32, i32)> {
    let mut out = Vec::new();
    match &p.task {
        Task::ToLog(w) | Task::Explore(w) => out.push(w.target),
        _ => {}
    }
    if let Some((c, _, _)) = p.toward {
        out.push(c);
    }
    out.extend(p.iron.cave_aim.map(|(c, _)| c));
    out.extend(p.iron.ore_aim.map(|(c, _)| c));
    out.extend(p.iron.ore.iter().copied());
    out.extend(p.iron.caves_seen.iter().copied());
    out
}

#[test]
fn the_planner_walks_to_iron_a_look_saw_and_never_to_ore_in_rock() {
    let mut w = world();
    let pos = [0.5, 64.0, 0.5];
    place_body(&mut w, pos);
    // Face ore at the cliff's foot, 30 off: out of exposed_near's 24.
    let face = [(30, 64, 0), (30, 65, 0), (30, 64, 1), (30, 65, 1)];
    let inside = cliff(&mut w, &face);
    let mut p = Plan::new(Aim::IronKit);
    let mut chose = None;
    for k in 0..160u64 {
        let tick = k * 100;
        let t = p.iron_search(&w, &IRON, (1, 0), Some(16), false, tick);
        assert!(
            !aims(&p).contains(&inside),
            "tick {tick}: aimed at the ore inside the cliff"
        );
        if let Some(t) = t {
            p.task = t;
            chose = Some(tick);
            break;
        }
    }
    assert!(chose.is_some(), "no choice in 160 looks: {:#?}", p.events);
    let aimed = aims(&p);
    assert!(
        aimed.iter().any(|c| face.contains(c)),
        "aims {aimed:?}, events {:#?}",
        p.events
    );
    assert!(
        p.events
            .iter()
            .any(|e| e.what.starts_with("iron search: seen: ore at"))
    );
    assert!(
        p.events
            .iter()
            .any(|e| e.what.starts_with("iron search: ore in sight: walk to")
                || e.what.starts_with("iron search: ore in sight: dig toward")),
        "{:#?}",
        p.events
    );
    assert_eq!(p.iron.run.map(|r| r.mode), Some(Mode::Ore));
    assert!(p.iron.counts.looks > 0 && p.iron.counts.ore_seen > 0);
    // The task's reason is the tick's last note: the pick, with the mode change before it.
    let last = p.events.last().map(|e| e.what.clone()).unwrap_or_default();
    assert!(
        last.starts_with("iron search: ore in sight:"),
        "last note {last}"
    );
    let n = p.events.len();
    assert_eq!(p.events[n - 2].what, "iron search: mode now: ore in sight");
}

#[test]
fn each_mode_past_its_budget_is_spent_and_hands_over() {
    let rules = IronRules::default();
    // Ore in sight: past its ticks, the targets are given up.
    let mut s = IronSearch {
        ore: vec![(40, 60, 0)],
        ..IronSearch::default()
    };
    assert!(s.enter(Mode::Ore, 0, 0).is_some(), "a new mode is noted");
    assert!(s.enter(Mode::Ore, 0, 10).is_none(), "the same mode is not");
    assert!(s.spent(&rules, rules.ore_budget - 1).is_none());
    let (mode, what, why) = s
        .spent(&rules, rules.ore_budget)
        .unwrap_or_else(|| panic!("ore mode not spent"));
    assert_eq!(mode, Mode::Ore);
    assert_eq!(what, "iron search: mode spent: ore in sight");
    assert!(why.contains("0 ore"), "{why}");
    assert!(s.ore.is_empty() && s.ore_given == vec![(40, 60, 0)]);
    assert_eq!(s.run, None);
    // A look does not bring a given-up ore back.
    let l = iron::Look {
        ore: vec![(40, 60, 0)],
        caves: vec![],
        sculk: vec![],
    };
    s.take_look(&l, (0, 60, 0), &rules, 3000);
    assert!(s.ore.is_empty());
    // Caves: past their ticks, they rest.
    let mut s = IronSearch::default();
    s.enter(Mode::Cave, 0, 100);
    let spent = s.spent(&rules, 100 + rules.cave_budget).map(|x| x.0);
    assert_eq!(spent, Some(Mode::Cave));
    assert_eq!(s.cave_rest_until, 100 + rules.cave_budget + rules.cave_rest);
    // The strip: past its blocks with no iron, or past its ticks.
    let mut s = IronSearch::default();
    s.enter(Mode::Strip, 0, 0);
    if let Some(r) = s.run.as_mut() {
        r.blocks = rules.strip_budget - 1;
    }
    assert!(s.spent(&rules, 10).is_none());
    if let Some(r) = s.run.as_mut() {
        r.blocks = rules.strip_budget;
    }
    assert_eq!(s.spent(&rules, 10).map(|x| x.0), Some(Mode::Strip));
    assert_eq!(s.counts.spent_strip, 1);
    let mut s = IronSearch::default();
    s.enter(Mode::Strip, 0, 0);
    assert_eq!(
        s.spent(&rules, rules.strip_ticks).map(|x| x.0),
        Some(Mode::Strip)
    );
}

#[test]
fn ore_seen_is_counted_once_and_is_progress() {
    let mut s = IronSearch::default();
    s.enter(Mode::Strip, 0, 0);
    if let Some(r) = s.run.as_mut() {
        r.blocks = 50;
    }
    assert_eq!(s.saw(&[(1, 20, 3)], 500), vec![(1, 20, 3)]);
    let r = s.run.unwrap_or_else(|| panic!("no run"));
    assert_eq!((r.quiet_from, r.blocks, r.ore), (500, 0, 1));
    assert!(s.saw(&[(1, 20, 3)], 600).is_empty(), "the same ore again");
    assert_eq!(s.counts.ore_seen, 1);
    assert_eq!(s.run.map(|r| r.quiet_from), Some(500));
    // A raw iron gained is progress too.
    s.progress(1, 700);
    assert_eq!(s.run.map(|r| (r.quiet_from, r.raw_at)), Some((700, 1)));
    s.progress(1, 800);
    assert_eq!(s.run.map(|r| r.quiet_from), Some(700));
}

#[test]
fn the_strip_counts_the_blocks_it_cuts() {
    let mut w = world();
    let rules = IronRules::default();
    let mut s = IronSearch::default();
    s.enter(Mode::Strip, 0, 0);
    s.next_strip(&w, (0, 20, 0), (1, 0), 0, &rules);
    tunnel_x(&mut w, 0, 10, 20, 0);
    s.next_strip(&w, (10, 20, 0), (1, 0), 0, &rules);
    assert_eq!(s.run.map(|r| r.blocks), Some(10));
    // No further along: no blocks.
    s.next_strip(&w, (10, 20, 0), (1, 0), 0, &rules);
    assert_eq!(s.run.map(|r| r.blocks), Some(10));
}

#[test]
fn a_spent_strip_hands_the_place_to_the_relocation() {
    let w = world();
    let rules = IronRules::default();
    let mut p = Plan::new(Aim::IronKit);
    p.iron.run = Some(Run {
        mode: Mode::Strip,
        from: 0,
        quiet_from: 0,
        raw_at: 0,
        blocks: rules.strip_budget,
        ore: 0,
    });
    let t = p.iron_search(&w, &IRON, (1, 0), Some(16), true, 10);
    assert!(matches!(t, Some(Task::Idle)), "{t:?}");
    assert!(
        p.events
            .iter()
            .any(|e| e.what == "iron search: mode spent: strip"),
        "{:#?}",
        p.events
    );
    assert!(p.events.iter().any(|e| e.what.starts_with("relocate (")));
    assert_eq!(p.iron.counts.spent_strip, 1);
}

#[test]
fn a_look_takes_only_caves_in_reach_and_apart() {
    let rules = IronRules::default();
    let mut s = IronSearch::default();
    let l = iron::Look {
        ore: vec![(100, 20, 0), (40, 20, 0)],
        caves: vec![(30, 20, 0), (33, 20, 0), (0, 20, 60)],
        sculk: vec![],
    };
    let (ore, caves) = s.take_look(&l, (0, 20, 0), &rules, 0);
    assert_eq!(
        ore,
        vec![(40, 20, 0)],
        "only the one in reach is seen as progress"
    );
    assert_eq!(
        s.ore,
        vec![(40, 20, 0)],
        "only the one in reach is a target"
    );
    assert_eq!(
        caves,
        vec![(30, 20, 0)],
        "one cave of two together; none past the reach"
    );
    // Taken, the cave and its neighbours leave the look's list.
    s.take_cave((31, 20, 0), &rules);
    assert!(s.caves_seen.is_empty());
}

#[test]
fn the_search_never_holds_a_target_in_rock_it_has_not_seen() {
    let mut w = world();
    // A cave the bot sees, along a corridor east to a room at (30, 20, 0).
    tunnel_x(&mut w, 0, 28, 20, 0);
    room(&mut w, 30, 0);
    // Caves sealed in the rock south, west and north, and sealed ore round the chamber.
    let sealed_rooms = [(0, 30), (-30, 0), (0, -30)];
    for (x, z) in sealed_rooms {
        room(&mut w, x, z);
    }
    let sealed_ore = [
        (4, 20, 4),
        (-4, 20, -4),
        (5, 23, 0),
        (0, 22, 5),
        (20, 20, 3),
    ];
    for c in sealed_ore {
        set(&mut w, c, BlockKind::IronOre);
    }
    let in_sealed = |c: (i32, i32, i32)| {
        sealed_rooms
            .iter()
            .any(|(x, z)| (c.0 - x).abs() <= 3 && (c.2 - z).abs() <= 3 && (19..=23).contains(&c.1))
            || sealed_ore
                .iter()
                .any(|o| (o.0 - c.0).abs() <= 1 && (o.1 - c.1).abs() <= 1 && (o.2 - c.2).abs() <= 1)
    };
    let mut p = Plan::new(Aim::IronKit);
    let mut chose = 0;
    for k in 0..40u64 {
        let tick = k * 100;
        if let Some(t) = p.iron_search(&w, &IRON, (1, 0), Some(16), true, tick) {
            p.task = t;
            chose += 1;
        }
        for c in aims(&p) {
            assert!(
                !in_sealed(c),
                "tick {tick}: a target {c:?} in sealed rock; {:#?}",
                p.events
            );
        }
    }
    assert!(chose > 0);
    assert!(
        p.events
            .iter()
            .any(|e| e.what.starts_with("iron search: cave in sight: walk into")),
        "the seen cave is taken: {:#?}",
        p.events
    );
    assert!(p.iron.ore_known.iter().all(|c| !in_sealed(*c)));
}
// <<< G3

// >>> G3: the deep dark (#78's relay: all 7 warden deaths at iron depth in pale-garden's deep
// dark). Sculk seen keeps every iron target, cave and tunnel at the margin; sculk unseen steers
// nothing.

/// The chamber round the feet (a room 5 by 5 by 3) with iron in its east wall at (3, 20, 0),
/// its face open to the room.
fn chamber() -> World {
    let mut w = world();
    room(&mut w, 0, 0);
    set(&mut w, (3, 20, 0), BlockKind::IronOre);
    w
}

/// Looks round at ten ticks in turn.
fn look_a_while(p: &mut Plan, w: &World) {
    for k in 0..10u64 {
        p.iron_look(w, &IRON, k * 100);
    }
}

#[test]
fn seen_sculk_beside_seen_ore_refuses_the_ore() {
    let mut w = chamber();
    // A sculk sensor on the chamber's floor, in plain view.
    set(&mut w, (-2, 20, -2), BlockKind::SculkSensor);
    let mut p = Plan::new(Aim::IronKit);
    look_a_while(&mut p, &w);
    assert!(
        p.iron.sculk.contains(&(-2, 20, -2)),
        "the sensor is seen: {:?}",
        p.iron.sculk
    );
    assert!(
        p.events
            .iter()
            .any(|e| e.what == "iron search: deep dark: sculk seen at (-2, 20, -2)")
    );
    let ore = (3, 20, 0);
    let lit = p.iron_dark(&[(ore, memory::sight::Source::Ray)], 1000);
    assert!(lit.is_empty(), "the ore within the margin is refused");
    assert!(
        p.events
            .iter()
            .any(|e| e.what == "iron search: deep dark: ore refused at (3, 20, 0)"),
        "{:#?}",
        p.events
    );
    assert_eq!(p.iron.dark.ore, 1);
    // Said once.
    p.iron_dark(&[(ore, memory::sight::Source::Ray)], 1100);
    assert_eq!(p.iron.dark.ore, 1);
}

#[test]
fn sculk_never_seen_steers_nothing() {
    let mut w = chamber();
    // A sculk sensor sealed in the rock three blocks behind the west wall: in the chunk data,
    // never in sight.
    set(&mut w, (-6, 20, 0), BlockKind::SculkSensor);
    let mut p = Plan::new(Aim::IronKit);
    look_a_while(&mut p, &w);
    assert!(p.iron.sculk.is_empty(), "{:?}", p.iron.sculk);
    let ore = (3, 20, 0);
    let lit = p.iron_dark(&[(ore, memory::sight::Source::Ray)], 1000);
    assert_eq!(lit.len(), 1, "the ore is not refused");
    assert!(
        !p.events
            .iter()
            .any(|e| e.what.starts_with("iron search: deep dark")),
        "{:#?}",
        p.events
    );
    // And the search runs as anywhere: no relocation for unseen sculk.
    let t = p.iron_search(&w, &IRON, (1, 0), Some(16), true, 1000);
    assert!(!matches!(t, Some(Task::Idle)), "{t:?}");
}

#[test]
fn feet_in_the_margin_of_seen_sculk_relocate() {
    let mut w = chamber();
    set(&mut w, (-2, 20, -2), BlockKind::SculkShrieker);
    let mut p = Plan::new(Aim::IronKit);
    let t = p.iron_search(&w, &IRON, (1, 0), Some(16), true, 0);
    assert!(matches!(t, Some(Task::Idle)), "{t:?}");
    assert!(
        p.events
            .iter()
            .any(|e| e.what == "iron search: deep dark: relocate from (0, 20, 0)"),
        "{:#?}",
        p.events
    );
    assert!(p.events.iter().any(|e| e.what.starts_with("relocate (")));
    assert_eq!(p.iron.dark.relocations, 1);
}

#[test]
fn a_strip_never_heads_within_the_margin_of_seen_sculk() {
    let w = world();
    let rules = IronRules::default();
    let mut s = IronSearch {
        sculk: vec![(22, 20, 0)],
        ..IronSearch::default()
    };
    // East, the strip's sixth step would be 16 from the sculk: refused; a quarter right, south,
    // stays past the margin.
    assert_eq!(
        iron::dark_ahead(&s.sculk, (0, 20, 0), (1, 0), rules.dark_margin),
        Some((22, 20, 0))
    );
    let (plan, notes) = s.next_strip(&w, (0, 20, 0), (1, 0), 0, &rules);
    assert_eq!(plan, StripPlan::Cut((0, 1)));
    assert!(
        notes
            .iter()
            .any(|(what, _)| what == "iron search: deep dark: heading (1, 0) refused"),
        "{notes:?}"
    );
    assert_eq!(s.dark.headings, 1);
}

#[test]
fn sculk_is_kept_apart_and_said_once_a_deep_dark() {
    let rules = IronRules::default();
    let mut s = IronSearch::default();
    let new = s.take_sculk(&[(0, 10, 0), (1, 10, 0), (5, 10, 0), (40, 10, 0)], &rules);
    assert_eq!(new, vec![(0, 10, 0), (40, 10, 0)], "one note a deep dark");
    assert_eq!(s.sculk, vec![(0, 10, 0), (5, 10, 0), (40, 10, 0)]);
    assert!(iron::is_sculk(BlockKind::SculkVein));
    assert!(!iron::is_sculk(BlockKind::Stone));
}
// <<< G3 deep dark

/// Judge race 46231410438 (rs-l00-b00, 8140 to 8380): a dig walk's route that ran out of ground
/// 13 blocks short of iron 24 up was walked anyway, pulling the bot back up its stairs; one that
/// ran out 2 blocks from iron failed `NoPath` there and the ore was refused. A route that runs
/// out of ground is a way only when its end has the block within reach.
#[test]
fn a_dig_walk_whose_ground_runs_out_out_of_reach_is_short() {
    let mut w = world();
    tunnel_x(&mut w, 0, 5, 20, 0);
    // Iron ten up in the rock over the tunnel: the ground ends out of reach of it.
    set(&mut w, (3, 30, 0), BlockKind::IronOre);
    let mut far = plan::walk::Walk::to_dig((3, 30, 0), 0);
    assert!(far.route_now(&w, 0), "a route toward it, as before");
    assert!(far.enclosed_short(), "and it ends out of reach");
    // Iron in the wall a step past the tunnel's end: the route stops short of the goal, but
    // within reach of the block.
    set(&mut w, (7, 21, 1), BlockKind::IronOre);
    let mut near = plan::walk::Walk::to_dig((7, 21, 1), 0);
    assert!(near.route_now(&w, 0));
    assert!(near.ends_in_reach(), "the tunnel's end reaches it");
    assert!(!near.enclosed_short());
    assert!(plan::walk::in_reach_from((5, 20, 0), (7, 21, 1)));
    assert!(!plan::walk::in_reach_from((5, 20, 0), (3, 30, 0)));
}

/// Judge race 46231410438: 629 of 767 coal tunnels at the row's depth ended in under 100 ticks
/// having cut nothing, walking the bot's own tunnel again. The other rows' tunnels now go into
/// fresh rock: on the held heading while it is fresh, turned (and held) when it is not, and with
/// no fresh heading the place goes to the relocation.
#[test]
fn the_other_rows_tunnel_into_fresh_rock() {
    let coal = [BlockKind::CoalOre, BlockKind::DeepslateCoalOre];
    let mut w = world();
    // The bot's own tunnel runs west from the feet.
    tunnel_x(&mut w, -8, 0, 20, 0);
    let mut p = Plan::new(Aim::IronKit);
    // East is fresh rock: held.
    assert_eq!(p.fresh_tunnel(&w, &coal, (1, 0), 10), (1, 0));
    assert_eq!(p.iron.counts.tunnel_fresh, 1);
    // West is its own tunnel: turned a quarter, and the heading held from then on.
    let d = p.fresh_tunnel(&w, &coal, (-1, 0), 20);
    assert_ne!(d, (-1, 0));
    assert_eq!(iron::heading_of(d), p.heading);
    assert_eq!(p.iron.counts.tunnel_turned, 1);
    assert!(
        p.events
            .iter()
            .any(|e| e.what.starts_with("fresh tunnel: turned to")),
        "{:#?}",
        p.events
    );
    // Boxed in open cells it has seen on every side: spent, relocated.
    let mut w = world();
    for x in -4..=4 {
        for z in -4..=4 {
            carve(&mut w, (x, 20, z));
            carve(&mut w, (x, 21, z));
        }
    }
    let mut p = Plan::new(Aim::IronKit);
    assert_eq!(p.fresh_tunnel(&w, &coal, (1, 0), 30), (1, 0));
    assert_eq!(p.iron.counts.tunnel_spent, 1);
    assert!(p.relocate);
    assert!(
        p.events
            .iter()
            .any(|e| e.what.starts_with("fresh tunnel: no fresh rock"))
    );
}

/// The iron-kit aim's stock: a bare bot at the surface gathers logs before its first descent, for
/// `stock_ticks` at most; a bot that starts under rock is never sent up for them.
#[test]
fn a_bare_bot_at_the_surface_stocks_logs_and_one_under_rock_does_not() {
    let rules = IronRules::default();
    let mut w = world();
    place_body(&mut w, [0.5, 64.0, 0.5]);
    let mut p = Plan::new(Aim::IronKit);
    assert!(p.kit_stock(&w, 100), "no logs held: the stock row");
    assert!(p.kit_stock(&w, 200));
    assert!(
        p.events
            .iter()
            .filter(|e| e.what.starts_with("kit stock: gather"))
            .count()
            == 1
    );
    assert!(
        !p.kit_stock(&w, 100 + rules.stock_ticks),
        "looked long enough"
    );
    assert!(p.stocked);
    assert!(!p.kit_stock(&w, 200 + rules.stock_ticks));
    // Under rock at its first choice: on with what it holds.
    let w = world();
    let mut p = Plan::new(Aim::IronKit);
    assert!(!p.kit_stock(&w, 100));
    assert!(p.stocked);
    assert!(
        p.events
            .iter()
            .any(|e| e.what == "kit stock: not from a bare start")
    );
}

fn skeleton(w: &mut World, id: i32, pos: [f64; 3]) {
    w.step(&Event::Packet(S2c::AddEntity {
        id,
        uuid: [0; 16],
        kind: data::EntityKind::Skeleton.id(),
        x: pos[0],
        y: pos[1],
        z: pos[2],
        velocity: [0.0; 3],
    }));
}

/// Judge race 46810170999: 23 bots shot dead before the kit, walking back out to ore between
/// retreats to cover. Hurt with a skeleton near, a mine row holds out of its sight: where it
/// stands when no shooter sees it, never in the open (seen, it goes to cover or digs in), until
/// health is back over the line.
#[test]
fn hurt_with_a_shooter_near_the_bot_holds_out_of_its_sight() {
    // A skeleton sealed in rock six blocks off: near, but it does not see the bot.
    let mut w = world();
    carve(&mut w, (6, 20, 3));
    carve(&mut w, (6, 21, 3));
    skeleton(&mut w, 50, [6.5, 20.0, 3.5]);
    w.player.health = Some(20.0);
    let mut p = Plan::new(Aim::IronKit);
    assert!(p.shot_hold(&w, 10).is_none(), "whole: works on");
    w.player.health = Some(10.0);
    assert!(
        matches!(p.shot_hold(&w, 20), Some(Task::Idle)),
        "hurt, unseen: holds"
    );
    assert!(matches!(p.shot_hold(&w, 40), Some(Task::Idle)));
    assert_eq!(p.iron.holds, 1, "one hold, said once");
    w.player.health = Some(14.0);
    assert!(p.shot_hold(&w, 60).is_none(), "health back over: works on");
    assert!(p.events.iter().any(|e| e.what == "shot hold: over"));
    // The same skeleton down the bot's own tunnel: it sees the bot, so no hold in the open.
    let mut w = world();
    tunnel_x(&mut w, 0, 6, 20, 0);
    skeleton(&mut w, 51, [6.5, 20.0, 0.5]);
    w.player.health = Some(10.0);
    let mut p = Plan::new(Aim::IronKit);
    let t = p.shot_hold(&w, 20);
    assert!(
        matches!(t, Some(Task::Explore(_) | Task::Stairs(_))),
        "seen: to cover or dug in, {t:?}"
    );
    assert_eq!(p.iron.holds_cover + p.iron.holds_dug, 1);
}

/// Race 46810170999's rs-l04-b04 spawned on a spruce's crown and stood there 20,000 ticks: every
/// walk and explore failed `NoPath`. On leaves with a short fall onto a floor it sees, it digs the
/// leaves under its feet; over a long fall it does not.
#[test]
fn on_a_crown_the_bot_digs_down_through_the_leaves_only_over_a_short_fall() {
    let mut w = world();
    place_body(&mut w, [0.5, 70.0, 0.5]);
    set(&mut w, (0, 69, 0), BlockKind::SpruceLeaves);
    let mut p = Plan::new(Aim::IronKit);
    // Five open cells under the leaves to the stone at 63: too far.
    assert!(p.canopy_down(&w, 10).is_none());
    // A layer of leaves two cells down: a fall of two.
    set(&mut w, (0, 66, 0), BlockKind::SpruceLeaves);
    assert!(matches!(p.canopy_down(&w, 20), Some(Task::Dig(_))));
    assert_eq!(p.iron.counts.canopy_digs, 1);
    assert!(
        p.events
            .iter()
            .any(|e| e.what.starts_with("canopy: dig the leaves under the feet"))
    );
    // Not on leaves: nothing.
    let w = world();
    assert!(p.canopy_down(&w, 30).is_none());
}

/// #218 (wall 35): race 48964450627's lanes stood on a spruce's crown with the provision gate
/// held, and every walk of the look failed. A failed walk on a crown is answered by the way down,
/// noted; with no walk failed, or off the leaves, the gate leaves the look alone.
#[test]
fn the_gate_takes_the_bot_down_off_a_crown_once_a_walk_failed() {
    let mut w = world();
    place_body(&mut w, [0.5, 70.0, 0.5]);
    set(&mut w, (0, 69, 0), BlockKind::SpruceLeaves);
    set(&mut w, (0, 66, 0), BlockKind::SpruceLeaves);
    let mut p = Plan::new(Aim::Race);
    assert!(p.gate_perch(&w, 10).is_none(), "no walk failed yet");
    p.failed_in_row = 1;
    assert!(matches!(p.gate_perch(&w, 20), Some(Task::Dig(_))));
    assert_eq!(
        p.events
            .iter()
            .filter(|e| e.what == "provisions: down off the crown")
            .count(),
        1
    );
    // On the ground: nothing, and nothing noted.
    let w = world();
    assert!(p.gate_perch(&w, 30).is_none());
    assert_eq!(
        p.events
            .iter()
            .filter(|e| e.what == "provisions: down off the crown")
            .count(),
        1
    );
}

/// Race 47710628785 (fresh-750288815391592359): rs-l00-b02 and b03 spawned on a tall birch's crown
/// at (-43, 79, -109), the ground 13 under it, the trunk two cells off; every walk to the logs
/// below failed `NoPath`. With the fall under the feet too long the bot walks over the crown to
/// the cell over the trunk, then digs the leaves there onto the trunk's top log.
#[test]
fn on_a_tall_crown_the_bot_walks_to_the_trunk_and_digs_down_onto_it() {
    let mut w = world();
    // The trunk at (1, 64..=71, 2) on the stone; the crown one layer of leaves at y 72 round it,
    // over the trunk too; the ground's top at 63.
    for y in 64..=71 {
        set(&mut w, (1, y, 2), BlockKind::BirchLog);
    }
    for x in -2..=4 {
        for z in -1..=5 {
            set(&mut w, (x, 72, z), BlockKind::BirchLeaves);
        }
    }
    place_body(&mut w, [0.5, 73.0, 0.5]);
    let mut p = Plan::new(Aim::IronKit);
    // Not over the trunk: the choice's first look (`canopy_over_trunk`) passes.
    assert!(p.canopy_over_trunk(&w, 5).is_none());
    // Eight open cells under the leaves at the feet: over to the trunk, not a dig.
    let t = p.canopy_down(&w, 10);
    let Some(Task::Explore(walk)) = t else {
        panic!("a walk to the trunk, got {t:?}");
    };
    assert_eq!(walk.target, (1, 73, 2));
    assert_eq!(p.iron.counts.canopy_trunks, 1);
    assert_eq!(p.iron.counts.canopy_digs, 0);
    assert!(
        p.events
            .iter()
            .any(|e| e.what == "canopy: to the trunk at (1, 71, 2)")
    );
    // Over the trunk: the leaves under the feet are dug, a fall of none onto the log.
    place_body(&mut w, [1.5, 73.0, 2.5]);
    assert!(matches!(p.canopy_down(&w, 20), Some(Task::Dig(_))));
    assert_eq!(p.iron.counts.canopy_digs, 1);
    // ... and the choice's first look digs it too, before any walk to a log (race 47737669748).
    assert!(matches!(p.canopy_over_trunk(&w, 25), Some(Task::Dig(_))));
    assert_eq!(p.iron.counts.canopy_digs, 2);
    assert!(
        p.events
            .iter()
            .any(|e| e.what == "canopy: down onto the trunk at (1, 71, 2)")
    );
    // A layer lower than the trunk's top (race 47728565842: after the first leaf dug the leaf
    // over the trunk stood three over the feet's floor): the trunk to y 74 under a leaf at 75,
    // leaf steps up to it at (0, 73, 1) and (1, 74, 1).
    for y in 72..=74 {
        set(&mut w, (1, y, 2), BlockKind::BirchLog);
    }
    set(&mut w, (1, 75, 2), BlockKind::BirchLeaves);
    set(&mut w, (0, 73, 1), BlockKind::BirchLeaves);
    set(&mut w, (1, 74, 1), BlockKind::BirchLeaves);
    place_body(&mut w, [0.5, 73.0, 0.5]);
    let mut p = Plan::new(Aim::IronKit);
    let t = p.canopy_down(&w, 30);
    let Some(Task::Explore(walk)) = t else {
        panic!("a walk up to the trunk's top, got {t:?}");
    };
    assert_eq!(walk.target, (1, 76, 2));
    assert_eq!(p.iron.counts.canopy_trunks, 1);
    // No trunk under the crown: nothing (the climb or the explore after it decides).
    let mut w = world();
    for x in -2..=4 {
        for z in -1..=5 {
            set(&mut w, (x, 72, z), BlockKind::BirchLeaves);
        }
    }
    place_body(&mut w, [0.5, 73.0, 0.5]);
    let mut p = Plan::new(Aim::IronKit);
    assert!(p.canopy_down(&w, 10).is_none());
}

/// fx-stall (#174): race 47626280828's five badlands bots spawned in a closed cave at
/// (-19, 37, 22) with nothing held, saw no log and had no explore leg with a way, and waited until
/// no-progress ended them. Under rock the wood choice now climbs toward the open sky; on the
/// surface it does not.
#[test]
fn shut_in_under_rock_with_no_log_the_wood_choice_climbs_to_the_sky() {
    let mut w = world();
    let mut p = Plan::new(Aim::Race);
    let t = p.wood_climb(&w, 10);
    assert!(matches!(t, Some(Task::Stairs(_))), "{t:?}");
    assert!(
        p.events
            .iter()
            .any(|e| e.what.starts_with("stairs up toward the surface at")
                && e.why == plan::WOOD_CLIMB_WHY),
        "{:?}",
        p.events
            .iter()
            .map(|e| (&e.what, &e.why))
            .collect::<Vec<_>>()
    );
    // Under the open sky: nothing to climb.
    place_body(&mut w, [0.5, 64.0, 0.5]);
    let mut p = Plan::new(Aim::Race);
    assert!(p.wood_climb(&w, 20).is_none());
    // fx-idle (#174): under the sky after a relocation (rs-l03-b00 in a badlands canyon), stairs
    // up out of the pit, with their own reason.
    p.relocations = 1;
    let t = p.wood_climb(&w, 30);
    assert!(matches!(t, Some(Task::Stairs(_))), "{t:?}");
    assert!(
        p.events
            .iter()
            .any(|e| e.what.starts_with("stairs up toward the surface at")
                && e.why == plan::WOOD_PIT_WHY)
    );
    // fx-idle (#174): wood legs whose reach stays flat (race 47686128070's rs-l00-b03, 90 legs
    // at a reach of 25) give a climb held over the tasks until the feet are out.
    let mut p = Plan::new(Aim::Race);
    p.wood_flat = (plan::WOOD_FLAT_LEGS - 1, 25.0);
    assert!(p.wood_climb_flat(&w, 40).is_none(), "not yet");
    p.wood_flat.0 = plan::WOOD_FLAT_LEGS;
    let t = p.wood_climb_flat(&w, 50);
    assert!(matches!(t, Some(Task::Stairs(_))), "{t:?}");
    assert_eq!(p.wood_climb_from, Some(64));
    assert!(
        p.events
            .iter()
            .any(|e| e.what == "wood explore reach flat: climb out")
    );
    assert!(p.events.iter().any(|e| e.why == plan::WOOD_STUCK_WHY));
    // Held: the next choice climbs on, the count spent or not.
    p.wood_flat.0 = 0;
    assert!(matches!(p.wood_climb_flat(&w, 60), Some(Task::Stairs(_))));
    // Out under the sky WOOD_CLIMB_RISE over the start: done, the legs again.
    place_body(&mut w, [0.5, f64::from(64 + plan::WOOD_CLIMB_RISE), 0.5]);
    assert!(p.wood_climb_flat(&w, 70).is_none());
    assert_eq!(p.wood_climb_from, None);
    assert!(p.events.iter().any(|e| e.what == "wood climb out: done"));
}

/// fx-stall: the leaves that never took the table (the scoop, the climb before the cast, the
/// cast) take it first. Race 47626280828's rs-l06-b06 left its table placed for "stairs up toward
/// the bank" and, with 25 sticks and no table or planks, dug by hand for its last 22,980 ticks.
#[test]
fn a_table_in_reach_is_carried_before_a_leave_and_a_held_one_is_not_dug() {
    let mut w = world();
    set(&mut w, (1, 20, 0), BlockKind::CraftingTable);
    let seen = memory::Seen::check(
        "minecraft:overworld",
        (1, 20, 0),
        state(BlockKind::CraftingTable),
        [Some(0); 6],
        Some(memory::sight::Source::Walked),
    )
    .unwrap_or_else(|| panic!("seen"));
    w.memory.record(seen, 1);
    let mut p = Plan::new(Aim::Race);
    let t = p.carry_table_out(&w, "out for water", 10);
    assert!(matches!(t, Some(Task::Dig(_))), "{t:?}");
    assert!(
        p.events
            .iter()
            .any(|e| e.what == "table carried before a leave" && e.why == "out for water")
    );
    // A table held: the placed one is not the bot's only one, and nothing is dug.
    w.inventory
        .slots
        .insert(36, (data::ItemKind::CraftingTable, 1));
    let mut p = Plan::new(Aim::Race);
    assert!(p.carry_table_out(&w, "out for water", 20).is_none());
}

fn fall(w: &mut World, at_tick: u64) {
    w.hits.push(world::Hit {
        at_tick,
        damage_type: "fall".to_owned(),
        cause: None,
        direct: None,
    });
}

/// fx-stall (#196): race 47695350599's rs-l03-b09 climbed the vines up a jungle trunk, fell in
/// the dig from the climb's end, and climbed the same trunk again five times, to its death. A
/// fall within `CLIMB_FALL_TICKS` of a log walk's climb ends the task and refuses the log's area
/// for the run (a danger, which a relocation keeps); a fall with no climb before it is left to
/// the task, and a fall already answered is not answered twice.
#[test]
fn a_fall_from_a_logs_climb_refuses_its_area_for_the_run() {
    let mut w = world();
    place_body(&mut w, [0.5, 64.0, 0.5]);
    let log = (2, 72, 0);
    set(&mut w, log, BlockKind::JungleLog);
    let mut p = Plan::new(Aim::Table);
    // No climb before it: the fall is the task's own.
    p.task = Task::Dig(plan::dig::Dig::new(&w, log, 100));
    fall(&mut w, 120);
    assert!(p.climb_fall(&w, 120).is_none(), "{:#?}", p.events);
    assert!(matches!(p.task, Task::Dig(_)));
    assert!(p.iron.fall_columns.is_empty());
    // A climb toward it 200 ticks before the fall: ended, the area refused.
    p.iron.climbed_at = Some(300);
    fall(&mut w, 500);
    assert!(p.climb_fall(&w, 500).is_some());
    assert!(matches!(p.task, Task::Idle));
    assert_eq!(p.iron.counts.climb_falls, 1);
    assert_eq!(p.iron.fall_columns, vec![(log.0, log.2)]);
    // The trunk's column at any height (race 47809865200's rs-l00-b01 climbed the same jungle
    // trunk 16 over where it fell), and its neighbours on the plane; not a tree farther off.
    assert!(p.refused_now((2, 88, 0), 600));
    assert!(p.refused_now((3, 60, 1), 600));
    assert!(!p.refused_now((12, 72, 0), 600));
    assert!(
        p.events
            .iter()
            .any(|e| format!("{e:?}").contains("climb fell: log area refused for good")),
        "{:#?}",
        p.events
    );
    // The same fall seen again on the next dig is not answered twice.
    p.task = Task::Dig(plan::dig::Dig::new(&w, log, 520));
    assert!(p.climb_fall(&w, 520).is_none());
    assert_eq!(p.iron.counts.climb_falls, 1);
    // A fall past `CLIMB_FALL_TICKS` after the climb is not the climb's.
    fall(&mut w, 300 + iron::CLIMB_FALL_TICKS + 1);
    assert!(p.climb_fall(&w, 300 + iron::CLIMB_FALL_TICKS + 1).is_none());
    assert_eq!(p.iron.counts.climb_falls, 1);
}

/// fx-ready: a hold waits for health to come back, which it cannot with the food bar under
/// `eat::HEALS_FROM` and nothing edible held. Race 48173330919's rs-l00-b01 and rs-l00-b03 held
/// 24,000 ticks idle at health 4.9, food 15, a skeleton heard 11 off. No hold then (a hold in
/// hand ends), said once a low spell; with food held, or the bar at 18, the hold is kept.
#[test]
fn a_hold_that_cannot_heal_is_not_kept() {
    let hidden = || {
        let mut w = world();
        carve(&mut w, (6, 20, 3));
        carve(&mut w, (6, 21, 3));
        skeleton(&mut w, 50, [6.5, 20.0, 3.5]);
        w.player.health = Some(4.9);
        w
    };
    // Begun at food 18, then the bar falls to 15: the hold ends, said once.
    let mut w = hidden();
    w.player.food = Some(18);
    let mut p = Plan::new(Aim::IronKit);
    assert!(
        matches!(p.shot_hold(&w, 20), Some(Task::Idle)),
        "heals: holds"
    );
    w.player.food = Some(15);
    assert!(p.shot_hold(&w, 40).is_none(), "cannot heal: no hold");
    assert!(p.shot_hold(&w, 60).is_none());
    assert_eq!(p.iron.hold_from, None);
    let said: Vec<_> = p
        .events
        .iter()
        .filter(|e| e.what == "shot hold: none, health cannot come back")
        .collect();
    assert_eq!(said.len(), 1, "{:#?}", p.events);
    assert!(
        said[0].why.contains("the hold ended after 20 ticks"),
        "{:#?}",
        said
    );
    assert_eq!(p.iron.holds_unhealed, 1);
    // Food held at 15: the hold is kept (the bot eats to heal).
    let mut w = hidden();
    w.player.food = Some(15);
    w.inventory.slots.insert(36, (data::ItemKind::Bread, 3));
    let mut p = Plan::new(Aim::IronKit);
    assert!(
        matches!(p.shot_hold(&w, 20), Some(Task::Idle)),
        "food held: holds"
    );
    assert_eq!(p.iron.holds_unhealed, 0);
}
