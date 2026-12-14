//! fx-ready (#167, docs/problems/ready-wood.md): the lava hunt goes down with the makings of its
//! pickaxes. Race 47668462141 lane 2's bots began the hunt's own stairs with one worn stone
//! pickaxe, sticks and no table (or a table and one stick), broke it on the way down and dug
//! deepslate by hand to the cap.
//!
//! On a hand-built world: stone to y 63, air from y 64, chunks -4 to 4; an oak log stands on the
//! stone at L (6, 64, 0), seen from the feet at (0.5, 64, 0.5). No lava anywhere, so no site.

use std::sync::Arc;

use data::{BlockKind, ItemKind};
use protocol::S2c;
use protocol::chunk::{Column, Paletted, Section};
use world::{Event, World};

const L: (i32, i32, i32) = (6, 64, 0);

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

fn world(log: bool) -> World {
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
    if log {
        w.step(&Event::Packet(S2c::BlockUpdate {
            pos: L,
            state: state(BlockKind::OakLog),
        }));
    }
    let pos = [0.5, 64.0, 0.5];
    w.body = Some(physics::Body {
        pos,
        on_ground: true,
        ..physics::Body::default()
    });
    w.player.pos = Some(pos);
    w.player.health = Some(20.0);
    w.player.food = Some(20);
    w.look_round();
    // The portal kit, a stone pickaxe with 40 uses left, nine sticks, a plank, stone: b00 of race
    // 47668462141 lane 2 as its hunt began (no table).
    w.inventory.slots.insert(36, (ItemKind::StonePickaxe, 1));
    w.inventory.wear.insert(
        36,
        protocol::slot::Wear {
            damage: Some(91),
            max_damage: Some(131),
        },
    );
    w.inventory.slots.insert(37, (ItemKind::WaterBucket, 1));
    w.inventory.slots.insert(38, (ItemKind::Bucket, 1));
    w.inventory.slots.insert(39, (ItemKind::FlintAndSteel, 1));
    w.inventory.slots.insert(40, (ItemKind::Cobblestone, 32));
    w.inventory.slots.insert(9, (ItemKind::Stick, 9));
    w.inventory.slots.insert(10, (ItemKind::OakPlanks, 1));
    w.held = 0;
    w
}

fn planner() -> plan::Plan {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let goals: plan::make::Goals = toml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let table = Arc::new(plan::make::Table::new(&goals).unwrap());
    plan::Plan::with_table(plan::Aim::Portal, table)
}

fn notes(p: &plan::Plan) -> Vec<String> {
    p.events_since(0)
        .iter()
        .map(|e| format!("{}: {} ({})", e.tick, e.what, e.why))
        .collect()
}

/// The budget the hunt counts: the worn pickaxe's 40 uses alone, since nine sticks and a plank
/// make no table (four planks) to keep back; with a table held, the nine sticks' four pickaxes
/// (a lone plank makes no sticks: ready-wood.md wall 8).
#[test]
fn the_budget_keeps_a_table_back() {
    let mut w = world(false);
    assert_eq!(plan::hunt_wood::hunt_dig_budget(&w), 40);
    w.inventory.slots.insert(11, (ItemKind::CraftingTable, 1));
    assert_eq!(plan::hunt_wood::hunt_dig_budget(&w), 40 + 4 * 131);
}

/// The fix: short of the hunt's digs with a log in sight, the planner walks to it before any
/// stairs down, and says so.
#[test]
fn short_of_digs_the_hunt_walks_to_wood_first() {
    let w = world(true);
    let mut p = planner();
    let _ = p.step(&w);
    let _ = p.step(&w);
    let all = notes(&p);
    assert!(
        all.iter()
            .any(|n| n.contains(&format!("lava hunt: wood walk to {L:?}"))),
        "{all:#?}"
    );
    assert!(
        !all.iter().any(|n| n.contains("own stairs down")),
        "{all:#?}"
    );
}

/// With the digs held (an iron pickaxe, a table and sticks), the hunt goes down as before, the
/// log left standing.
#[test]
fn with_the_digs_held_the_hunt_goes_down() {
    let mut w = world(true);
    w.inventory.slots.insert(41, (ItemKind::IronPickaxe, 1));
    w.inventory.slots.insert(11, (ItemKind::CraftingTable, 1));
    let mut p = planner();
    let _ = p.step(&w);
    let _ = p.step(&w);
    let all = notes(&p);
    assert!(
        !all.iter().any(|n| n.contains("lava hunt: wood")),
        "{all:#?}"
    );
}

/// With no log in sight, nothing changes: the hunt goes down and no wood note is written.
#[test]
fn with_no_wood_in_sight_the_hunt_goes_down() {
    let w = world(false);
    let mut p = planner();
    let _ = p.step(&w);
    let _ = p.step(&w);
    let all = notes(&p);
    assert!(
        !all.iter().any(|n| n.contains("lava hunt: wood")),
        "{all:#?}"
    );
}

/// A table left placed (the bow kit's, race 47726293155's rs-l01-b02) is taken back before any
/// log: with none held, the planner walks to the remembered table at T first.
#[test]
fn a_table_left_placed_is_taken_back_first() {
    const T: (i32, i32, i32) = (-5, 64, 0);
    let mut w = world(true);
    w.step(&Event::Packet(S2c::BlockUpdate {
        pos: T,
        state: state(BlockKind::CraftingTable),
    }));
    w.look_round();
    let mut p = planner();
    let _ = p.step(&w);
    let _ = p.step(&w);
    let all = notes(&p);
    assert!(
        all.iter()
            .any(|n| n.contains(&format!("lava hunt: table walk to {T:?}"))),
        "{all:#?}"
    );
    assert!(
        !all.iter().any(|n| n.contains("lava hunt: wood walk")),
        "{all:#?}"
    );
}

/// The kit with no pickaxe and the makings of none: one stick, stone, no plank or log (race
/// 47819125662's rs-l02-b09 at the lava sea, its last stone pickaxe broken in the hunt's tunnel).
fn dry(w: &mut World) {
    w.inventory.slots.remove(&36);
    w.inventory.wear.remove(&36);
    w.inventory.slots.insert(9, (ItemKind::Stick, 1));
    w.inventory.slots.remove(&10);
}

/// The fix (docs/problems/ready-wood.md wall 2): dry under the sky with a log in sight, the hunt
/// says so and goes for the wood, never down its own stairs by hand.
#[test]
fn a_dry_hunt_goes_for_wood_not_down() {
    let mut w = world(true);
    dry(&mut w);
    let mut p = planner();
    let _ = p.step(&w);
    let _ = p.step(&w);
    let all = notes(&p);
    assert!(
        all.iter().any(|n| n.contains("lava hunt: dry (")),
        "{all:#?}"
    );
    assert!(
        !all.iter()
            .any(|n| n.contains("own stairs down") || n.contains("tunnel")),
        "{all:#?}"
    );
    assert_eq!(p.reserve.hunt_dry_count, 1);
}

/// Dry under rock at the end of a corridor the hunt cut (feet (0, 40, 0), air to (0, 40, 12)),
/// with its own stairs begun at the corridor's far end: a walk back there, noted, no dig.
#[test]
fn a_dry_hunt_under_rock_walks_back_up_its_own_stairs() {
    const TOP: (i32, i32, i32) = (0, 40, 12);
    let mut w = world(false);
    dry(&mut w);
    for z in 0..=12 {
        for y in 40..=41 {
            w.step(&Event::Packet(S2c::BlockUpdate {
                pos: (0, y, z),
                state: state(BlockKind::Air),
            }));
        }
    }
    let pos = [0.5, 40.0, 0.5];
    w.body = Some(physics::Body {
        pos,
        on_ground: true,
        ..physics::Body::default()
    });
    w.player.pos = Some(pos);
    w.look_round();
    let mut p = planner();
    p.reserve.own_top = Some(TOP);
    let _ = p.step(&w);
    let _ = p.step(&w);
    let all = notes(&p);
    assert!(
        all.iter().any(|n| n.contains(&format!(
            "lava hunt: dry: back up the own stairs to {TOP:?}"
        ))),
        "{all:#?}"
    );
    assert!(
        !all.iter()
            .any(|n| n.contains("own stairs down") || n.contains("tunnel")),
        "{all:#?}"
    );
}

/// With a pickaxe held the hunt is never dry.
#[test]
fn with_a_pickaxe_the_hunt_is_not_dry() {
    let w = world(false);
    let mut p = planner();
    let _ = p.step(&w);
    let _ = p.step(&w);
    let all = notes(&p);
    assert!(
        !all.iter().any(|n| n.contains("lava hunt: dry")),
        "{all:#?}"
    );
}

/// The world with the feet in a pocket under rock at (0, 40, 0), no sticks or planks: the worn
/// stone pickaxe's 40 uses are all the digs held.
fn pocket() -> World {
    let mut w = world(false);
    w.inventory.slots.remove(&9);
    w.inventory.slots.remove(&10);
    for y in 40..=41 {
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
    w.look_round();
    w
}

/// The climb reserve (ready-wood.md wall 3): 40 uses at y 40 are fewer than the 72 a climb to
/// y 64 costs, and no pickaxe is makeable: the hunt's dig is held and the wood choice taken,
/// noted, while the pickaxe still cuts the way up.
#[test]
fn short_of_the_climb_the_bot_climbs_out_for_wood() {
    let w = pocket();
    let mut p = planner();
    let _ = p.step(&w);
    let _ = p.step(&w);
    let all = notes(&p);
    assert!(
        all.iter()
            .any(|n| n.contains("tool reserve: climb out for wood (40 pickaxe uses left")),
        "{all:#?}"
    );
    // The hunt notes its own stairs as it chooses them; the gate then takes the climb instead.
    let held = all
        .iter()
        .position(|n| n.contains("tool reserve: climb out for wood"));
    let up = all
        .iter()
        .position(|n| n.contains("stairs up toward the surface"));
    assert!(held.zip(up).is_some_and(|(h, u)| u > h), "{all:#?}");
    assert_eq!(p.reserve.climbs, 1);
}

/// With the uses for the climb (an iron pickaxe's 250 more) the reserve holds nothing back.
#[test]
fn with_the_uses_for_the_climb_nothing_is_held() {
    let mut w = pocket();
    w.inventory.slots.insert(41, (ItemKind::IronPickaxe, 1));
    let mut p = planner();
    let _ = p.step(&w);
    let _ = p.step(&w);
    let all = notes(&p);
    assert!(
        !all.iter().any(|n| n.contains("tool reserve: climb")),
        "{all:#?}"
    );
}

/// fx-ready (#167, ready-wood.md wall 4): a world where the hunt goes down at once, the digs held.
fn held() -> World {
    let mut w = world(false);
    w.inventory.slots.insert(41, (ItemKind::IronPickaxe, 1));
    w.inventory.slots.insert(11, (ItemKind::CraftingTable, 1));
    w
}

/// Race 47959658911's rs-l01-b03 began 150 legs of own stairs from three cells side by side on a
/// ledge at y 15, each boxed after its level steps, and the count of legs from one cell never
/// passed one. A leg begun a cell from the last, at its height, counts with it: the second takes
/// the ledge's way out (here, with no leg in to walk back up, the old hunt) and says so.
#[test]
fn legs_drifting_on_one_ledge_count_as_one_cell() {
    let w = held();
    let mut p = planner();
    p.own_from = Some(((1, 64, 0), 1));
    let _ = p.step(&w);
    let _ = p.step(&w);
    let all = notes(&p);
    assert!(
        all.iter()
            .any(|n| n.contains("own stairs: legs drift on one ledge")),
        "{all:#?}"
    );
    assert!(
        all.iter()
            .any(|n| n.contains("own stairs make no way here")),
        "{all:#?}"
    );
}

/// The control: the last leg begun farther than the ledge's reach (or at another height) is a new
/// cell, and the hunt goes down its own stairs with no ledge note.
#[test]
fn a_leg_begun_off_the_ledge_is_a_new_cell() {
    for from in [(5, 64, 0), (1, 65, 0)] {
        let w = held();
        let mut p = planner();
        p.own_from = Some((from, 1));
        let _ = p.step(&w);
        let _ = p.step(&w);
        let all = notes(&p);
        assert!(
            all.iter().any(|n| n.contains("own stairs down")),
            "{from:?} {all:#?}"
        );
        assert!(
            !all.iter().any(|n| n.contains("legs drift")),
            "{from:?} {all:#?}"
        );
    }
}

/// fx-ready (#167, ready-wood.md wall 5): the ledge's walk back is once a cell. Race
/// 48115460963's rs-l00-b02 walked back to (-7, 25, -140) and cut down onto the same ledge 209
/// times. Here the feet have begun a leg from their cell, the leg in came from B, and B has been
/// walked back to before: the old hunt takes over and says so; with B not walked back to, the walk
/// back is taken.
#[test]
fn a_walk_back_up_from_a_ledge_is_once_a_cell() {
    const B: (i32, i32, i32) = (3, 64, 0);
    for spent in [true, false] {
        let w = held();
        let mut p = planner();
        p.own_from = Some(((0, 64, 0), 1));
        p.own_into = Some((B, (-1, 0)));
        if spent {
            p.own_backed.push(B);
        }
        let _ = p.step(&w);
        let _ = p.step(&w);
        let all = notes(&p);
        let back = all
            .iter()
            .any(|n| n.contains(&format!("own stairs back to {B:?}")));
        let note = all
            .iter()
            .any(|n| n.contains(&format!("own stairs: back to {B:?} spent")));
        assert_eq!((back, note), (!spent, spent), "spent {spent}: {all:#?}");
    }
}

/// fx-ready (#167, ready-wood.md wall 8): a plank alone makes no sticks. Race 48185698354's
/// rs-l05-b07 held one stick and one jungle plank with a table and stone: counted a pickaxe's
/// makings, its climb out for wood was never taken and it cut stairs by hand at y 5 to the cap.
/// Here, in the pocket with 40 uses: one plank is no pickaxe and the climb out is taken, its note
/// saying the wood; two planks (four sticks) make one and nothing is held back.
#[test]
fn a_lone_plank_is_no_pickaxe_and_the_bot_climbs_for_wood() {
    for planks in [1, 2] {
        let mut w = pocket();
        w.inventory.slots.insert(9, (ItemKind::Stick, 1));
        w.inventory
            .slots
            .insert(10, (ItemKind::JunglePlanks, planks));
        w.inventory.slots.insert(11, (ItemKind::CraftingTable, 1));
        assert_eq!(
            plan::pickaxe_makeable(&w, false),
            planks == 2,
            "{planks} planks"
        );
        let mut p = planner();
        let _ = p.step(&w);
        let _ = p.step(&w);
        let all = notes(&p);
        let climb = all
            .iter()
            .find(|n| n.contains("tool reserve: climb out for wood"));
        assert_eq!(climb.is_some(), planks == 1, "{planks} planks: {all:#?}");
        if let Some(n) = climb {
            assert!(
                n.contains("wood 1 sticks' worth (1 sticks, 1 planks)"),
                "{n}"
            );
        }
    }
}

/// The counts: a plank alone nothing, a pair four sticks, a log eight; a table's four planks
/// first, then the pair.
#[test]
fn planks_make_sticks_in_pairs() {
    assert!(
        !plan::wood_makes(1, 5, 0),
        "a table and a lone plank: one stick"
    );
    assert!(plan::wood_makes(0, 6, 0), "a table and a pair: four sticks");
    assert!(plan::wood_makes(0, 0, 2), "two logs");
    assert!(plan::wood_makes(2, 4, 0), "a table, two sticks held");
}

/// fx-ready (#167, ready-wood.md wall 9): a table seen 12 off through a slot no walk takes, none at hand, is no
/// pickaxe's makings for the climb reserve: race 48222665856's rs-l02-b03 had its climb out
/// ended 41 times by a table 58 off it could not reach, and spent its last pickaxe back down.
/// Here (the pocket, 40 uses, two sticks and stone): the climb out is taken and the far table
/// said; with the table at hand (3 off) the makings are held and nothing is held back.
#[test]
fn a_far_table_does_not_end_the_climb_out() {
    for (table, climbs) in [((12, 41, 0), true), ((3, 41, 0), false)] {
        let mut w = pocket();
        w.inventory.slots.insert(9, (ItemKind::Stick, 2));
        // A slot one block high at the eyes along x to the table: seen from the feet, no walk.
        for x in 1..table.0 {
            w.step(&Event::Packet(S2c::BlockUpdate {
                pos: (x, 41, 0),
                state: state(BlockKind::Air),
            }));
        }
        w.step(&Event::Packet(S2c::BlockUpdate {
            pos: table,
            state: state(BlockKind::CraftingTable),
        }));
        w.look_round();
        let mut p = planner();
        // The hunt's wood walks spent (as rs-l02-b03's were): no walk tries the table and
        // refuses it, so it stays remembered near.
        p.reserve.hunt_wood_walks = 1_000;
        let _ = p.step(&w);
        let _ = p.step(&w);
        p.task = plan::Task::Idle;
        let _ = p.step(&w);
        let _ = p.step(&w);
        let all = notes(&p);
        let climb = all
            .iter()
            .any(|n| n.contains("tool reserve: climb out for wood"));
        let far = all
            .iter()
            .any(|n| n.contains("tool reserve: the table is out of reach"));
        assert_eq!((climb, far), (climbs, climbs), "{table:?}: {all:#?}");
        assert!(
            !all.iter().any(|n| n.contains("climb out ended")),
            "{table:?}: {all:#?}"
        );
    }
}

/// fx-ready (#167, ready-wood.md wall 9): a stair up from (0, 64, 0) on flat stone needs its
/// floor laid. With the cobblestone in the pack only, it is first swapped into the hotbar's last
/// slot in one click (mode 2, button 8), never through the cursor, counted; with it in the
/// hotbar already, no swap. Race 48222665856's rs-l02-b03 stood boxed on a ledge at y 23 with 64
/// cobbled deepslate in the pack, its hotbar cobblestone spent on the climb, 8 of 8 on main.
#[test]
fn a_stair_up_swaps_a_floor_block_into_the_hotbar() {
    for in_pack in [true, false] {
        let mut w = world(false);
        if in_pack {
            w.inventory.slots.remove(&40);
            w.inventory.slots.insert(20, (ItemKind::Cobblestone, 32));
        }
        let mut st = plan::stairs::Stairs::up((1, 0), 0);
        let (_, act, status) = st.step(&w, 1);
        assert_eq!(
            status,
            plan::stairs::StairsStatus::Running,
            "{:#?}",
            st.refusals
        );
        let swap = matches!(
            act,
            Some(world::Act::Click {
                slot: 20,
                button: 8,
                mode: 2
            })
        );
        assert_eq!(swap, in_pack, "{act:?}");
        assert_eq!(st.hotbar_swaps, u32::from(in_pack));
    }
}

/// fx-stall (#342, lane 7 of race 48629294167): the hunt's own stairs down on a wooden pickaxe of
/// 54 uses with a table, sticks and cobblestone held. A stone pickaxe is made first, noted.
fn wooden_worn(damage: i32) -> World {
    let mut w = held();
    w.inventory.slots.remove(&41);
    w.inventory.slots.insert(36, (ItemKind::WoodenPickaxe, 1));
    w.inventory.wear.insert(
        36,
        protocol::slot::Wear {
            damage: Some(damage),
            max_damage: Some(59),
        },
    );
    w
}

#[test]
fn a_worn_wooden_pickaxe_is_replaced_before_a_descent() {
    let w = wooden_worn(5);
    let mut p = planner();
    let _ = p.step(&w);
    let _ = p.step(&w);
    let all = notes(&p);
    assert!(
        all.iter().any(|n| n.contains(
            "tool reserve: a worn wooden pickaxe, a stone one made first (54 uses left on the wooden pickaxe (under 100)"
        )),
        "{all:#?}"
    );
    assert_eq!(p.reserve.weak_rounds, 1, "{all:#?}");
    assert!(p.reserve.picking, "{all:#?}");
}

/// A stone pickaxe held beside the wooden one, or none makeable, leaves the descent alone.
#[test]
fn a_stone_pickaxe_or_no_makings_leave_the_descent_alone() {
    let mut w = wooden_worn(5);
    w.inventory.slots.insert(41, (ItemKind::StonePickaxe, 1));
    let mut p = planner();
    let _ = p.step(&w);
    let _ = p.step(&w);
    assert_eq!(p.reserve.weak_rounds, 0, "{:#?}", notes(&p));
    let mut w = wooden_worn(5);
    w.inventory.slots.remove(&40);
    let mut p = planner();
    let _ = p.step(&w);
    let _ = p.step(&w);
    assert_eq!(p.reserve.weak_rounds, 0, "{:#?}", notes(&p));
}
/// fx-ready (#167, ready-wood.md wall 6): the feet's four neighbours open from y 62 down to
/// `deep` (stone under that), so every stair down from (0, 64, 0) has no floor; the level steps
/// spent.
fn over_cave(deep: i32) -> (World, plan::stairs::Stairs) {
    let mut w = held();
    for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
        for y in deep..=62 {
            w.step(&Event::Packet(S2c::BlockUpdate {
                pos: (dx, y, dz),
                state: state(BlockKind::Air),
            }));
        }
    }
    let mut st = plan::stairs::Stairs::new((1, 0), 0);
    st.level_steps = plan::stairs::MAX_LEVEL_STEPS;
    (w, st)
}

/// Race 48129825984's rs-l01-b00: stairs down boxed at (64, 7, 47/48), no floor at y 5 under any
/// heading, a cave deeper than a safe fall. The staircase says where it was boxed over a drop;
/// over a fall of one block it cuts its stair and says nothing.
#[test]
fn a_staircase_boxed_over_a_drop_says_where() {
    let (w, mut st) = over_cave(50);
    let (_, _, status) = st.step(&w, 1);
    assert_eq!(
        status,
        plan::stairs::StairsStatus::Failed(plan::stairs::StairsFailure::Boxed),
        "{:#?}",
        st.refusals
    );
    assert_eq!(st.over_drop, Some((0, 64, 0)), "{:#?}", st.refusals);
    let (w, mut st) = over_cave(62);
    let (_, _, status) = st.step(&w, 1);
    assert_eq!(
        status,
        plan::stairs::StairsStatus::Running,
        "{:#?}",
        st.refusals
    );
    assert_eq!(st.over_drop, None);
}

/// The planner climbs out of a pocket its stairs down were boxed in over a drop: stairs up along
/// the heading, said once; a cell climbed out of before (or one within the ledge's reach at its
/// height) is not climbed again, and the old stairs down are taken.
#[test]
fn stairs_boxed_over_a_drop_climb_out_once_a_cell() {
    for climbed in [None, Some((0, 64, 0)), Some((2, 64, 1))] {
        let w = held();
        let mut p = planner();
        p.own_from = Some(((1, 64, 0), 1));
        p.drop_boxed = Some((1, 64, 0));
        p.drop_climbed.extend(climbed);
        let _ = p.step(&w);
        let _ = p.step(&w);
        let all = notes(&p);
        let up = all
            .iter()
            .any(|n| n.contains("stairs down boxed over a drop: stairs up from (0, 64, 0)"));
        assert_eq!(up, climbed.is_none(), "{climbed:?}: {all:#?}");
        if climbed.is_none() {
            assert!(
                matches!(&p.task, plan::Task::Stairs(s) if s.up),
                "{:?}",
                p.task
            );
            assert_eq!(p.drop_climbed, vec![(0, 64, 0)]);
            // The climb to the sky is owed from the first stairs up on (#342 lane 7).
            assert!(
                matches!(p.drop_away, Some(((0, 64, 0), _, 12))),
                "{:?}",
                p.drop_away
            );
        }
    }
}

/// #186 (docs/problems/ready-escape.md wall 5): a ledge boxed on every heading digs down even
/// while the climb reserve holds digs back. Race 49176659346's night shelter: the climb out took
/// each of 8 dig-downs' place with the boxed stairs again, in all 8 lanes. Here (the pocket, 40
/// uses, the climb reserve on): boxed four times, the cell under the feet is dug, not the stairs.
#[test]
fn a_boxed_dig_down_passes_the_climb_reserve() {
    let w = pocket();
    let mut p = planner();
    let _ = p.step(&w);
    assert!(p.reserve.climbing, "{:#?}", notes(&p));
    p.task = plan::Task::Idle;
    p.retry_at = 0;
    p.boxed_row = 4;
    let _ = p.step(&w);
    let all = notes(&p);
    assert!(
        all.iter().any(|n| n.contains("boxed: dig down")),
        "{all:#?}"
    );
    assert!(
        all.iter()
            .any(|n| n.contains("tool reserve: boxed dig down kept")),
        "{all:#?}"
    );
    assert_eq!(p.task.name(), "dig", "{all:#?}");
    assert_eq!(p.boxed_digs_kept, 1);
}
