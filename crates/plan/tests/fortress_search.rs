//! Wall G4 (docs/problems/fortress-search.md) on hand-built Nether worlds, the pure planner with
//! no ticks: the search leg walked over open ground before any tunnel, the tunnel held in the
//! fortress band through rock, and the tool reserve's stone pickaxe made from the pack before a
//! dig when the last pickaxe is gone.

use data::ItemKind;
use plan::{Aim, Plan, Task, fortress_search, reserve};
use protocol::S2c;
use protocol::slot::{Slot, Wear};
use sim::nether::{NETHER, Stage, nether_type};
use world::{Event, World};

fn table() -> std::sync::Arc<plan::make::Table> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let goals: plan::make::Goals = toml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    std::sync::Arc::new(plan::make::Table::new(&goals).unwrap())
}

fn load(stage: &Stage, at: [f64; 3]) -> World {
    let model = stage.build().unwrap();
    let mut w = World::new();
    w.step(&Event::Packet(S2c::Login {
        entity_id: 1,
        view_distance: 8,
        simulation_distance: 3,
        dimension_type: nether_type(),
        dimension: NETHER.to_owned(),
        game_type: 0,
    }));
    for ((x, z), c) in &model.columns {
        w.step(&Event::Packet(S2c::LevelChunkWithLight {
            x: *x,
            z: *z,
            column: c.column.clone(),
        }));
    }
    w.step(&Event::Packet(S2c::PlayerPosition {
        teleport_id: 1,
        x: at[0],
        y: at[1],
        z: at[2],
        yaw: 0.0,
        pitch: 0.0,
        flags: 0,
    }));
    w
}

fn give(w: &mut World, slot: i32, item: ItemKind, n: i32) {
    w.step(&Event::Packet(S2c::SetPlayerInventory {
        slot,
        item: Slot::Item {
            item: item.id(),
            count: n,
            wear: Wear {
                damage: None,
                max_damage: None,
            },
        },
    }));
}

/// A pickaxe with `uses` uses left (of a stone pickaxe's 131).
fn give_worn(w: &mut World, slot: i32, uses: i32) {
    w.step(&Event::Packet(S2c::SetPlayerInventory {
        slot,
        item: Slot::Item {
            item: ItemKind::StonePickaxe.id(),
            count: 1,
            wear: Wear {
                damage: Some(131 - uses),
                max_damage: None,
            },
        },
    }));
}

fn notes(p: &Plan) -> Vec<String> {
    p.events
        .iter()
        .map(|e| format!("{} ({})", e.what, e.why))
        .collect()
}

fn searcher() -> Plan {
    let mut p = Plan::with_table(Aim::Race, table());
    p.travel.heading = Some((1, 0));
    p
}

#[test]
fn search_rules_match_the_config() {
    let t = table();
    assert_eq!(t.fortress_search, fortress_search::SearchRules::default());
    assert_eq!(t.tool_reserve, reserve::ReserveRules::default());
}

#[test]
fn the_band_holds_the_leg_height() {
    assert_eq!(fortress_search::band_y(74, (54, 62)), 62);
    assert_eq!(fortress_search::band_y(40, (54, 62)), 54);
    assert_eq!(fortress_search::band_y(58, (54, 62)), 58);
}

/// An open cavern floor on the heading: the leg is walked (sight lines over open ground), never
/// tunnelled.
#[test]
fn open_ground_is_walked_before_any_tunnel() {
    let s = Stage::over((-8, 90), (-8, 8), 57, 70);
    let w = load(&s, [0.5, 58.0, 0.5]);
    let mut p = searcher();
    let t = p.explore_tunnel(&w, 0, "no fortress in view");
    let n = notes(&p);
    assert!(matches!(t, Some(Task::Explore(_))), "{t:?} {n:#?}");
    assert!(
        n.iter().any(|n| n.starts_with("search leg by walk toward")),
        "{n:#?}"
    );
    assert!(
        n.iter().any(|n| n.contains("y 58 in the band 54 to 62")),
        "{n:#?}"
    );
}

/// A chasm 24 wide across the heading, a lava sea at its foot: the leg is bridged over it in the
/// open (rays reach 128 there), not tunnelled round it by hand (fortress-search.md wall 3).
#[test]
fn a_chasm_on_the_leg_is_bridged_in_the_open() {
    let mut s = Stage::over((-8, 90), (-8, 8), 57, 70);
    // Across every loaded column (z -16 to 15), so no walk goes round it.
    s.air((16, 39), (32, 57), (-16, 15));
    s.lava_lake((16, 39), (-16, 15), 31, 4);
    let mut w = load(&s, [0.5, 58.0, 0.5]);
    give(&mut w, 0, ItemKind::Netherrack, 64);
    let mut p = searcher();
    let t = p.explore_tunnel(&w, 0, "no fortress in view");
    let n = notes(&p);
    assert!(matches!(t, Some(Task::Explore(_))), "{t:?} {n:#?}");
    assert!(
        n.iter()
            .any(|n| n.starts_with("search leg by far walk toward (48, 58, 0)")),
        "{n:#?}"
    );
}

/// A cavern floor at y 40, under the walk floor 48 (the lava sea's air): its open route is refused
/// and the leg goes by the tunnel, up into the band (race 47055356172: fire at y 33).
#[test]
fn a_route_under_the_walk_floor_is_refused() {
    let s = Stage::over((-8, 90), (-8, 8), 40, 70);
    let w = load(&s, [0.5, 41.0, 0.5]);
    let mut p = searcher();
    let t = p.explore_tunnel(&w, 0, "no fortress in view");
    let n = notes(&p);
    assert!(matches!(t, Some(Task::Stairs(_))), "{t:?} {n:#?}");
    assert!(
        n.iter().any(|n| n.contains("walk: dips to y 41 under 48")),
        "{n:#?}"
    );
}

/// Solid rock with the feet at y 80 (race 46818615337's tunnels ran at y 69 to 92): no walk, and
/// the tunnel's leg is aimed down into the band.
#[test]
fn rock_is_tunnelled_in_the_band() {
    let mut s = Stage::over((-8, 90), (-8, 8), 200, 100);
    s.air((-1, 1), (80, 81), (-1, 1));
    let w = load(&s, [0.5, 80.0, 0.5]);
    let mut p = searcher();
    let t = p.explore_tunnel(&w, 0, "no fortress in view");
    let n = notes(&p);
    assert!(matches!(t, Some(Task::Stairs(_))), "{t:?} {n:#?}");
    assert!(
        n.iter()
            .any(|n| n.starts_with("search tunnel leg toward (48, 62, 0)")),
        "{n:#?}"
    );
    assert!(
        n.iter().any(|n| n.starts_with("search leg: no open way")),
        "{n:#?}"
    );
}

fn pack(pickaxe: bool) -> (World, Plan) {
    let s = Stage::over((-8, 24), (-8, 8), 57, 70);
    let mut w = load(&s, [0.5, 58.0, 0.5]);
    give(&mut w, 0, ItemKind::Cobblestone, 54);
    give(&mut w, 1, ItemKind::Stick, 5);
    give(&mut w, 2, ItemKind::CraftingTable, 1);
    if pickaxe {
        give(&mut w, 3, ItemKind::StonePickaxe, 1);
    }
    (w, Plan::with_table(Aim::Race, table()))
}

/// No pickaxe, a table, cobblestone and sticks in the pack (race 46818615337's kit): a dig waits
/// while the table goes down for the craft.
#[test]
fn the_last_pickaxe_gone_one_is_made_before_a_dig() {
    let (w, mut p) = pack(false);
    let dig = Task::Dig(plan::dig::Dig::new(&w, (3, 58, 0), 0));
    let t = p.reserve_gate(&w, dig, 0);
    let n = notes(&p);
    assert!(matches!(t, Task::Place(_)), "{t:?} {n:#?}");
    assert!(
        n.iter()
            .any(|n| n.starts_with("tool reserve: no pickaxe, one made from the pack")),
        "{n:#?}"
    );
    assert!(p.reserve.picking);
}

/// A pickaxe held: the dig goes ahead, and nothing is noted.
#[test]
fn a_held_pickaxe_lets_the_dig_go() {
    let (w, mut p) = pack(true);
    let dig = Task::Dig(plan::dig::Dig::new(&w, (3, 58, 0), 0));
    let t = p.reserve_gate(&w, dig, 0);
    assert!(matches!(t, Task::Dig(_)), "{t:?}");
    assert!(notes(&p).is_empty(), "{:#?}", notes(&p));
}

/// A task that does not dig never waits for the round.
#[test]
fn a_task_that_does_not_dig_never_waits() {
    let (w, mut p) = pack(false);
    let t = p.reserve_gate(&w, Task::Idle, 0);
    assert!(matches!(t, Task::Idle), "{t:?}");
    assert!(!p.reserve.picking);
}

/// No pickaxe and no sticks, a warped stem in the open beside the search's start: it is walked
/// to or dug before any leg, for the reserve's pickaxes.
#[test]
fn a_stem_in_view_is_dug_for_pickaxes() {
    let mut s = Stage::over((-8, 90), (-8, 8), 57, 70);
    s.fill((6, 6), (58, 62), (0, 0), data::BlockKind::WarpedStem);
    let mut w = load(&s, [0.5, 58.0, 0.5]);
    give(&mut w, 0, ItemKind::Cobblestone, 54);
    give(&mut w, 1, ItemKind::CraftingTable, 1);
    let mut p = searcher();
    let t = p.explore_tunnel(&w, 0, "no fortress in view");
    let n = notes(&p);
    assert!(
        matches!(t, Some(Task::Explore(_)) | Some(Task::Dig(_))),
        "{t:?} {n:#?}"
    );
    assert!(n.iter().any(|n| n.starts_with("search: wood")), "{n:#?}");
    assert!(
        !n.iter().any(|n| n.starts_with("search tunnel leg toward")),
        "{n:#?}"
    );
}

/// Sticks for a pickaxe held: no wood walk, the leg goes on.
#[test]
fn wood_held_needs_no_walk() {
    let mut s = Stage::over((-8, 90), (-8, 8), 57, 70);
    s.fill((6, 6), (58, 62), (0, 0), data::BlockKind::WarpedStem);
    let mut w = load(&s, [0.5, 58.0, 0.5]);
    give(&mut w, 0, ItemKind::Stick, 4);
    let mut p = searcher();
    let _ = p.explore_tunnel(&w, 0, "no fortress in view");
    let n = notes(&p);
    assert!(!n.iter().any(|n| n.starts_with("search: wood")), "{n:#?}");
}

/// In rock in the band, the tunnel's route never climbs over it (race 46923331619's routes rose
/// to y 75 and ended at 67, over the bricks at 58).
#[test]
fn the_tunnel_stays_under_the_band_top() {
    let mut s = Stage::over((-8, 90), (-8, 8), 200, 100);
    s.air((-1, 1), (60, 61), (-1, 1));
    let w = load(&s, [0.5, 60.0, 0.5]);
    let mut p = searcher();
    let t = p.explore_tunnel(&w, 0, "no fortress in view");
    let Some(Task::Stairs(st)) = t else {
        panic!("{t:?} {:#?}", notes(&p));
    };
    let top = st.route.iter().map(|c| c.1).max().unwrap_or(0);
    assert!(top <= 62, "route up to y {top}: {:#?}", notes(&p));
}

/// The breach takes the highest brick seen, the nearest of those on a tie (fortress-search.md
/// wall 5: a pillar is climbed into the fortress above it).
#[test]
fn the_breach_takes_the_highest_brick_then_the_nearest() {
    use plan::fortress_breach::breach_brick;
    assert_eq!(breach_brick(&[]), None);
    let bricks = [(0, 43, 0), (1, 45, 0), (9, 45, 9), (2, 44, 0)];
    assert_eq!(breach_brick(&bricks), Some((1, 45, 0)));
}

/// The explore legs' progress invariant (fortress-search.md wall 6): failures with the feet near
/// where the run began are counted; a failure farther off begins a new run; a walked leg ends it.
#[test]
fn explore_legs_that_stop_getting_farther_are_counted() {
    use plan::explore_stuck::{STUCK_LEGS, Stuck};
    let mut s = Stuck::default();
    for i in 0..STUCK_LEGS {
        assert!(!s.is_stuck(), "after {i}");
        s.failed([0.5, 60.0, 0.5 + f64::from(i)]);
    }
    assert!(s.is_stuck());
    s.failed([30.5, 60.0, 0.5]);
    assert_eq!(s.legs, 1);
    assert!(!s.is_stuck());
    s.walked();
    assert_eq!((s.from, s.legs), (None, 0));
}

/// Race 47126571691: a pocket in rock beside the fortress, every explore leg failing from it.
/// Stuck, the search tunnel is cut instead of another walk; not stuck, nothing changes.
#[test]
fn stuck_explore_legs_take_the_search_tunnel() {
    let mut s = Stage::over((-8, 90), (-8, 8), 200, 100);
    s.air((-1, 1), (60, 61), (-1, 1));
    let w = load(&s, [0.5, 60.0, 0.5]);
    let mut p = searcher();
    assert!(p.unstick_explore(&w, 0, "test").is_none());
    for _ in 0..plan::explore_stuck::STUCK_LEGS {
        p.explore_leg_failed(&w);
    }
    let t = p.unstick_explore(&w, 0, "test");
    let n = notes(&p);
    assert!(matches!(t, Some(Task::Stairs(_))), "{t:?} {n:#?}");
    assert!(
        n.iter()
            .any(|n| n.starts_with("explore legs stuck: the search tunnel instead")),
        "{n:#?}"
    );
    assert_eq!(p.travel.stuck.switched, 1);
    assert!(!p.travel.stuck.is_stuck());
}

/// Fortress-search.md wall 7: a brick deck along x at y 56, every brick seen, the feet on it at
/// x 0. The corridor walk goes to a brick more than 8 off (the feet count as stood near), not to
/// the brick beside the feet (race 47065124190 b03 crept a brick at a time at 13,700).
#[test]
fn the_corridor_walk_strides_past_the_bricks_at_the_feet() {
    let mut s = Stage::over((-8, 90), (-8, 8), 57, 70);
    s.bricks((-8, 40), (56, 56), (-1, 1));
    let mut w = load(&s, [0.5, 57.0, 0.5]);
    for x in -8..=40 {
        for z in -1..=1 {
            let seen = memory::Seen::check(
                NETHER,
                (x, 56, z),
                data::BlockKind::NetherBricks
                    .info()
                    .map_or(0, |i| i.default_state),
                [Some(0); 6],
                Some(memory::sight::Source::Walked),
            )
            .unwrap_or_else(|| panic!("seen"));
            w.memory.record(seen, 1);
        }
    }
    let mut p = searcher();
    let t = p.spawner_task(&w, 0);
    let n = notes(&p);
    let walk = n
        .iter()
        .find(|n| n.starts_with("walk the fortress to "))
        .unwrap_or_else(|| panic!("{t:?} {n:#?}"));
    let x: i32 = walk
        .trim_start_matches("walk the fortress to (")
        .split(',')
        .next()
        .and_then(|x| x.trim().parse().ok())
        .unwrap_or_else(|| panic!("{walk}"));
    assert!(x.abs() >= 8, "{walk}");
}

/// Fortress-search.md wall 23: a pillar of bricks 14 off (x 12, z 6, y 57 to 69, its top under
/// the roof), a roof's rail 12 off (x 12, y 57, bricks at z -6, -4, -2 between fences), and a deck
/// floor farther (x 20 to 40 at y 56, three wide, open over it), all seen. For its first
/// `CORRIDOR_FLOOR_WALKS` walks the search takes the nearest brick; past them, it goes to the deck's floor, not the nearer pillar or rail (the far-stronghold bots walked the pillars
/// under the deck 40,000 ticks, the spawners 100 blocks along it; sent to a rail's brick, a bot
/// stood on it to the cap).
#[test]
fn a_long_search_takes_a_floor_before_a_nearer_pillar() {
    let mut s = Stage::over((-8, 48), (-8, 12), 56, 70);
    s.bricks((20, 40), (56, 56), (-1, 1));
    s.bricks((12, 12), (57, 69), (6, 6));
    for z in [-6, -4, -2] {
        s.set((12, 57, z), data::BlockKind::NetherBricks);
    }
    for z in [-5, -3] {
        s.set((12, 57, z), data::BlockKind::NetherBrickFence);
    }
    let mut w = load(&s, [0.5, 57.0, 0.5]);
    let state = data::BlockKind::NetherBricks
        .info()
        .map_or(0, |i| i.default_state);
    let mut see = |c: (i32, i32, i32)| {
        let seen = memory::Seen::check(
            NETHER,
            c,
            state,
            [Some(0); 6],
            Some(memory::sight::Source::Walked),
        )
        .unwrap_or_else(|| panic!("seen"));
        w.memory.record(seen, 1);
    };
    for x in 20..=40 {
        for z in -1..=1 {
            see((x, 56, z));
        }
    }
    for y in 57..=69 {
        see((12, y, 6));
    }
    for z in [-6, -4, -2] {
        see((12, 57, z));
    }
    assert!(plan::fortress_floor(&w, (20, 56, 0)));
    assert!(!plan::fortress_floor(&w, (12, 60, 6)));
    assert!(!plan::fortress_floor(&w, (12, 69, 6)));
    assert!(!plan::fortress_floor(&w, (12, 57, -4)));
    let walk_of = |p: &Plan, t: &Task| {
        notes(p)
            .into_iter()
            .find(|n| n.starts_with("walk the fortress to "))
            .unwrap_or_else(|| panic!("{t:?} {:#?}", notes(p)))
    };
    // A fresh search: the nearest brick, the old way.
    let mut fresh = searcher();
    let t = fresh.spawner_task(&w, 0);
    let walk = walk_of(&fresh, &t);
    assert!(
        walk.ends_with("(no spawner seen; a brick not yet stood near)"),
        "{walk}"
    );
    assert!(!walk.contains(", 56, "), "{walk}");
    assert!(!fresh.travel.floors_first);
    // A long one: the floors first, noted once.
    let mut p = searcher();
    p.travel.corridor_walks = plan::CORRIDOR_FLOOR_WALKS;
    let t = p.spawner_task(&w, 0);
    assert!(
        notes(&p)
            .iter()
            .any(|n| n.starts_with("fortress search: the floors first")),
        "{:#?}",
        notes(&p)
    );
    let walk = walk_of(&p, &t);
    assert!(
        walk.ends_with("(no spawner seen; a floor brick not yet stood near)"),
        "{walk}"
    );
    assert!(walk.contains(", 56, "), "{walk}");
}

/// Fortress-search.md wall 9: `explore_walk`'s leg holds the heading's quarter. In a cavern,
/// the heading 0 (+z): the leg is `Goal::Ahead` along +z, 44 gained, its target 48 on, never an
/// `Afar` leg that may end back where the last one began (race 46226837408 lane 1 paced so for
/// 9,000 ticks).
#[test]
fn explore_legs_hold_a_quarter() {
    let s = Stage::over((-8, 90), (-8, 8), 57, 70);
    let w = load(&s, [0.5, 58.0, 0.5]);
    let mut p = searcher();
    p.heading = 0.0;
    let t = p.explore_ahead(&w, 0, "test");
    let n = notes(&p);
    let Some(Task::Explore(walk)) = t else {
        panic!("{t:?} {n:#?}");
    };
    assert!(
        matches!(
            walk.goal,
            plan::path::Goal::Ahead {
                dir: (0, 1),
                gain: 44,
                ..
            }
        ),
        "{:?} {n:#?}",
        walk.goal
    );
    assert_eq!(walk.target, (0, 58, 48), "{n:#?}");
    assert_eq!(p.travel.ahead_legs, 1);
    assert!(
        n.iter()
            .any(|n| n.contains("ahead on the quarter (0, 1), 48 blocks")),
        "{n:#?}"
    );
}

/// Wall 12: at the danger line under rock no leg ahead is walked into ground not yet seen (race
/// 47192183444 b11 died so at 3.9 health); over the line the same cavern gets its leg.
#[test]
fn no_leg_ahead_under_rock_at_the_danger_line() {
    let s = Stage::over((-8, 90), (-8, 8), 57, 70);
    let mut w = load(&s, [0.5, 58.0, 0.5]);
    let health = |w: &mut World, health: f32| {
        w.step(&Event::Packet(S2c::SetHealth {
            health,
            food: 11,
            saturation: 0.0,
        }));
    };
    health(&mut w, 3.9);
    let mut p = searcher();
    p.heading = 0.0;
    let t = p.explore_ahead(&w, 0, "test");
    let n = notes(&p);
    assert!(t.is_none(), "{t:?} {n:#?}");
    assert_eq!(p.travel.ahead_legs, 0);
    assert!(
        n.iter()
            .any(|n| n.contains("no leg ahead under rock at the danger line")),
        "{n:#?}"
    );
    health(&mut w, 15.0);
    let t = p.explore_ahead(&w, 20, "test");
    assert!(matches!(t, Some(Task::Explore(_))), "{t:?}");
    assert_eq!(p.travel.ahead_legs, 1);
}

/// Wall 13: a furnace whose batch missed its cook time (`Slow`) is someone else's to work, and is
/// refused as one that would not open is, so the next smelt finds another or places its own;
/// `Occupied` leaves it (the bot's own leftovers are collected there). Race 47219188134 ended 9
/// of 14 bots no-progress smelting at one furnace, 680 `Slow` failures there.
#[test]
fn a_slow_furnace_is_refused() {
    let mut s = Stage::over((-8, 90), (-8, 8), 57, 70);
    s.set((2, 58, 0), data::BlockKind::Furnace);
    let w = load(&s, [0.5, 58.0, 0.5]);
    let mut p = searcher();
    let furnace = (2, 58, 0);
    assert_eq!(p.near_block(&w, data::BlockKind::Furnace, 0), Some(furnace));
    p.furnace_failed(plan::smelt::SmeltFailure::Occupied, furnace, 5);
    assert_eq!(p.near_block(&w, data::BlockKind::Furnace, 6), Some(furnace));
    assert_eq!(p.travel.slow_furnaces, 0);
    p.furnace_failed(plan::smelt::SmeltFailure::Slow, furnace, 10);
    let n = notes(&p);
    assert_eq!(
        p.near_block(&w, data::BlockKind::Furnace, 20),
        None,
        "{n:#?}"
    );
    assert_eq!(p.travel.slow_furnaces, 1);
    assert!(
        n.iter().any(|n| n.starts_with("furnace refused: slow")),
        "{n:#?}"
    );
    // Refused a while, as a target that failed is (`FAILURE_MEMORY_TICKS`).
    let back = 10 + plan::FAILURE_MEMORY_TICKS;
    assert_eq!(
        p.near_block(&w, data::BlockKind::Furnace, back),
        Some(furnace)
    );
}

/// Wall 15: at the spawner, healthy, with no walk to any cell of its deck (the bot on a pillar
/// eight over it), the spawner task digs to the deck instead of idling. Race 47246527650 l00-b00
/// stood over the blazes at full health and idled 5,600 ticks with no note.
#[test]
fn no_walk_to_the_deck_digs_to_it() {
    let mut s = Stage::over((-8, 90), (-8, 8), 57, 70);
    s.set((3, 58, 0), data::BlockKind::Spawner);
    s.fill((0, 0), (58, 65), (0, 0), data::BlockKind::NetherBricks);
    let mut w = load(&s, [0.5, 66.0, 0.5]);
    w.step(&Event::Packet(S2c::SetHealth {
        health: 20.0,
        food: 20,
        saturation: 5.0,
    }));
    let mut p = searcher();
    let t = p.spawner_task(&w, 0);
    let n = notes(&p);
    assert!(matches!(t, Task::Stairs(_)), "{t:?} {n:#?}");
    assert_eq!(p.travel.deck_digs, 1);
    assert!(
        n.iter()
            .any(|n| n.starts_with("fight post: dig to the deck")),
        "{n:#?}"
    );
}

/// gen-g4 wall 16: the dig to the deck never takes a heading through the spawner (the pillar test
/// of nether_walls dug the spawner away with six-block stairs and breached into the lava sea).
#[test]
fn the_dig_to_the_deck_keeps_off_the_spawner_s_line() {
    use plan::defend::dig_line_clear;
    let sp = (3, 58, 0);
    // Along x, the spawner ahead on the feet's row: refused at any height.
    assert!(!dig_line_clear((0, 66, 0), (1, 58, 0), sp));
    assert!(!dig_line_clear((0, 58, 0), (5, 58, 0), sp));
    // Along x, behind the feet or off the row: clear.
    assert!(dig_line_clear((6, 58, 0), (7, 58, 0), sp));
    assert!(dig_line_clear((0, 66, 1), (1, 58, 1), sp));
    // Along z, off the spawner's column: clear; on it and ahead: refused.
    assert!(dig_line_clear((0, 66, 0), (1, 58, 2), sp));
    assert!(!dig_line_clear((3, 58, -4), (3, 58, -2), sp));
}

/// gen-g4 wall 20 (typecraft race 47368447219): a causeway over the lava sea stops short of a
/// fortress's brick foundation. Off rock with the fortress over the head, the breach bridges to
/// the foundation's face, and from beside a brick level with the feet cuts stairs up into it.
fn foundation(at: [f64; 3], stand: bool) -> (World, Plan) {
    let mut s = Stage::over((-8, 8), (-8, 16), 27, 80);
    s.lava_lake((-8, 8), (-8, 16), 30, 3);
    s.fill((0, 0), (31, 31), (-8, 1), data::BlockKind::Netherrack);
    if stand {
        s.fill((0, 0), (31, 31), (2, 3), data::BlockKind::Netherrack);
    }
    s.fill((-3, 3), (28, 60), (4, 8), data::BlockKind::NetherBricks);
    let mut w = load(&s, at);
    for _ in 0..64 {
        w.look_round();
    }
    give(&mut w, 36, ItemKind::Netherrack, 64);
    give(&mut w, 37, ItemKind::StonePickaxe, 1);
    (w, searcher())
}

#[test]
fn off_rock_the_breach_bridges_to_the_foundation_s_face() {
    let (w, mut p) = foundation([0.5, 32.0, 0.5], false);
    let feet = (0, 32, 0);
    let bricks = world::stage::bricks_near(&w, plan::fortress_breach::BREACH_CHUNKS);
    assert!(!bricks.is_empty());
    let stands = plan::fortress_breach::face_stands(&w, &bricks, feet);
    assert_eq!(stands.first().map(|s| s.2), Some(3), "{stands:?}");
    let t = p.breach_face(&w, &bricks, 0);
    let n = notes(&p);
    assert!(matches!(t, Some(Task::Explore(_))), "{t:?} {n:#?}");
    assert_eq!(p.travel.face_walks, 1);
    assert!(
        n.iter()
            .any(|n| n.starts_with("fortress breach: bridge to the pillar's face at")),
        "{n:#?}"
    );
}

#[test]
fn beside_the_face_the_breach_cuts_stairs_up_into_it() {
    let (w, mut p) = foundation([0.5, 32.0, 3.5], true);
    let bricks = world::stage::bricks_near(&w, plan::fortress_breach::BREACH_CHUNKS);
    let t = p.breach_face(&w, &bricks, 0);
    let n = notes(&p);
    assert!(matches!(t, Some(Task::Stairs(_))), "{t:?} {n:#?}");
    assert_eq!(p.travel.face_climbs, 1);
    assert!(
        n.iter()
            .any(|n| n.starts_with("fortress breach: stairs up into the pillar from (0, 32, 3)")),
        "{n:#?}"
    );
}

/// fx-nether, fortress-search.md wall 21 (races 47726290416 and 47732269469): a bot resumed at a
/// fortress with every main slot full (netherrack) and the iron and wood of one shield. The
/// shield's crafts would fail StaleWindow with no slot for a result, and a stack dropped is picked
/// up again where the bot stands: the shield is given up, no craft begun, none of its makings dropped.
#[test]
fn a_full_pack_gives_up_the_shield() {
    let s = Stage::over((-8, 8), (-8, 8), 59, 70);
    let mut w = load(&s, [0.5, 60.0, 0.5]);
    for slot in 9..=44 {
        w.inventory.slots.insert(slot, (ItemKind::Netherrack, 64));
    }
    w.inventory.slots.insert(9, (ItemKind::RawIron, 1));
    w.inventory.slots.insert(10, (ItemKind::OakLog, 3));
    w.inventory.slots.insert(11, (ItemKind::CraftingTable, 1));
    w.inventory.slots.insert(12, (ItemKind::Furnace, 1));
    w.inventory.slots.insert(13, (ItemKind::Coal, 4));
    w.inventory.slots.insert(36, (ItemKind::StonePickaxe, 1));
    w.held = 0;
    let mut p = Plan::with_table(Aim::Race, table());
    let mut acts = Vec::new();
    for t in 100..140 {
        w.ticks = t;
        p.step(&w);
        acts.extend(p.take_acts());
    }
    let n = notes(&p);
    assert!(
        n.iter()
            .any(|n| n.starts_with("shield given up: no main slot free")),
        "{n:#?}"
    );
    assert_eq!(p.travel.shield_full, 1, "{n:#?}");
    assert!(
        !n.iter().any(|n| n.starts_with("make a shield here")),
        "{n:#?}"
    );
    // Since wall 22 the keep rule drops netherrack on the way out (slot 14 on); the shield's
    // makings (slots 9 to 13) are never dropped.
    assert!(
        !acts.iter().any(|a| matches!(
            a,
            world::Act::Click { mode: 4, slot, .. } if (9..=13).contains(slot)
        )),
        "{acts:?}"
    );
}

/// fx-nether, fortress-search.md wall 22 (the far-stronghold fortress snapshot, race 47668462141
/// lane 3): in the Nether on the way out, a pack full of netherrack drops it to its keep of 128,
/// so the tool reserve has a slot for a stone pickaxe. Before the `nether_out` context no row
/// named netherrack there, and every bot dug 35,000 ticks with no pickaxe at 0 free slots.
#[test]
fn on_the_way_out_a_pack_full_of_netherrack_drops_it() {
    let s = Stage::over((-8, 8), (-8, 8), 59, 70);
    let mut w = load(&s, [0.5, 60.0, 0.5]);
    for slot in 9..=44 {
        w.inventory.slots.insert(slot, (ItemKind::Netherrack, 64));
    }
    w.inventory.slots.insert(9, (ItemKind::Cobblestone, 62));
    w.inventory.slots.insert(10, (ItemKind::Stick, 2));
    w.inventory.slots.insert(36, (ItemKind::IronSword, 1));
    let mut p = Plan::with_table(Aim::Race, table());
    for t in 100..200 {
        w.ticks = t;
        p.step(&w);
        let _ = p.take_acts();
    }
    let n = notes(&p);
    assert!(
        n.iter()
            .any(|n| n.starts_with("drop Netherrack from slot") && n.contains("nether_out")),
        "{n:#?}"
    );
    assert!(
        !n.iter().any(|n| n.starts_with("drop Cobblestone")),
        "{n:#?}"
    );
}

/// fx-ready (#218): in rock with no open way, the one pickaxe held and no makings of another is
/// kept: no search tunnel (the search walks instead), said once. Race 48222665856's rs-l00-b03
/// broke its last pickaxes on search tunnels with no stick or plank held and had none to tunnel
/// home from the spawner. A spare pickaxe, or the makings of one (a table, sticks, stone), lets
/// the tunnel go, and so do uses above `LAST_PICK_KEEP` (#270).
#[test]
fn the_last_pickaxe_is_kept_from_a_search_tunnel() {
    for kit in ["last", "fresh", "spare", "makings"] {
        let mut s = Stage::over((-8, 90), (-8, 8), 200, 100);
        s.air((-1, 1), (80, 81), (-1, 1));
        let mut w = load(&s, [0.5, 80.0, 0.5]);
        // #270 (race 48371961254): a last pickaxe with plenty of uses (101 there) still tunnels.
        let uses = if kit == "fresh" {
            101
        } else {
            plan::reserve::LAST_PICK_KEEP
        };
        give_worn(&mut w, 36, uses);
        match kit {
            "spare" => give(&mut w, 37, ItemKind::StonePickaxe, 1),
            "makings" => {
                give(&mut w, 37, ItemKind::Stick, 2);
                give(&mut w, 38, ItemKind::CraftingTable, 1);
                give(&mut w, 39, ItemKind::Cobblestone, 3);
            }
            _ => {}
        }
        let mut p = searcher();
        let t = p.explore_tunnel(&w, 0, "no fortress in view");
        let _ = p.explore_tunnel(&w, 20, "no fortress in view");
        let n = notes(&p);
        let kept = n
            .iter()
            .filter(|n| n.starts_with("tool reserve: the last pickaxe kept"))
            .count();
        if kit == "last" {
            assert!(t.is_none(), "{kit}: {t:?} {n:#?}");
            assert_eq!(kept, 1, "{kit}: {n:#?}");
            assert_eq!(p.reserve.last_kept, 2);
        } else {
            assert!(matches!(t, Some(Task::Stairs(_))), "{kit}: {t:?} {n:#?}");
            assert_eq!(kept, 0, "{kit}: {n:#?}");
        }
    }
}

/// Fortress-search.md wall 38 (race 50770915883 b12, probe 50784825448): a deck at y 56 with the
/// feet on it, and beside it a platform two bricks high (x 4 to 8, its floor at y 58, a step up
/// to it at x 3), all seen and all within 8 of the feet. As before the platform is "stood near"
/// from the deck and no walk goes to it; asked, its floor is walked onto.
#[test]
fn a_raised_floor_is_stood_on_only_when_asked() {
    use plan::{RAISED_MAX, raised, stood_near};
    assert!(
        raised(85, 84.0),
        "b12: the platform's floor over feet at y 84"
    );
    assert!(!raised(84, 84.0), "a block at the feet shows its top");
    assert!(!raised(83, 84.0), "the deck under the feet");
    assert!(!raised(84 + RAISED_MAX + 1, 84.0), "a roof stays as it was");
    let mark = [229.6, 84.0, -104.5];
    assert!(
        stood_near((230, 85, -109), mark, || true, false),
        "as before"
    );
    assert!(!stood_near((230, 85, -109), mark, || true, true));
    assert!(
        stood_near((230, 85, -109), mark, || false, true),
        "no floor: as before"
    );
    assert!(
        stood_near((230, 85, -109), [230.5, 86.0, -108.5], || true, true),
        "stood on"
    );
    assert!(!stood_near((230, 85, -129), mark, || true, false), "far");

    let mut s = Stage::over((-8, 24), (-8, 8), 56, 70);
    s.bricks((-8, 3), (56, 56), (-2, 2));
    s.bricks((4, 8), (56, 58), (-2, 2));
    s.set((3, 57, 0), data::BlockKind::NetherBricks);
    let mut w = load(&s, [0.5, 57.0, 0.5]);
    let state = data::BlockKind::NetherBricks
        .info()
        .map_or(0, |i| i.default_state);
    let mut see = |c: (i32, i32, i32)| {
        let seen = memory::Seen::check(
            NETHER,
            c,
            state,
            [Some(0); 6],
            Some(memory::sight::Source::Walked),
        )
        .unwrap_or_else(|| panic!("seen"));
        w.memory.record(seen, 1);
    };
    for x in -8..=3 {
        for z in -2..=2 {
            see((x, 56, z));
        }
    }
    for x in 4..=8 {
        for z in -2..=2 {
            see((x, 58, z));
        }
    }
    see((3, 57, 0));
    assert!(plan::fortress_floor(&w, (5, 58, 0)));
    let onto = |n: &[String]| {
        n.iter()
            .any(|n| n.starts_with("walk the fortress to (") && n.contains(", 58, "))
    };
    // As before: every brick is within 8 of the feet, none is walked to.
    let mut off = searcher();
    let _ = off.spawner_task(&w, 0);
    assert!(!onto(&notes(&off)), "{:#?}", notes(&off));
    // Asked: the platform's floor is walked onto.
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let mut goals: plan::make::Goals =
        toml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    assert!(!goals.survival.fortress_raised_floors, "ships off");
    goals.survival.fortress_raised_floors = true;
    let mut on = Plan::with_table(
        Aim::Race,
        std::sync::Arc::new(plan::make::Table::new(&goals).unwrap()),
    );
    on.travel.heading = Some((1, 0));
    let t = on.spawner_task(&w, 0);
    let n = notes(&on);
    assert!(onto(&n), "{t:?} {n:#?}");
    assert!(
        n.iter()
            .any(|n| n.ends_with("(no spawner seen; a raised floor not yet stood on)")),
        "{n:#?}"
    );
}
