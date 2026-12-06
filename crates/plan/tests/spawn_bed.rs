//! The bed at the work (issue 81, approach 10, `plan::spawn_bed`): a bed held by day with a
//! pickaxe is put down and used, the respawn point set by day, the bed left standing in the
//! morning and slept in at night. On a hand-built stone field with a stand-in server.

use std::sync::Arc;

use data::{BlockKind, ItemKind};
use plan::bed;
use protocol::S2c;
use protocol::chunk::{Column, Paletted, Section};
use protocol::metadata::MetaValue;
use world::{Act, Event, World};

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

fn set_time(w: &mut World, day_time: i64) {
    w.step(&Event::Packet(S2c::SetTime {
        game_time: day_time,
        clocks: vec![protocol::ClockUpdate {
            clock: protocol::OVERWORLD_CLOCK,
            total_ticks: day_time,
            partial_tick: 0.0,
            rate: 1.0,
        }],
    }));
}

/// Stone up to y 64 (four sections), air over it; the bot at (0.5, 64, 0.5), the clock at
/// `day_time`.
fn world(day_time: i64) -> World {
    let mut sections: Vec<Section> = (0..4).map(|_| section(BlockKind::Stone)).collect();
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
    set_time(&mut w, day_time);
    stand(&mut w, [0.5, 64.0, 0.5]);
    for _ in 0..64 {
        w.look_round();
    }
    w.player.health = Some(20.0);
    w.player.food = Some(20);
    w.player.saturation = Some(5.0);
    w
}

fn stand(w: &mut World, pos: [f64; 3]) {
    w.body = Some(physics::Body {
        pos,
        on_ground: true,
        ..physics::Body::default()
    });
    w.player.pos = Some(pos);
}

fn give(w: &mut World, slot: i16, item: ItemKind, n: i32) {
    w.inventory.slots.insert(slot, (item, n));
}

fn race_plan() -> plan::Plan {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let goals: plan::make::Goals = toml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let mut p = plan::Plan::with_table(
        plan::Aim::Race,
        Arc::new(plan::make::Table::new(&goals).unwrap()),
    );
    p.stocked = true;
    p
}

fn notes(p: &plan::Plan) -> Vec<String> {
    p.events_since(0)
        .iter()
        .map(|e| format!("{}: {} ({})", e.tick, e.what, e.why))
        .collect()
}

fn say(w: &mut World, text: &str, overlay: bool) {
    w.step(&Event::Packet(S2c::SystemChat {
        text: text.to_owned(),
        overlay,
    }));
}

/// The stand-in server: a bed placed from the held slot (foot on the clicked face, head toward
/// the look), a bed used (the respawn point set; by day the sleep refused, at night asleep), a
/// dig done at once with its drop in hand, a get-up.
struct Server {
    night: bool,
    yaw: f64,
    acts: Vec<Act>,
}

impl Server {
    fn serve(&mut self, w: &mut World, p: &mut plan::Plan) {
        if let plan::Task::Dig(d) = &p.task {
            let c = d.target;
            let k = w.block_at(world::BlockPos::new(c.0, c.1, c.2));
            if bed::is_bed_block(k) {
                for dx in -1..=1 {
                    for dz in -1..=1 {
                        let cell = (c.0 + dx, c.1, c.2 + dz);
                        if bed::is_bed_block(
                            w.block_at(world::BlockPos::new(cell.0, cell.1, cell.2)),
                        ) {
                            w.step(&Event::Packet(S2c::BlockUpdate {
                                pos: cell,
                                state: state(BlockKind::Air),
                            }));
                        }
                    }
                }
                if let Some(item) = k.and_then(|k| ItemKind::from_name(k.name()?)) {
                    give(w, 38, item, 1);
                }
                p.task = plan::Task::Idle;
            }
        }
        for a in p.take_acts() {
            self.acts.push(a);
            w.step(&Event::Act(a));
            match a {
                Act::UseOn { pos, face } => {
                    let used = w.block_at(pos);
                    if bed::is_bed_block(used) {
                        say(w, "block.minecraft.set_spawn", false);
                        if !self.night {
                            say(w, "block.minecraft.bed.no_sleep", true);
                            continue;
                        }
                        w.step(&Event::Packet(S2c::SetEntityData {
                            id: 1,
                            entries: vec![
                                (6, MetaValue::Pose(2)),
                                (14, MetaValue::BlockPos(Some((pos.x, pos.y, pos.z)))),
                            ],
                        }));
                        say(w, "sleep.players_sleeping 1 1", true);
                        continue;
                    }
                    let Some((item, _)) = w.inventory.slots.get(&36).copied() else {
                        continue;
                    };
                    let Some(b) = item.name().and_then(BlockKind::from_name) else {
                        continue;
                    };
                    if !bed::is_bed_block(Some(b)) {
                        continue;
                    }
                    assert_eq!(face, 1, "a bed goes on a floor's top");
                    let foot = (pos.x, pos.y + 1, pos.z);
                    for cell in [foot, bed::head_of(foot, bed::facing_of(self.yaw))] {
                        w.step(&Event::Packet(S2c::BlockUpdate {
                            pos: cell,
                            state: state(b),
                        }));
                    }
                    w.inventory.slots.remove(&36);
                }
                Act::LeaveBed => wake(w),
                Act::Dig { .. }
                | Act::Hold { .. }
                | Act::Click { .. }
                | Act::CloseWindow
                | Act::Swing
                | Act::Resync
                | Act::Attack { .. }
                | Act::UseItem
                | Act::ReleaseUse
                | Act::Respawn
                | Act::UseOffHand
                | Act::DropOne
                | Act::Interact { .. } => {}
            }
        }
    }
}

fn wake(w: &mut World) {
    w.step(&Event::Packet(S2c::SetEntityData {
        id: 1,
        entries: vec![(6, MetaValue::Pose(0)), (14, MetaValue::BlockPos(None))],
    }));
}

fn run(w: &mut World, p: &mut plan::Plan, s: &mut Server, from: u64, steps: u64) {
    for t in from..from + steps {
        w.ticks = t;
        w.session.server_ticks = t;
        s.yaw = p.step(w).yaw;
        s.serve(w, p);
    }
}

fn has(all: &[String], s: &str) -> bool {
    all.iter().any(|n| n.contains(s))
}

/// By day, a bed, three wool for another and a stone pickaxe held at the surface (a lone bed is
/// carried: issue 79): the bed is put down beside the feet
/// and used, the server sets the respawn point and refuses the sleep, and the bed at the work is
/// recorded. The night's flow then sleeps in it, and the morning leaves it standing.
#[test]
fn a_bed_held_by_day_at_the_work_sets_the_spawn_and_stays() {
    let mut w = world(1_000);
    give(&mut w, 36, ItemKind::WhiteBed, 1);
    give(&mut w, 37, ItemKind::StonePickaxe, 1);
    give(&mut w, 38, ItemKind::WhiteWool, 3);
    let mut p = race_plan();
    let mut s = Server {
        night: false,
        yaw: 0.0,
        acts: Vec::new(),
    };
    run(&mut w, &mut p, &mut s, 0, 60);
    let all = notes(&p);
    assert!(has(&all, ": bed at the work: put down at "), "{all:#?}");
    assert!(has(&all, ": bed at the work: placed at "), "{all:#?}");
    assert!(has(&all, ": bed at the work: spawn set at "), "{all:#?}");
    let (foot, head) = p.recover.spawn_bed.at.expect("the bed at the work");
    assert_eq!(p.recover.spawn_bed.set, 1);
    assert!(bed::is_bed_block(
        w.block_at(world::BlockPos::new(foot.0, foot.1, foot.2))
    ));
    // Not put down again while it stands within reach.
    run(&mut w, &mut p, &mut s, 60, 40);
    assert_eq!(
        notes(&p)
            .iter()
            .filter(|n| n.contains(": bed at the work: put down at "))
            .count(),
        1
    );
    // The night: it is the night's bed, slept in.
    set_time(&mut w, 13_000);
    s.night = true;
    // The stand-in server moves no one: the day's stairs end here, and the next choice is the
    // night's.
    p.task = plan::Task::Idle;
    run(&mut w, &mut p, &mut s, 100, 40);
    let all = notes(&p);
    assert!(
        has(&all, ": bed at the work: the night's bed at "),
        "{all:#?}"
    );
    assert!(has(&all, ": bed: asleep at Some("), "{all:#?}");
    // The morning: left standing, the respawn point with it.
    set_time(&mut w, 24_000);
    wake(&mut w);
    s.night = false;
    p.task = plan::Task::Idle;
    run(&mut w, &mut p, &mut s, 140, 40);
    let all = notes(&p);
    assert!(
        has(&all, ": bed at the work: left standing at "),
        "{all:#?}"
    );
    assert!(!has(&all, ": bed: picked up ("), "{all:#?}");
    assert!(bed::is_bed_block(
        w.block_at(world::BlockPos::new(head.0, head.1, head.2))
    ));
    assert_eq!(p.recover.spawn_bed.at, Some((foot, head)));
}

/// With no pickaxe held the bot is not at its mining yet: the bed stays held for the night.
#[test]
fn no_pickaxe_no_bed_at_the_work() {
    let mut w = world(1_000);
    give(&mut w, 36, ItemKind::WhiteBed, 1);
    let mut p = race_plan();
    let mut s = Server {
        night: false,
        yaw: 0.0,
        acts: Vec::new(),
    };
    run(&mut w, &mut p, &mut s, 0, 60);
    let all = notes(&p);
    assert!(!has(&all, ": bed at the work"), "{all:#?}");
    assert_eq!(bed::bed_held(&w), Some(ItemKind::WhiteBed));
}

/// Under the deep line (a mine at y 40) the bed is not put down: the work's bed belongs above the
/// caves, where the respawn is safe.
#[test]
fn under_the_deep_line_no_bed_at_the_work() {
    let mut w = world(1_000);
    // Clear a room at y 40 to 41 round the feet and stand in it.
    for x in -3..=3 {
        for z in -3..=3 {
            for y in 40..=41 {
                w.step(&Event::Packet(S2c::BlockUpdate {
                    pos: (x, y, z),
                    state: state(BlockKind::Air),
                }));
            }
        }
    }
    stand(&mut w, [0.5, 40.0, 0.5]);
    give(&mut w, 36, ItemKind::WhiteBed, 1);
    give(&mut w, 37, ItemKind::StonePickaxe, 1);
    let mut p = race_plan();
    let mut s = Server {
        night: false,
        yaw: 0.0,
        acts: Vec::new(),
    };
    run(&mut w, &mut p, &mut s, 0, 60);
    let all = notes(&p);
    assert!(!has(&all, ": bed at the work: put down"), "{all:#?}");
}

/// Three wool of one colour held past the wood gather (a pickaxe held, the goal at its mining):
/// the bed's craft is begun all the same (race 47284158065: 4 of 24 bots held 3 to 6 and never
/// began one).
#[test]
fn three_wool_held_at_the_mining_begin_the_beds_craft() {
    let mut w = world(1_000);
    give(&mut w, 36, ItemKind::StonePickaxe, 1);
    give(&mut w, 37, ItemKind::WhiteWool, 3);
    give(&mut w, 38, ItemKind::OakPlanks, 8);
    give(&mut w, 39, ItemKind::CraftingTable, 1);
    let mut p = race_plan();
    let mut s = Server {
        night: false,
        yaw: 0.0,
        acts: Vec::new(),
    };
    run(&mut w, &mut p, &mut s, 0, 20);
    let all = notes(&p);
    assert!(
        has(&all, ": bed at the work: the bed's craft from wool held"),
        "{all:#?}"
    );
    assert!(has(&all, "bed: "), "{all:#?}");
    assert!(p.recover.spawn_bed.crafts >= 1);
}

/// The work's bed standing and three wool of one colour held: a second bed is made to carry
/// (issue 79, race 47524667413 shore: on the second night the work's bed had no way to it from
/// the mine, three brown wool held, and the night went to the hut).
#[test]
fn with_the_works_bed_standing_three_wool_make_a_second_bed_to_carry() {
    let mut w = world(1_000);
    give(&mut w, 36, ItemKind::StonePickaxe, 1);
    give(&mut w, 37, ItemKind::WhiteWool, 3);
    give(&mut w, 38, ItemKind::OakPlanks, 8);
    give(&mut w, 39, ItemKind::CraftingTable, 1);
    let mut p = race_plan();
    // The work's bed, standing where it was put down.
    for x in [20, 21] {
        w.step(&Event::Packet(S2c::BlockUpdate {
            pos: (x, 64, 0),
            state: state(BlockKind::WhiteBed),
        }));
    }
    p.recover.spawn_bed.at = Some(((20, 64, 0), (21, 64, 0)));
    let mut s = Server {
        night: false,
        yaw: 0.0,
        acts: Vec::new(),
    };
    run(&mut w, &mut p, &mut s, 0, 20);
    let all = notes(&p);
    assert!(
        has(&all, ": bed: a second bed to carry, from wool held"),
        "{all:#?}"
    );
    assert!(p.recover.spawn_bed.crafts >= 1);
}

/// A lone bed held by day at the work is carried, not put down: the night's bed sets the respawn
/// point where the dark finds the bot (issue 79: 4 of 5 beds put down by day, 3 with no way back
/// to them at night).
#[test]
fn a_lone_bed_is_carried_for_the_night() {
    let mut w = world(1_000);
    give(&mut w, 36, ItemKind::WhiteBed, 1);
    give(&mut w, 37, ItemKind::StonePickaxe, 1);
    let mut p = race_plan();
    let mut s = Server {
        night: false,
        yaw: 0.0,
        acts: Vec::new(),
    };
    run(&mut w, &mut p, &mut s, 0, 60);
    let all = notes(&p);
    assert!(!has(&all, ": bed at the work: put down at "), "{all:#?}");
    assert!(
        has(&all, ": bed at the work: a lone bed carried for the night"),
        "{all:#?}"
    );
    assert_eq!(bed::bed_held(&w), Some(ItemKind::WhiteBed));
}
