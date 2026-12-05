//! Issue 79 (docs/problems/beds.md): the bed's pieces on hand-built worlds, a small stand-in for
//! the server between the planner's steps (its placing, its sleep and its refusals as the
//! 26.1.2 jar has them: ServerPlayer.startSleepInBed, BedBlock.getStateForPlacement).

use std::sync::Arc;

use data::{BlockKind, EntityKind, ItemKind};
use plan::bed::{self, BedRules};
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

/// Stone up to y 64 (four sections), air over it, chunks -4 to 4 of `dimension`; the bot at
/// (0.5, 64, 0.5), the clock at `day_time`.
fn world_in(dimension: &str, day_time: i64) -> World {
    let mut sections: Vec<Section> = (0..4).map(|_| section(BlockKind::Stone)).collect();
    sections.extend(std::iter::repeat_n(section(BlockKind::Air), 12));
    let col = Arc::new(Column { min_y: 0, sections });
    let mut w = World::new();
    w.step(&Event::Packet(S2c::Login {
        entity_id: 1,
        view_distance: 8,
        simulation_distance: 3,
        dimension_type: 0,
        dimension: dimension.to_owned(),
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

fn world(day_time: i64) -> World {
    world_in("minecraft:overworld", day_time)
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

/// The log aim (`--goal log`): its every choice is the wood gather, where the bed's day rows
/// are asked.
fn log_plan() -> plan::Plan {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let goals: plan::make::Goals = toml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    plan::Plan::with_table(
        plan::Aim::ReachLog { min_distance: 0.0 },
        Arc::new(plan::make::Table::new(&goals).unwrap()),
    )
}

fn notes(p: &plan::Plan) -> Vec<String> {
    p.events_since(0)
        .iter()
        .map(|e| format!("{}: {} ({})", e.tick, e.what, e.why))
        .collect()
}

fn add_mob(w: &mut World, id: i32, kind: EntityKind, at: [f64; 3]) {
    w.step(&Event::Packet(S2c::AddEntity {
        id,
        uuid: [id as u8; 16],
        kind: kind.id(),
        x: at[0],
        y: at[1],
        z: at[2],
        velocity: [0.0; 3],
    }));
}

fn say(w: &mut World, text: &str, overlay: bool) {
    w.step(&Event::Packet(S2c::SystemChat {
        text: text.to_owned(),
        overlay,
    }));
}

/// What the stand-in server does with the sleep: `players` on the level (the sleep count it
/// announces), a monster near refusing it.
struct Server {
    players: i32,
    refuse: Option<&'static str>,
    acts: Vec<Act>,
    /// The look the planner last sent (a bed faces it).
    yaw: f64,
}

impl Server {
    /// The planner's acts this step: a bed placed from the held slot (foot on the clicked face,
    /// head toward the look: the idle look is south), a bed used (asleep, the respawn point
    /// set, the count announced), a dig done at once with its drop in hand, a get-up.
    fn serve(&mut self, w: &mut World, p: &mut plan::Plan) {
        if let plan::Task::Dig(d) = &p.task {
            let c = d.target;
            let k = w.block_at(world::BlockPos::new(c.0, c.1, c.2));
            for cell in [c, (c.0, c.1, c.2 - 1)] {
                if bed::is_bed_block(w.block_at(world::BlockPos::new(cell.0, cell.1, cell.2))) {
                    w.step(&Event::Packet(S2c::BlockUpdate {
                        pos: cell,
                        state: state(BlockKind::Air),
                    }));
                }
            }
            // Any other block dug is air after (the bed's spot dug out).
            if !bed::is_bed_block(k) {
                w.step(&Event::Packet(S2c::BlockUpdate {
                    pos: c,
                    state: state(BlockKind::Air),
                }));
            }
            if let Some(item) = k.and_then(|k| ItemKind::from_name(k.name()?)) {
                give(w, 37, item, 1);
            }
            p.task = plan::Task::Idle;
        }
        for a in p.take_acts() {
            self.acts.push(a);
            // The world remembers what it sent (the block a use went to).
            w.step(&Event::Act(a));
            match a {
                Act::UseOn { pos, face } => {
                    let used = w.block_at(pos);
                    if bed::is_bed_block(used) {
                        if let Some(key) = self.refuse {
                            say(w, key, true);
                            continue;
                        }
                        say(w, "block.minecraft.set_spawn", false);
                        w.step(&Event::Packet(S2c::SetEntityData {
                            id: 1,
                            entries: vec![
                                (6, MetaValue::Pose(2)),
                                (14, MetaValue::BlockPos(Some((pos.x, pos.y, pos.z)))),
                            ],
                        }));
                        say(
                            w,
                            &format!("sleep.players_sleeping 1 {}", self.players),
                            true,
                        );
                        continue;
                    }
                    let Some((item, _)) = w.inventory.slots.get(&36).copied() else {
                        continue;
                    };
                    let Some(b) = item.name().and_then(BlockKind::from_name) else {
                        continue;
                    };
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

/// At night with a bed held on a flat stone field: placed south of a free 2x1 near the feet,
/// used, asleep, the respawn point set; no hut and no dig-in. Alone on the server the night is
/// skipped: the clock jumps to 0, the bot wakes, says so, and digs the bed back up.
#[test]
fn a_bed_held_at_night_is_placed_slept_in_and_picked_up_after_a_skip() {
    let mut w = world(13_000);
    give(&mut w, 36, ItemKind::WhiteBed, 1);
    let mut p = race_plan();
    let mut s = Server {
        players: 1,
        refuse: None,
        acts: Vec::new(),
        yaw: 0.0,
    };
    run(&mut w, &mut p, &mut s, 0, 40);
    let all = notes(&p);
    assert!(has(&all, ": bed: place WhiteBed at "), "{all:#?}");
    assert!(has(&all, ": bed: placed at "), "{all:#?}");
    assert!(has(&all, ": bed: use at "), "{all:#?}");
    assert!(
        all.iter()
            .any(|n| n.contains(": bed: asleep at Some(") && n.contains("respawn point set: (")),
        "{all:#?}"
    );
    assert!(
        !has(&all, "night: hut") && !has(&all, "night: dug in") && !has(&all, "night: no shelter"),
        "{all:#?}"
    );
    assert!(!s.acts.contains(&Act::LeaveBed), "{all:#?}");
    assert_eq!(p.beds.sleeps, 1);
    // The skip: the clock at the wake-up marker, the bot up.
    set_time(&mut w, 24_000);
    wake(&mut w);
    run(&mut w, &mut p, &mut s, 40, 20);
    let all = notes(&p);
    assert!(has(&all, ": bed: woke, the night skipped ("), "{all:#?}");
    assert!(has(&all, ": bed: picked up ("), "{all:#?}");
    assert_eq!(p.beds.skipped, 1);
    assert_eq!(p.beds.picked, 1);
    assert!(p.beds.placed.is_none());
    assert_eq!(bed::bed_held(&w), Some(ItemKind::WhiteBed), "{all:#?}");
}

/// A zombie seen within the server's 8 of the bed: no use sent, the bed given up tonight, and
/// the night's shelter (hut, dig-in or the wait) takes over.
#[test]
fn a_zombie_near_refuses_the_bed_and_the_shelter_takes_over() {
    let mut w = world(13_000);
    give(&mut w, 36, ItemKind::WhiteBed, 1);
    add_mob(&mut w, 50, EntityKind::Zombie, [4.5, 64.0, 2.5]);
    for _ in 0..64 {
        w.look_round();
    }
    let mut p = race_plan();
    let mut s = Server {
        players: 1,
        refuse: None,
        acts: Vec::new(),
        yaw: 0.0,
    };
    run(&mut w, &mut p, &mut s, 0, 40);
    let all = notes(&p);
    assert!(has(&all, ": bed: monsters near (1) ([50]"), "{all:#?}");
    assert!(has(&all, ": bed: none tonight (monsters near"), "{all:#?}");
    assert!(!has(&all, ": bed: use at "), "{all:#?}");
    assert!(has(&all, ": night: "), "{all:#?}");
    assert_eq!(p.beds.sleeps, 0);
}

/// The server's own refusal (a monster the bot never saw): read off the action bar, counted, the
/// bed given up tonight.
#[test]
fn the_servers_refusal_is_read_and_the_bed_given_up() {
    let mut w = world(13_000);
    give(&mut w, 36, ItemKind::WhiteBed, 1);
    let mut p = race_plan();
    let mut s = Server {
        players: 1,
        refuse: Some("block.minecraft.bed.not_safe"),
        acts: Vec::new(),
        yaw: 0.0,
    };
    run(&mut w, &mut p, &mut s, 0, 40);
    let all = notes(&p);
    assert!(
        has(&all, ": bed: refused (block.minecraft.bed.not_safe)"),
        "{all:#?}"
    );
    assert!(
        has(&all, ": bed: none tonight (block.minecraft.bed.not_safe"),
        "{all:#?}"
    );
    assert_eq!(p.beds.refusals, 1);
}

/// Fourteen bots on the level and one asleep: the server says the night will not pass, so the
/// bot gets up (STOP_SLEEPING) and shelters; the bed stays, and so does the respawn point.
#[test]
fn a_night_that_will_not_pass_gets_the_bot_up_to_shelter() {
    let mut w = world(13_000);
    give(&mut w, 36, ItemKind::WhiteBed, 1);
    let mut p = race_plan();
    let mut s = Server {
        players: 14,
        refuse: None,
        acts: Vec::new(),
        yaw: 0.0,
    };
    run(&mut w, &mut p, &mut s, 0, 40);
    let all = notes(&p);
    assert!(
        has(&all, ": bed: the night will not pass (1 of 14 asleep)"),
        "{all:#?}"
    );
    assert!(s.acts.contains(&Act::LeaveBed), "{all:#?}");
    assert!(has(&all, ": night: "), "{all:#?}");
    assert_eq!(p.beds.left, 1);
    assert!(p.beds.placed.is_some());
}

/// Before the dark (dusk near, 12,000) the bed is placed and waited by: no use until the bed
/// rule's 12,523.
#[test]
fn before_the_dark_the_bed_waits() {
    let mut w = world(12_000);
    give(&mut w, 36, ItemKind::WhiteBed, 1);
    let mut p = race_plan();
    let mut s = Server {
        players: 1,
        refuse: None,
        acts: Vec::new(),
        yaw: 0.0,
    };
    run(&mut w, &mut p, &mut s, 0, 40);
    let all = notes(&p);
    assert!(has(&all, ": bed: placed at "), "{all:#?}");
    assert!(!has(&all, ": bed: use at "), "{all:#?}");
}

/// In the Nether a bed is never placed (it explodes): the night's rows do not run there at all,
/// and `bed_wanted` is false.
#[test]
fn no_bed_in_the_nether() {
    let mut w = world_in("minecraft:the_nether", 13_000);
    give(&mut w, 36, ItemKind::WhiteBed, 1);
    let mut p = race_plan();
    let mut s = Server {
        players: 1,
        refuse: None,
        acts: Vec::new(),
        yaw: 0.0,
    };
    run(&mut w, &mut p, &mut s, 0, 20);
    let all = notes(&p);
    assert!(!has(&all, ": bed: "), "{all:#?}");
}

/// By day a white sheep seen is hunted for its wool; a sheared one is not.
#[test]
fn by_day_a_seen_unsheared_sheep_is_hunted_for_wool() {
    let rules = BedRules::compiled().unwrap();
    let mut w = world(1_000);
    add_mob(&mut w, 60, EntityKind::Sheep, [6.5, 64.0, 0.5]);
    add_mob(&mut w, 61, EntityKind::Sheep, [3.5, 64.0, 3.5]);
    w.step(&Event::Packet(S2c::SetEntityData {
        id: 60,
        entries: vec![(rules.wool_index, MetaValue::Byte(0))],
    }));
    w.step(&Event::Packet(S2c::SetEntityData {
        id: 61,
        entries: vec![(rules.wool_index, MetaValue::Byte(0x10 | 14))],
    }));
    for _ in 0..64 {
        w.look_round();
    }
    // Fed and food held: the hunt row (food) has no call on the sheep.
    give(&mut w, 40, ItemKind::Bread, 8);
    let e60 = w.entities.get(&60).unwrap();
    let e61 = w.entities.get(&61).unwrap();
    assert_eq!(bed::fleece(e60, &rules), Some((ItemKind::WhiteWool, false)));
    assert_eq!(bed::fleece(e61, &rules), Some((ItemKind::RedWool, true)));
    // A sheep never sent its wool byte holds the default: white, unsheared.
    add_mob(&mut w, 62, EntityKind::Sheep, [60.5, 64.0, 0.5]);
    assert_eq!(
        bed::fleece(w.entities.get(&62).unwrap(), &rules),
        Some((ItemKind::WhiteWool, false))
    );
    assert_eq!(
        bed::sheep_for_wool(&w, &rules, None, &[]),
        vec![(60, ItemKind::WhiteWool)]
    );
    let mut p = log_plan();
    let mut s = Server {
        players: 1,
        refuse: None,
        acts: Vec::new(),
        yaw: 0.0,
    };
    run(&mut w, &mut p, &mut s, 0, 3);
    let all = notes(&p);
    assert!(
        has(&all, ": bed: hunt sheep 60 for WhiteWool ("),
        "{all:#?}"
    );
    assert!(!has(&all, "hunt sheep 61"), "{all:#?}");
    assert_eq!(p.beds.wool_hunts, 1);
}

/// A food hunt of a sheep (nothing edible held) picks up the wool with the meat while a bed is
/// wanted (race 47515635226: four food kills of sheep, two wool, no bed).
#[test]
fn a_food_hunt_of_a_sheep_picks_up_its_wool_too() {
    let rules = BedRules::compiled().unwrap();
    let mut w = world(1_000);
    w.player.food = Some(20);
    add_mob(&mut w, 60, EntityKind::Sheep, [6.5, 64.0, 0.5]);
    w.step(&Event::Packet(S2c::SetEntityData {
        id: 60,
        entries: vec![(rules.wool_index, MetaValue::Byte(14))],
    }));
    for _ in 0..64 {
        w.look_round();
    }
    let mut p = race_plan();
    let mut s = Server {
        players: 1,
        refuse: None,
        acts: Vec::new(),
        yaw: 0.0,
    };
    run(&mut w, &mut p, &mut s, 0, 3);
    let all = notes(&p);
    assert!(
        has(
            &all,
            ": bed: the food hunt of sheep 60 picks up its RedWool too ("
        ),
        "{all:#?}"
    );
    assert_eq!(p.beds.food_wool, 1);
}

/// Three white wool and a log held by day: the needs planner's way to the bed begins (planks
/// first, no table near).
#[test]
fn three_wool_begin_the_beds_craft() {
    let mut w = world(1_000);
    give(&mut w, 37, ItemKind::WhiteWool, 3);
    give(&mut w, 38, ItemKind::OakLog, 2);
    let mut p = log_plan();
    let mut s = Server {
        players: 1,
        refuse: None,
        acts: Vec::new(),
        yaw: 0.0,
    };
    run(&mut w, &mut p, &mut s, 0, 3);
    let all = notes(&p);
    assert!(has(&all, ": bed: craft "), "{all:#?}");
    assert_eq!(p.beds.crafts, 1, "{all:#?}");
}

/// The jar's numbers as the planner reads them.
#[test]
fn the_rules_read_the_jar() {
    let r = BedRules::compiled().unwrap();
    assert_eq!((r.monster_reach_xz, r.monster_reach_y), (8.0, 5.0));
    assert_eq!((r.reach_xz, r.reach_y), (3.0, 2.0));
    assert!(!bed::sleep_time(12_522, &r));
    assert!(bed::sleep_time(12_523, &r));
    assert!(bed::sleep_time(23_477, &r));
    assert!(!bed::sleep_time(23_478, &r));
    assert!(bed::sleep_time(24_000 * 3 + 18_000, &r));
    assert_eq!(bed::bed_of(ItemKind::BlackWool), Some(ItemKind::BlackBed));
    assert!(bed::is_bed_block(Some(BlockKind::RedBed)));
    assert!(!bed::is_bed_block(Some(BlockKind::RedWool)));
}

/// The judge's switch (issue 79): on in the compiled file and when absent, off when said.
#[test]
fn the_beds_switch_reads_on_by_default_and_off_when_said() {
    assert!(BedRules::compiled().unwrap().enabled);
    assert!(bed::beds_on());
    let off = bed::BED_TOML.replace("enabled = true", "enabled = false");
    assert!(!BedRules::parse(&off).unwrap().enabled);
    let absent = bed::BED_TOML.replace("enabled = true", "");
    assert!(BedRules::parse(&absent).unwrap().enabled);
}

/// The server's sleep count, read off the action bar.
#[test]
fn the_sleep_count_is_read_off_the_action_bar() {
    let mut w = world(13_000);
    w.session.server_ticks = 10;
    say(&mut w, "sleep.players_sleeping 3 14", true);
    assert_eq!(bed::sleep_count(&w, 10), Some((3, 14)));
    assert_eq!(bed::sleep_count(&w, 11), None);
    w.session.server_ticks = 12;
    say(&mut w, "sleep.skipping_night", true);
    assert_eq!(bed::sleep_count(&w, 0), Some((1, 1)));
    say(&mut w, "block.minecraft.bed.no_sleep", true);
    assert_eq!(
        bed::bed_problem(&w, 12).as_deref(),
        Some("block.minecraft.bed.no_sleep")
    );
}

/// After a death, a respawn beside the bed that set the respawn point is counted at the bed; one
/// far from it is counted away (the world spawn).
#[test]
fn a_respawn_is_judged_against_the_bed() {
    let mut w = world(13_000);
    w.used_on = Some(world::BlockPos::new(-1, 64, 1));
    say(&mut w, "block.minecraft.set_spawn", false);
    let mut p = race_plan();
    p.revived(10, "zombie", 1);
    stand(&mut w, [0.5, 64.0, 2.5]);
    w.ticks = 11;
    let _ = p.step(&w);
    p.revived(20, "zombie", 2);
    stand(&mut w, [100.5, 64.0, 2.5]);
    w.ticks = 21;
    let _ = p.step(&w);
    let all = notes(&p);
    assert!(has(&all, ": bed: respawned at the bed ("), "{all:#?}");
    assert!(
        has(&all, ": bed: respawned away from the bed ("),
        "{all:#?}"
    );
    assert_eq!((p.beds.respawns_at_bed, p.beds.respawns_away), (1, 1));
}

/// Wool is no junk while a bed is wanted: three white wool and no bed keep every wool off the
/// junk list; with a bed held the keep rule's list is as it was.
#[test]
fn wool_is_kept_off_the_junk_list_while_a_bed_is_wanted() {
    let junk = vec![
        (ItemKind::Andesite, 0),
        (ItemKind::WhiteWool, 0),
        (ItemKind::GrayWool, 0),
    ];
    let mut w = world(1_000);
    give(&mut w, 37, ItemKind::WhiteWool, 3);
    let beds = bed::Beds::default();
    assert!(bed::wool_kept(&w, &beds));
    assert_eq!(bed::junk_without_wool(&junk), vec![(ItemKind::Andesite, 0)]);
    give(&mut w, 38, ItemKind::WhiteBed, 1);
    assert!(!bed::wool_kept(&w, &beds));
    let gave_up = bed::Beds {
        craft_noted: true,
        ..bed::Beds::default()
    };
    w.inventory.slots.remove(&38);
    assert!(!bed::wool_kept(&w, &gave_up));
}

/// Three wool and three planks with a table seen beside the bot: the bed is crafted at it.
#[test]
fn with_a_table_near_the_bed_is_crafted_at_it() {
    let mut w = world(1_000);
    w.step(&Event::Packet(S2c::BlockUpdate {
        pos: (2, 64, 0),
        state: state(BlockKind::CraftingTable),
    }));
    for _ in 0..64 {
        w.look_round();
    }
    give(&mut w, 37, ItemKind::WhiteWool, 3);
    give(&mut w, 38, ItemKind::OakPlanks, 3);
    let mut p = log_plan();
    let mut s = Server {
        players: 1,
        refuse: None,
        acts: Vec::new(),
        yaw: 0.0,
    };
    run(&mut w, &mut p, &mut s, 0, 3);
    let all = notes(&p);
    assert!(
        has(&all, ": bed: craft white_bed at the table (2, 64, 0)"),
        "{all:#?}"
    );
}

/// In a one-wide tunnel running east and west, the bed lies along it: facing east or west, the
/// look turned to it.
#[test]
fn in_a_one_wide_tunnel_the_bed_lies_along_it() {
    let rules = BedRules::compiled().unwrap();
    let mut w = world(13_000);
    for x in -6..=6 {
        for z in [-1, 1] {
            for y in 64..=65 {
                w.step(&Event::Packet(S2c::BlockUpdate {
                    pos: (x, y, z),
                    state: state(BlockKind::Stone),
                }));
            }
        }
    }
    let (foot, head, yaw) = bed::spot(&w, &rules).unwrap();
    assert_eq!(foot.2, 0);
    assert_eq!(head.2, 0);
    assert_eq!((head.0 - foot.0).abs(), 1);
    assert_eq!(bed::head_of(foot, bed::facing_of(yaw)), head);
}

/// Two light gray wool held and only a white sheep in sight: the white one is hunted (a rare
/// colour held is not a bed never made).
#[test]
fn with_no_sheep_of_the_colour_held_any_colour_is_hunted() {
    let rules = BedRules::compiled().unwrap();
    let mut w = world(1_000);
    add_mob(&mut w, 70, EntityKind::Sheep, [6.5, 64.0, 0.5]);
    for _ in 0..64 {
        w.look_round();
    }
    give(&mut w, 37, ItemKind::LightGrayWool, 2);
    give(&mut w, 40, ItemKind::Bread, 8);
    assert!(bed::sheep_for_wool(&w, &rules, Some(ItemKind::LightGrayWool), &[]).is_empty());
    let mut p = log_plan();
    let mut s = Server {
        players: 1,
        refuse: None,
        acts: Vec::new(),
        yaw: 0.0,
    };
    run(&mut w, &mut p, &mut s, 0, 3);
    let all = notes(&p);
    assert!(
        has(&all, ": bed: hunt sheep 70 for WhiteWool (0 of 3"),
        "{all:#?}"
    );
}

/// G4 wall 18 (typecraft race 47285061796 b03): three wool and no wood keep no table for the bed;
/// planks, or a log to cut them from, do.
#[test]
fn the_table_is_kept_for_the_bed_only_when_the_pack_makes_it() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let goals: plan::make::Goals = toml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let table = plan::make::Table::new(&goals).unwrap();
    let mut w = world(1_000);
    give(&mut w, 37, ItemKind::WhiteWool, 3);
    give(&mut w, 38, ItemKind::Stick, 20);
    give(&mut w, 39, ItemKind::Cobblestone, 64);
    assert!(!bed::bed_makeable(&table, &w));
    give(&mut w, 40, ItemKind::OakPlanks, 3);
    assert!(bed::bed_makeable(&table, &w));
    w.inventory.slots.remove(&40);
    give(&mut w, 40, ItemKind::SpruceLog, 1);
    assert!(bed::bed_makeable(&table, &w));
    w.inventory.slots.remove(&37);
    give(&mut w, 37, ItemKind::WhiteWool, 2);
    assert!(!bed::bed_makeable(&table, &w));
}

/// Three white wool and logs held at dusk, inside the margin, under the race plan: the bed's
/// craft begins at the goal's choice (issue 79: race 47536513722 shore held five wool at day
/// time 10,679 and had no bed by the dark).
#[test]
fn at_dusk_held_wool_is_crafted_into_the_bed_at_the_goals_choice() {
    let mut w = world(12_000);
    give(&mut w, 37, ItemKind::WhiteWool, 3);
    give(&mut w, 38, ItemKind::OakLog, 2);
    let mut p = race_plan();
    let mut s = Server {
        players: 1,
        refuse: None,
        acts: Vec::new(),
        yaw: 0.0,
    };
    run(&mut w, &mut p, &mut s, 0, 3);
    let all = notes(&p);
    assert!(
        has(&all, ": bed: the bed's step at the goal's choice ("),
        "{all:#?}"
    );
    assert!(has(&all, ": bed: craft "), "{all:#?}");
    assert!(p.beds.by_day >= 1, "{all:#?}");
}

/// The night's last try is the use: its answer, the sleep, is still read (race 47554360671
/// typecraft: the cap gave up on the use's own step and the hut's walk woke the bot).
#[test]
fn the_last_try_of_the_night_still_sleeps() {
    let rules = BedRules::compiled().unwrap();
    let mut w = world(13_000);
    give(&mut w, 36, ItemKind::WhiteBed, 1);
    let mut p = race_plan();
    p.beds.night = w.day_count();
    p.beds.tries = rules.tries - 2;
    let mut s = Server {
        players: 1,
        refuse: None,
        acts: Vec::new(),
        yaw: 0.0,
    };
    run(&mut w, &mut p, &mut s, 0, 40);
    let all = notes(&p);
    assert!(has(&all, ": bed: use at "), "{all:#?}");
    assert!(has(&all, ": bed: asleep at Some("), "{all:#?}");
    assert!(!has(&all, ": bed: none tonight ("), "{all:#?}");
    assert_eq!(p.beds.sleeps, 1);
}

/// A window left open at night (a craft that failed `StaleWindow`): the bed's settle closes it
/// and the bed is placed and slept in (race 47563644720 shore: idle the whole night behind it).
#[test]
fn a_window_left_open_is_closed_and_the_bed_slept_in() {
    let mut w = world(13_000);
    give(&mut w, 36, ItemKind::WhiteBed, 1);
    w.window = Some(world::Window {
        id: 3,
        menu: 12,
        size: 46,
        ..world::Window::default()
    });
    let mut p = race_plan();
    let mut s = Server {
        players: 1,
        refuse: None,
        acts: Vec::new(),
        yaw: 0.0,
    };
    run(&mut w, &mut p, &mut s, 0, 60);
    let all = notes(&p);
    assert!(has(&all, ": bed: a window left open closed ("), "{all:#?}");
    assert!(has(&all, ": bed: asleep at Some("), "{all:#?}");
    assert_eq!(p.beds.sleeps, 1);
}

/// At night in a one-cell shaft of stone (a mine's stairs): no 2x1 in reach, so the spot is dug
/// out beside the feet and the bed placed and slept in (races 47574056073 and 47574059023: two
/// beds held, no night slept, "no free 2x1 on solid floor in reach").
#[test]
fn with_no_spot_in_reach_one_is_dug_out_and_slept_in() {
    let mut w = world(13_000);
    for x in -4..=4 {
        for z in -4..=4 {
            for y in 64..=67 {
                if (x, z) == (0, 0) && y <= 65 {
                    continue;
                }
                w.step(&Event::Packet(S2c::BlockUpdate {
                    pos: (x, y, z),
                    state: state(BlockKind::Stone),
                }));
            }
        }
    }
    give(&mut w, 36, ItemKind::WhiteBed, 1);
    give(&mut w, 38, ItemKind::StonePickaxe, 1);
    let mut p = race_plan();
    let mut s = Server {
        players: 1,
        refuse: None,
        acts: Vec::new(),
        yaw: 0.0,
    };
    run(&mut w, &mut p, &mut s, 0, 120);
    let all = notes(&p);
    assert!(has(&all, ": bed: a spot dug out, "), "{all:#?}");
    assert!(has(&all, ": bed: asleep at Some("), "{all:#?}");
    assert!(
        p.beds.carved >= 1 && p.beds.carved <= bed::CARVE_DIGS,
        "{all:#?}"
    );
}
