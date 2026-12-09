//! Issue 72 (docs/problems/climb.md), on a hand-built overworld: a route through a ladder shaft,
//! planned and walked, the walker and the physics stepped together.

use std::sync::Arc;

use data::BlockKind;
use plan::path::{Cells, Goal, MoveKind, Status};
use plan::walk::{Arrive, Walk};
use protocol::S2c;
use protocol::chunk::{Column, Paletted, Section};
use world::{Event, World};

fn state(k: BlockKind) -> u32 {
    k.info().map(|i| i.default_state).unwrap_or(0)
}

/// A ladder's state facing `facing`, dry.
fn ladder(facing: &str) -> u32 {
    let info = BlockKind::Ladder
        .info()
        .unwrap_or_else(|| panic!("no ladder"));
    (info.first_state..=info.last_state)
        .find(|s| {
            data::state_property(*s, "facing") == Some(facing)
                && data::state_property(*s, "waterlogged") == Some("false")
        })
        .unwrap_or_else(|| panic!("no ladder facing {facing}"))
}

fn section(k: BlockKind) -> Section {
    Section {
        block_count: if k == BlockKind::Air { 0 } else { 4096 },
        fluid_count: 0,
        blocks: Paletted::Single(state(k)),
        biomes: Paletted::Single(0),
    }
}

/// Stone to y 63, air over it; a shaft at (8, 56..=63, 8) with a ladder facing north on its south
/// wall all the way up; the feet at its bottom.
fn shaft() -> World {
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
    for x in -1..=2 {
        for z in -1..=2 {
            w.step(&Event::Packet(S2c::LevelChunkWithLight {
                x,
                z,
                column: Arc::clone(&col),
            }));
        }
    }
    for y in 56..=63 {
        w.step(&Event::Packet(S2c::BlockUpdate {
            pos: (8, y, 8),
            state: ladder("north"),
        }));
    }
    let pos = [8.5, 56.0, 8.5];
    w.body = Some(physics::Body {
        pos,
        on_ground: true,
        ..physics::Body::default()
    });
    w.player.pos = Some(pos);
    w.player.health = Some(20.0);
    w.player.food = Some(20);
    w
}

fn move_body(w: &mut World, c: &physics::Controls) {
    let Some(body) = w.body else { return };
    let next = {
        let solid = |x, y, z| w.solid(x, y, z);
        let fluid = |x, y, z| w.fluid(x, y, z);
        let surface = |x, y, z| w.surface(x, y, z);
        physics::step_fed(&solid, &fluid, &surface, &body, c, w.player.food)
    };
    w.body = Some(next);
    w.player.pos = Some(next.pos);
}

#[test]
fn a_route_climbs_a_ladder_shaft_and_the_walk_gets_out() {
    let w = shaft();
    let target = (8, 64, 5);
    let goal = Goal::Block { pos: target };
    // A plain search has no way up (a ladder is no floor).
    let dry = plan::path::plan(&w, (8, 56, 8), &goal, 4000);
    assert_ne!(dry.status, Status::Found, "{dry:?}");
    let r = plan::path::plan_over(Cells::new(&w).wading(), (8, 56, 8), &goal, 4000, 1.0);
    assert_eq!(r.status, Status::Found, "{r:?}");
    assert!(
        r.kinds.iter().filter(|k| **k == MoveKind::Climb).count() >= 7,
        "{r:?}"
    );
    // Walked: the walker and the physics together reach the target.
    let mut w = w;
    let mut walk = Walk::new(target, goal, Arrive::Goal, 0);
    let mut said = Vec::new();
    let mut done = None;
    for tick in 1..=800 {
        let (c, status) = walk.step(&w, tick);
        let (_, notes) = walk.take_out();
        said.extend(notes.into_iter().map(|(what, _)| what));
        if status == plan::walk::TaskStatus::Done {
            done = Some(tick);
            break;
        }
        move_body(&mut w, &c);
    }
    let body = w.body.unwrap_or_default();
    assert!(done.is_some(), "not out at {:?}: {said:?}", body.pos);
    assert!(said.iter().any(|s| s == "walk: climb"), "{said:?}");
    assert!(said.iter().any(|s| s == "walk: route climbs"), "{said:?}");
}

/// Fortress-search wall 28 (#264): a vine hanging over a long drop is no node (a body that lets
/// go slides off its foot); one whose foot is within `HANG_DROP` of the ground is.
#[test]
fn a_vine_over_a_long_drop_is_never_hung_on() {
    let mut w = shaft();
    // A ceiling at y 80 and weeping vines down from it to y 75: the ground (y 63) 11 under the
    // foot, as the lava sea under race 48308691157's vine.
    w.step(&Event::Packet(S2c::BlockUpdate {
        pos: (12, 80, 12),
        state: state(BlockKind::Netherrack),
    }));
    for y in 75..=79 {
        w.step(&Event::Packet(S2c::BlockUpdate {
            pos: (12, y, 12),
            state: state(BlockKind::WeepingVinesPlant),
        }));
    }
    let mut cells = Cells::new(&w).wading();
    assert!(cells.climbable((12, 77, 12)));
    assert!(
        !cells.hangable((12, 77, 12)),
        "the ground 11 under the foot"
    );
    // The refusal is counted, for the walk's note.
    assert_eq!(cells.hang_refused(), 1);
    // Down to y 66: the ground 2 under the foot (cells 65 and 64 open, 63 stone): a node.
    for y in 66..=74 {
        w.step(&Event::Packet(S2c::BlockUpdate {
            pos: (12, y, 12),
            state: state(BlockKind::WeepingVinesPlant),
        }));
    }
    let mut cells = Cells::new(&w).wading();
    assert!(cells.hangable((12, 77, 12)), "the ground within HANG_DROP");
    // The shaft's ladder stands on the stone: still a node.
    assert!(cells.hangable((8, 60, 8)));
}

#[test]
fn a_partial_route_never_stops_hung_on_a_climb() {
    // The shaft's ladder runs on up into the open air to y 70, toward a goal out of reach: the
    // nearest node is the top of the ladder, hung on with no floor (races 46927370190,
    // 46933812470). The route stops at its best node with a floor instead.
    let mut w = shaft();
    for y in 64..=70 {
        w.step(&Event::Packet(S2c::BlockUpdate {
            pos: (8, y, 8),
            state: ladder("north"),
        }));
    }
    let goal = Goal::Block { pos: (8, 90, 8) };
    let r = plan::path::plan_over(Cells::new(&w).wading(), (8, 56, 8), &goal, 4000, 1.0);
    assert_ne!(r.status, Status::Found, "{r:?}");
    let mut cells = Cells::new(&w).wading();
    assert!(
        r.waypoints
            .last()
            .is_none_or(|c| cells.standable(*c) || !cells.hangable(*c)),
        "{r:?}"
    );
}

#[test]
fn the_climb_switch_is_the_files() {
    // config/climb.toml [switch] `on`, parsed, is what the compiled-in constant reads.
    let t: toml::Value = toml::from_str(plan::path::CLIMB_TOML).unwrap();
    let on = t["switch"]["on"].as_bool().unwrap();
    assert_eq!(on, plan::path::CLIMB_ON);
}

/// Stone to y 63, air over it; a pit one wide at (8, 58..=63, 8), its floor the stone at y 57;
/// the feet at its bottom, nine ladders in the first hotbar slot, held.
fn pit() -> World {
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
    for x in -1..=2 {
        for z in -1..=2 {
            w.step(&Event::Packet(S2c::LevelChunkWithLight {
                x,
                z,
                column: Arc::clone(&col),
            }));
        }
    }
    for y in 58..=63 {
        w.step(&Event::Packet(S2c::BlockUpdate {
            pos: (8, y, 8),
            state: state(BlockKind::Air),
        }));
    }
    let pos = [8.5, 58.0, 8.5];
    w.body = Some(physics::Body {
        pos,
        on_ground: true,
        ..physics::Body::default()
    });
    w.player.pos = Some(pos);
    w.player.health = Some(20.0);
    w.player.food = Some(20);
    w.inventory.slots.insert(36, (data::ItemKind::Ladder, 9));
    w.held = 0;
    w
}

/// The server's answer to a click with a ladder held (`LadderBlock`, as the sim has it): laid
/// in the cell beside the clicked face, facing away from the wall, unless its thin box meets the
/// body; one ladder spent.
fn lay(w: &mut World, act: &world::Act) {
    let world::Act::UseOn { pos, face } = act else {
        return;
    };
    let (dx, dz, facing, f) = match face {
        2 => (0, -1, "north", physics::Facing::North),
        3 => (0, 1, "south", physics::Facing::South),
        4 => (-1, 0, "west", physics::Facing::West),
        5 => (1, 0, "east", physics::Facing::East),
        _ => return,
    };
    let at = (pos.x + dx, pos.y, pos.z + dz);
    let body = physics::aabb(w.body.unwrap_or_default().pos);
    let rung = physics::ladder_box(f, at.0, at.1, at.2);
    if (0..3).all(|a| physics::overlaps(&body, &rung, a)) {
        return;
    }
    let Some((k, n)) = w.inventory.slots.get(&36).copied() else {
        return;
    };
    if k != data::ItemKind::Ladder {
        return;
    }
    if n > 1 {
        w.inventory.slots.insert(36, (k, n - 1));
    } else {
        w.inventory.slots.remove(&36);
    }
    w.step(&Event::Packet(S2c::BlockUpdate {
        pos: at,
        state: ladder(facing),
    }));
}

#[test]
fn a_planned_climb_lays_ladders_when_it_holds_them() {
    // 72b: out of a pit one wide and six deep. With no ladder held there is no way; with nine
    // the route lays them up the pit's wall, and the walk lays and climbs them to the rim.
    let target = (8, 64, 5);
    let goal = Goal::Block { pos: target };
    let w = pit();
    let none = plan::path::plan_over(Cells::new(&w).wading(), (8, 58, 8), &goal, 4000, 1.0);
    assert_ne!(none.status, Status::Found, "{none:?}");
    let r = plan::path::plan_over(
        Cells::new(&w).wading().laddering(9),
        (8, 58, 8),
        &goal,
        4000,
        1.0,
    );
    assert_eq!(r.status, Status::Found, "{r:?}");
    let rungs = r.kinds.iter().filter(|k| **k == MoveKind::Ladder).count();
    assert!((5..=7).contains(&rungs), "{rungs} rungs: {r:?}");
    let mut w = w;
    let mut walk = Walk::new(target, goal, Arrive::Goal, 0);
    let mut said = Vec::new();
    let mut done = None;
    for tick in 1..=1500 {
        let (c, status) = walk.step(&w, tick);
        let (acts, notes) = walk.take_out();
        said.extend(notes.into_iter().map(|(what, _)| what));
        for a in &acts {
            lay(&mut w, a);
        }
        if status == plan::walk::TaskStatus::Done {
            done = Some(tick);
            break;
        }
        assert!(
            !matches!(status, plan::walk::TaskStatus::Failed(_)),
            "{status:?} at {tick}: {said:?}"
        );
        move_body(&mut w, &c);
    }
    let body = w.body.unwrap_or_default();
    assert!(done.is_some(), "not out at {:?}: {said:?}", body.pos);
    let laid = said
        .iter()
        .filter(|s| s.starts_with("walk: ladder laid at"))
        .count();
    assert!(laid >= 5, "{laid} laid: {said:?}");
    assert!(
        said.iter().any(|s| s == "walk: route lays ladders"),
        "{said:?}"
    );
}

#[test]
fn no_ladder_is_laid_with_a_skeleton_in_range() {
    // 72b: the same pit with a skeleton on the rim six blocks off. A bot on a ladder cannot
    // fight back, so the walk plans with none held and says why (race 47071064151's
    // rs-l00-b08 was shot dead laying rungs under one).
    let target = (8, 64, 5);
    let goal = Goal::Block { pos: target };
    let mut w = pit();
    w.step(&Event::Packet(S2c::AddEntity {
        id: 50,
        uuid: [50; 16],
        kind: data::EntityKind::Skeleton.id(),
        x: 8.5,
        y: 64.0,
        z: 2.5,
        velocity: [0.0; 3],
    }));
    let mut walk = Walk::new(target, goal, Arrive::Goal, 0);
    let mut said = Vec::new();
    let mut acts = Vec::new();
    for tick in 1..=40 {
        let (_, _) = walk.step(&w, tick);
        let (a, notes) = walk.take_out();
        acts.extend(a);
        said.extend(notes.into_iter().map(|(what, _)| what));
    }
    assert!(
        said.iter().any(|s| s == "walk: no ladders under a shooter"),
        "{said:?}"
    );
    assert!(
        !said.iter().any(|s| s == "walk: route lays ladders"),
        "{said:?}"
    );
    assert!(
        !acts.iter().any(|a| matches!(a, world::Act::UseOn { .. })),
        "{acts:?}"
    );
}

#[test]
fn ladders_are_due_at_a_table_from_the_pack_only() {
    // 72b: under two ladders held, a table at hand and a craft's sticks over the kept ones in
    // the pack: due. No table, or two held, or the wood short: not.
    let mut w = pit();
    w.inventory.slots.clear();
    w.inventory
        .slots
        .insert(36, (data::ItemKind::StonePickaxe, 1));
    w.inventory.slots.insert(37, (data::ItemKind::Stick, 4));
    w.inventory.slots.insert(38, (data::ItemKind::OakPlanks, 8));
    assert_eq!(plan::ladders::sticks_makeable(&w), 20);
    assert!(plan::ladders::due(&w, true));
    assert!(!plan::ladders::due(&w, false));
    w.inventory.slots.insert(39, (data::ItemKind::Ladder, 2));
    assert!(!plan::ladders::due(&w, true));
    w.inventory.slots.remove(&39);
    w.inventory.slots.insert(38, (data::ItemKind::OakPlanks, 7));
    assert!(
        !plan::ladders::due(&w, true),
        "18 sticks makeable, 19 asked (a craft's 7 over the 12 kept)"
    );
    // The row the planner works: six ladders.
    let goals: plan::make::Goals =
        toml::from_str(include_str!("../../../config/goals.toml")).unwrap();
    let t = plan::make::Table::new(&goals).unwrap();
    let row = t.until("ladders").unwrap();
    assert_eq!(row.provides.len(), 1);
    assert_eq!(row.provides[0].1, 6);
}

/// fx-stall (docs/problems/pickaxe-reserve.md): the row makes six ladders, two crafts of 7
/// sticks, and its gate asked the kept sticks only before the first. Race 47626280828's
/// rs-l05-b10 put 14 sticks into ladders, held 1 when its last pickaxe broke at 39,640 and dug
/// its lava hunt's stairs by hand to the cap (3,280 ticks a six-stair leg). Every craft now leaves
/// `STICKS_KEPT` (six stone pickaxes' worth): with 19 makeable one craft fits and the next
/// does not, so the row ends with 3 ladders and 12 sticks, not 6 and 5.
#[test]
fn the_ladder_row_keeps_the_sticks_of_the_next_pickaxes() {
    assert_eq!(plan::ladders::STICKS_KEPT, 12);
    let mut w = pit();
    w.inventory.slots.clear();
    w.inventory
        .slots
        .insert(36, (data::ItemKind::StonePickaxe, 1));
    w.inventory.slots.insert(37, (data::ItemKind::Stick, 19));
    assert!(plan::ladders::due(&w, true));
    assert!(plan::ladders::craft_fits(&w));
    // The row's first craft: 7 sticks into 3 ladders.
    w.inventory.slots.insert(37, (data::ItemKind::Stick, 12));
    w.inventory.slots.insert(38, (data::ItemKind::Ladder, 3));
    assert!(
        !plan::ladders::craft_fits(&w),
        "12 sticks left: a second craft would take the pickaxes' sticks"
    );
    // Logs count as eight sticks each: a pack with wood to spare goes on.
    w.inventory.slots.insert(39, (data::ItemKind::OakLog, 1));
    assert!(plan::ladders::craft_fits(&w));
}

#[test]
fn on_a_rung_hugging_the_wall_the_body_steps_off_for_the_rung_over_it() {
    // #193: race 47722087854's rs-l00-b04 stood on its first rung 0.35 from the wall, inside the
    // next rung's 3/16; the server refused that rung 8 clicks on each of 330 walks. Here the
    // first rung is laid, the body put back against its wall, and the walk must still get out.
    let target = (8, 64, 5);
    let goal = Goal::Block { pos: target };
    let mut w = pit();
    let mut walk = Walk::new(target, goal, Arrive::Goal, 0);
    let mut said = Vec::new();
    let mut wall = None;
    let mut hugged = false;
    let mut done = None;
    for tick in 1..=1500 {
        let (c, status) = walk.step(&w, tick);
        let (acts, notes) = walk.take_out();
        said.extend(notes.into_iter().map(|(what, _)| what));
        for a in &acts {
            if let world::Act::UseOn { pos, .. } = a {
                wall = wall.or(Some((pos.x, pos.z)));
            }
            lay(&mut w, a);
        }
        if status == plan::walk::TaskStatus::Done {
            done = Some(tick);
            break;
        }
        assert!(
            !matches!(status, plan::walk::TaskStatus::Failed(_)),
            "{status:?} at {tick}: {said:?}"
        );
        move_body(&mut w, &c);
        // Once the first rung is laid, the body against its wall: 0.35 from the wall's face.
        if !hugged
            && said.iter().any(|s| s.starts_with("walk: ladder laid at"))
            && let (Some((wx, wz)), Some(mut body)) = (wall, w.body)
        {
            hugged = true;
            body.pos[0] = 8.5 + f64::from(wx - 8) * 0.15;
            body.pos[2] = 8.5 + f64::from(wz - 8) * 0.15;
            w.body = Some(body);
            w.player.pos = Some(body.pos);
        }
    }
    let body = w.body.unwrap_or_default();
    assert!(hugged, "no rung laid: {said:?}");
    assert!(done.is_some(), "not out at {:?}: {said:?}", body.pos);
    assert!(
        said.iter()
            .any(|s| s.starts_with("walk: off the wall for the rung at")),
        "{said:?}"
    );
}

#[test]
fn a_refused_rung_is_planned_by_no_route() {
    // #193: rs-l00-b04 of race 47722087854 had (247, 158, -252) refused on 330 walks, each
    // heading's route laying the same rung. With the pit's (8, 60, 8) refused, its only way up
    // is gone: no route, and a walk fails at once instead of clicking 8 times.
    let target = (8, 64, 5);
    let goal = Goal::Block { pos: target };
    let w = pit();
    let refused: std::collections::BTreeSet<_> = [(8, 60, 8)].into_iter().collect();
    let r = plan::path::plan_over(
        Cells::new(&w)
            .wading()
            .laddering(9)
            .unladdering(refused.clone()),
        (8, 58, 8),
        &goal,
        4000,
        1.0,
    );
    assert_ne!(r.status, Status::Found, "{r:?}");
    let mut walk = Walk::new(target, goal, Arrive::Goal, 0);
    walk.more.no_ladder = refused;
    let mut failed = None;
    for tick in 1..=20 {
        let (_, status) = walk.step(&w, tick);
        let _ = walk.take_out();
        if let plan::walk::TaskStatus::Failed(f) = status {
            failed = Some((tick, f));
            break;
        }
    }
    assert!(
        matches!(failed, Some((_, plan::walk::Failure::NoPath))),
        "{failed:?}"
    );
}
