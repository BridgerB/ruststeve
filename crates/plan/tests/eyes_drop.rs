//! Issue 19c (docs/problems/eyes-throw.md): the column a thrown eye drops through, on hand-built
//! overworld worlds. Q5's parity 45688030470 put the drop 12 out on the bearing and about 9 over
//! the feet; a canopy or a cliff in that column holds the eye out of reach.

use std::sync::Arc;

use data::BlockKind;
use plan::eyes::{
    EyeRules, apex_blocked, first_blocked, open_side, ring_blocked, roof_over, trees_near,
};
use protocol::S2c;
use protocol::chunk::{Column, Paletted, Section};
use world::{Event, World};

/// The feet: on a stone floor that tops out at y 63.
const FEET: [f64; 3] = [8.5, 64.0, 8.5];
/// East.
const EAST: [f64; 2] = [1.0, 0.0];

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

/// Stone to y 63, air above.
fn plain() -> World {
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
    w
}

fn set(w: &mut World, c: (i32, i32, i32), k: BlockKind) {
    w.step(&Event::Packet(S2c::BlockUpdate {
        pos: c,
        state: state(k),
    }));
}

#[test]
fn an_open_plain_lets_the_eye_down() {
    assert_eq!(
        apex_blocked(&plain(), FEET, EAST, &EyeRules::default()),
        None
    );
}

#[test]
fn a_canopy_where_the_eye_comes_down_blocks_the_throw() {
    let mut w = plain();
    // 12 out east: x 20. Leaves at feet +4, where the parity's third drop came to rest.
    set(&mut w, (20, 68, 8), BlockKind::OakLeaves);
    assert_eq!(
        apex_blocked(&w, FEET, EAST, &EyeRules::default()),
        Some((20, 68, 8))
    );
    // The same canopy off the bearing (west) is no matter.
    assert_eq!(
        apex_blocked(&w, FEET, [-1.0, 0.0], &EyeRules::default()),
        None
    );
}

#[test]
fn a_cliff_blocks_from_the_feet_level_and_the_sky_over_the_drop_does_not() {
    let mut w = plain();
    for y in 64..=70 {
        set(&mut w, (20, y, 8), BlockKind::Stone);
    }
    assert_eq!(
        apex_blocked(&w, FEET, EAST, &EyeRules::default()),
        Some((20, 64, 8))
    );
    // A block over the drop point (64 + 9.1 tops out at y 73) is above the eye's fall.
    let mut high = plain();
    set(&mut high, (20, 75, 8), BlockKind::Stone);
    assert_eq!(apex_blocked(&high, FEET, EAST, &EyeRules::default()), None);
}

#[test]
fn no_bearing_checks_nothing() {
    let mut w = plain();
    set(&mut w, (20, 68, 8), BlockKind::OakLeaves);
    assert_eq!(
        apex_blocked(&w, FEET, [0.0, 0.0], &EyeRules::default()),
        None
    );
}

#[test]
fn the_first_throw_sees_a_tree_near_and_walks_to_the_open_side() {
    let r = EyeRules::default();
    // Open plain: nothing near.
    assert_eq!(trees_near(&plain(), FEET, &r), None);
    // Leaves 4 east at feet +3, and more to the east: the walk goes to a side with none near.
    let mut w = plain();
    for (x, z) in [(12, 8), (13, 9), (14, 12), (12, 12), (20, 8), (22, 14)] {
        set(&mut w, (x, 67, z), BlockKind::OakLeaves);
    }
    assert_eq!(trees_near(&w, FEET, &r), Some((12, 67, 8)));
    let to = open_side(&w, FEET, &r);
    assert!(to.0 <= 8, "{to:?}");
    let there = [f64::from(to.0) + 0.5, FEET[1], f64::from(to.2) + 0.5];
    assert_eq!(trees_near(&w, there, &r), None, "{to:?}");
    // A log at the feet's own level is not over it: only blocks above the feet count.
    let mut low = plain();
    set(&mut low, (12, 64, 8), BlockKind::OakLog);
    assert_eq!(trees_near(&low, FEET, &r), None);
    // Past 6 on the plane is no matter.
    let mut far = plain();
    set(&mut far, (15, 67, 8), BlockKind::OakLeaves);
    assert_eq!(trees_near(&far, FEET, &r), None);
}

/// Q4's race 45698008920: throw 1's eye rested 9 up on a canopy about 12 out, past the 6 checked
/// for trees. The ring catches it, and the walk goes where no side of the ring is blocked.
#[test]
fn a_canopy_12_east_blocks_throw_1_and_the_walk_leaves_it() {
    let r = EyeRules::default();
    assert!(ring_blocked(&plain(), FEET, &r).is_empty());
    assert_eq!(first_blocked(&plain(), FEET, &r), None);
    let mut w = plain();
    // A canopy at 12 east (x 20), 9 over the feet, 3 wide: nothing within 6.
    for z in 7..=9 {
        set(&mut w, (20, 73, z), BlockKind::OakLeaves);
    }
    assert_eq!(trees_near(&w, FEET, &r), None);
    assert_eq!(ring_blocked(&w, FEET, &r), vec![(20, 73, 8)]);
    assert_eq!(first_blocked(&w, FEET, &r), Some((20, 73, 8)));
    let to = open_side(&w, FEET, &r);
    let there = [f64::from(to.0) + 0.5, FEET[1], f64::from(to.2) + 0.5];
    assert!(ring_blocked(&w, there, &r).is_empty(), "{to:?}");
    assert_eq!(first_blocked(&w, there, &r), None, "{to:?}");
}

/// A due throw waits on a foe within `hostile_clear` only while it comes nearer: race 47779157395
/// lane 1 waited from tick 23,860 past 40,000 on a spider and a skeleton within 16 that never came.
/// One that stays put is passed over after `FOE_WAIT_TICKS`; one that closes in is waited on.
#[test]
fn a_foe_that_never_comes_is_passed_over() {
    let goals: plan::make::Goals = toml::from_str(include_str!("../../../config/goals.toml"))
        .unwrap_or_else(|e| panic!("goals: {e}"));
    let table = Arc::new(plan::make::Table::new(&goals).unwrap_or_else(|e| panic!("{e:?}")));
    let mut w = plain();
    w.step(&Event::Packet(S2c::PlayerPosition {
        teleport_id: 1,
        x: FEET[0],
        y: FEET[1],
        z: FEET[2],
        yaw: 0.0,
        pitch: 0.0,
        flags: 0,
    }));
    w.day_clock = Some(world::DayClock {
        total_ticks: 6000,
        game_time: 0,
        rate: 1.0,
    });
    w.inventory.slots.insert(36, (data::ItemKind::EnderEye, 12));
    let mob = |w: &mut World, id: i32, x: f64| {
        w.step(&Event::Packet(S2c::AddEntity {
            id,
            uuid: [id as u8; 16],
            kind: data::EntityKind::Spider.id(),
            x,
            y: FEET[1],
            z: FEET[2],
            velocity: [0.0; 3],
        }));
    };
    mob(&mut w, 9, FEET[0] + 10.0);
    let mut p = plan::Plan::with_table(plan::Aim::Race, table);
    let passed = |p: &plan::Plan| {
        p.events
            .iter()
            .filter(|e| e.what.starts_with("eye throw: a Spider (9) passed over"))
            .count()
    };
    for t in [0, 400, 800] {
        assert!(p.eyes_task(&w, t).is_none());
    }
    assert_eq!(passed(&p), 0);
    let _ = p.eyes_task(&w, plan::eyes::FOE_WAIT_TICKS);
    assert_eq!(
        passed(&p),
        1,
        "{:?}",
        p.events.iter().map(|e| &e.what).collect::<Vec<_>>()
    );
    assert!(p.eyes.foes_passed.contains(&9));
    // One that comes 2 nearer each look is waited on.
    let mut p =
        plan::Plan::with_table(plan::Aim::Race, p.table.clone().unwrap_or_else(|| panic!()));
    for (i, t) in [0u64, 400, 800, 1200, 1600].into_iter().enumerate() {
        mob(&mut w, 9, FEET[0] + 14.0 - 2.0 * i as f64);
        assert!(p.eyes_task(&w, t).is_none());
    }
    assert_eq!(passed(&p), 0);
}

/// The roof a hut puts over the head is found for the dig; leaves are no roof, and rock out of
/// reach is none the bot can open (config/goals.toml [eyes] roof_digs; race 50520294133: five
/// bots waited a day for the open sky under their own hut). The switch ships at 0.
#[test]
fn a_roof_over_the_head_is_found_for_the_dig() {
    let feet = (8, 64, 8);
    let mut w = plain();
    assert_eq!(roof_over(&w, feet), None, "the open sky");
    // A hut's roof one over the head.
    set(&mut w, (8, 66, 8), BlockKind::Netherrack);
    assert_eq!(roof_over(&w, feet), Some((8, 66, 8)));
    // Two blocks: the lowest first.
    set(&mut w, (8, 67, 8), BlockKind::Cobblestone);
    assert_eq!(roof_over(&w, feet), Some((8, 66, 8)));
    set(&mut w, (8, 66, 8), BlockKind::Air);
    assert_eq!(roof_over(&w, feet), Some((8, 67, 8)));
    // Leaves are a tree, not a roof.
    set(&mut w, (8, 67, 8), BlockKind::OakLeaves);
    assert_eq!(roof_over(&w, feet), None);
    // A vine is no roof to dig (race 50528246690 lane 3: four digs spent on vines).
    set(&mut w, (8, 66, 8), BlockKind::Vine);
    assert_eq!(roof_over(&w, feet), None);
    // Rock 6 over the feet: out of reach.
    set(&mut w, (8, 70, 8), BlockKind::Stone);
    assert_eq!(roof_over(&w, feet), None);
    assert_eq!(EyeRules::default().roof_digs, 0);
}

#[test]
fn a_walk_inside_an_enclosure_is_no_way_out() {
    use plan::eyes::walk_out;
    use plan::path::Status;
    assert!(walk_out(true, Some(Status::Found)));
    assert!(
        walk_out(true, Some(Status::Partial)),
        "ended on its budget: ground to cover"
    );
    assert!(
        !walk_out(true, Some(Status::None)),
        "out of ground: shut in"
    );
    assert!(!walk_out(false, Some(Status::Found)));
    assert!(!walk_out(false, None));
}

#[test]
fn a_pit_on_a_walk_is_still_the_surface_only_when_asked() {
    use plan::eyes::on_surface;
    assert!(on_surface(64, 60, false, 0), "over the line");
    assert!(
        !on_surface(56, 60, false, 2),
        "off: the height alone decides"
    );
    assert!(!on_surface(56, 60, true, 0), "no walk made: a cave");
    assert!(on_surface(56, 60, true, 2), "race 50751516723 lane 0's pit");
    assert!(!EyeRules::default().walks_hold, "ships off");
}

#[test]
fn a_throw_gives_the_next_its_walks_and_roof_digs_back() {
    use plan::eyes::throw_resets;
    assert!(!throw_resets(0, 0), "nothing spent, nothing to note");
    assert!(throw_resets(4, 0));
    assert!(throw_resets(0, 4));
    // `sky_wait_max`: a throw under cover only when asked, by day, with the walks spent.
    assert_eq!(plan::eyes::EyeRules::default().sky_wait_max, 0, "ships off");
    assert!(
        !plan::eyes::sky_waived(0, 24_000, false, true),
        "off: it waits on"
    );
    assert!(!plan::eyes::sky_waived(1_200, 1_199, false, true));
    assert!(plan::eyes::sky_waived(1_200, 1_200, false, true));
    assert!(
        !plan::eyes::sky_waived(1_200, 5_000, true, true),
        "a walk is left"
    );
    assert!(
        !plan::eyes::sky_waived(1_200, 5_000, false, false),
        "by night it waits"
    );
    assert_eq!(EyeRules::default().roof_digs, 0, "the roof rule ships off");
}

#[test]
fn the_walk_to_open_sky_tries_each_side_once() {
    use plan::eyes::open_side_untried;
    let w = plain();
    let r = EyeRules::default();
    let first = open_side(&w, FEET, &r);
    assert_eq!(open_side_untried(&w, FEET, &r, &[]), first);
    // Each point tried is not given again: eight sides, eight points, then the feet's cell.
    let mut tried = Vec::new();
    for _ in 0..8 {
        let to = open_side_untried(&w, FEET, &r, &tried);
        assert!(!tried.contains(&to), "{to:?} twice");
        tried.push(to);
    }
    assert_eq!(open_side_untried(&w, FEET, &r, &tried), (8, 64, 8));
}

#[test]
fn the_open_side_walk_takes_a_dry_point_over_a_pool() {
    // Leaves to the east: the walk goes to a side with none near.
    let mut w = plain();
    for (x, z) in [(12, 8), (13, 9), (14, 12), (12, 12), (20, 8), (22, 14)] {
        set(&mut w, (x, 67, z), BlockKind::OakLeaves);
    }
    let off = EyeRules::default();
    let to = open_side(&w, FEET, &off);
    // That point becomes a pool: off, it is still taken; on, another, dry one is.
    set(&mut w, (to.0, to.1 - 1, to.2), BlockKind::Water);
    assert!(plan::eyes::open_wet(&w, to));
    assert_eq!(open_side(&w, FEET, &off), to);
    let on = EyeRules {
        open_dry: true,
        ..EyeRules::default()
    };
    let dry = open_side(&w, FEET, &on);
    assert_ne!(dry, to);
    assert!(!plan::eyes::open_wet(&w, dry), "{dry:?}");
}

#[test]
fn the_throw_cap_waits_for_a_fix_when_asked() {
    use plan::eyes::throws_capped;
    let off = EyeRules::default();
    assert!(throws_capped(&off, off.max_throws, false));
    assert!(!throws_capped(&off, off.max_throws - 1, false));
    let on = EyeRules {
        cap_needs_fix: true,
        ..EyeRules::default()
    };
    // No fix: the cap is not the end; twice the cap is.
    assert!(!throws_capped(&on, on.max_throws, false));
    assert!(throws_capped(&on, on.max_throws * 2, false));
    // A fix held: the cap as before.
    assert!(throws_capped(&on, on.max_throws, true));
}
