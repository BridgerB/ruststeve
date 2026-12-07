//! Issue 80 (docs/problems/pumpkin.md) on hand-built worlds, the pure planner with no ticks: the
//! End kit's pumpkin phase (a pumpkin seen with an exposed face walked to, sheared, the carved
//! pumpkin dug and picked up; an unexposed one never chosen), the head slot (the pumpkin on, the
//! iron helmet held and never put back over it), and the gaze guard's backstop count.

use data::{BlockKind, EntityKind, ItemKind};
use physics::Controls;
use plan::end_portal::{KitPhase, shears_first};
use plan::look::{self, Kept, count_spared, spared};
use plan::path::Cell;
use plan::{Aim, Plan, Task};
use protocol::S2c;
use protocol::slot::{Slot, Wear};
use sim::nether::{Stage, nether_type};
use world::{Act, Event, World};

fn table() -> std::sync::Arc<plan::make::Table> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let mut goals: plan::make::Goals =
        toml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    // These tests stand at typecraft's stairs (`[end_kit] way_up`): the off arm's path (fx-late).
    goals.end_kit.own_way = false;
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
        dimension: plan::stronghold::OVERWORLD.to_owned(),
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

/// The stairs' top of `[end_kit]` (1608, 63, -32): a floor whose top is y 63, air over it.
fn ground() -> Stage {
    Stage::over((1580, 1640), (-60, -4), 63, 100)
}

/// The bot by the stairs' top, in the kit's pumpkin phase.
fn in_phase() -> Plan {
    let mut p = Plan::with_table(Aim::Race, table());
    p.end_portal.begun = true;
    p.end_portal.phase = KitPhase::Pumpkin;
    p
}

fn whats(p: &Plan) -> Vec<String> {
    p.events.iter().map(|e| e.what.clone()).collect()
}

const FEET: [f64; 3] = [1608.5, 64.0, -31.5];

#[test]
fn a_seen_pumpkin_in_reach_is_sheared_on_its_face() {
    let c: Cell = (1611, 64, -32);
    let mut s = ground();
    s.set(c, BlockKind::Pumpkin);
    let mut w = load(&s, FEET);
    w.stage_reached = Some(world::stage::Stage::PortalRoom);
    give(&mut w, 0, ItemKind::Shears, 1);
    let mut p = in_phase();
    let t = p.end_portal_task(&w, 1);
    assert!(matches!(t, Some(Task::Idle)), "{t:?} {:#?}", whats(&p));
    let ev = whats(&p);
    assert!(
        ev.iter().any(|e| e == "pumpkin seen at (1611, 64, -32)"),
        "{ev:#?}"
    );
    assert!(ev.iter().any(|e| e.starts_with("shears made")), "{ev:#?}");
    let acts = p.take_acts();
    assert!(
        acts.iter().any(|a| matches!(
            a,
            Act::UseOn { pos, .. } if (pos.x, pos.y, pos.z) == c
        )),
        "{acts:?} {ev:#?}"
    );
    assert_eq!(p.end_portal.pumpkin_at, Some(c));
}

#[test]
fn a_seen_pumpkin_out_of_reach_is_walked_to() {
    let c: Cell = (1620, 64, -32);
    let mut s = ground();
    s.set(c, BlockKind::Pumpkin);
    let mut w = load(&s, FEET);
    w.stage_reached = Some(world::stage::Stage::PortalRoom);
    give(&mut w, 0, ItemKind::Shears, 1);
    let mut p = in_phase();
    let t = p.end_portal_task(&w, 1);
    assert!(
        matches!(t, Some(Task::Explore(_))),
        "{t:?} {:#?}",
        whats(&p)
    );
    assert!(
        whats(&p)
            .iter()
            .any(|e| e.starts_with("end kit: walk to the pumpkin at (1620, 64, -32)"))
    );
}

#[test]
fn the_carved_pumpkin_is_dug_then_its_pickup_ends_the_phase() {
    let c: Cell = (1611, 64, -32);
    let mut s = ground();
    s.set(c, BlockKind::CarvedPumpkin);
    let mut w = load(&s, FEET);
    w.stage_reached = Some(world::stage::Stage::PortalRoom);
    give(&mut w, 0, ItemKind::Shears, 1);
    let mut p = in_phase();
    p.end_portal.pumpkin_at = Some(c);
    let t = p.end_portal_task(&w, 1);
    assert!(matches!(t, Some(Task::ToLog(_))), "{t:?} {:#?}", whats(&p));
    let ev = whats(&p);
    assert!(
        ev.iter().any(|e| e == "pumpkin carved at (1611, 64, -32)"),
        "{ev:#?}"
    );
    // Picked up: the phase is over and the way down is next.
    give(&mut w, 1, ItemKind::CarvedPumpkin, 1);
    let _ = p.end_portal_task(&w, 2);
    let ev = whats(&p);
    assert!(
        ev.iter().any(|e| e == "carved pumpkin picked up"),
        "{ev:#?}"
    );
    assert!(
        ev.iter().any(|e| e == "end kit: pumpkin over, down next"),
        "{ev:#?}"
    );
    assert_ne!(p.end_portal.phase, KitPhase::Pumpkin);
}

#[test]
fn an_unexposed_pumpkin_is_never_chosen() {
    // Buried in the floor, every face against the floor's blocks: no sighting (no X-ray).
    let c: Cell = (1610, 60, -32);
    let mut s = ground();
    s.set(c, BlockKind::Pumpkin);
    let mut w = load(&s, FEET);
    w.stage_reached = Some(world::stage::Stage::PortalRoom);
    give(&mut w, 0, ItemKind::Shears, 1);
    let mut p = in_phase();
    let _ = p.end_portal_task(&w, 1);
    let ev = whats(&p);
    assert!(
        !ev.iter().any(|e| e.starts_with("pumpkin seen at")),
        "{ev:#?}"
    );
    assert_eq!(p.end_portal.pumpkin_at, None);
    assert!(p.end_portal.pumpkins_seen.is_empty());
}

#[test]
fn with_too_little_iron_the_phase_gives_up_with_a_note() {
    let mut s = ground();
    s.set((1611, 64, -32), BlockKind::Pumpkin);
    let mut w = load(&s, FEET);
    w.stage_reached = Some(world::stage::Stage::PortalRoom);
    give(&mut w, 0, ItemKind::IronIngot, 1);
    let mut p = in_phase();
    let _ = p.end_portal_task(&w, 1);
    let ev = whats(&p);
    assert!(
        ev.iter()
            .any(|e| e == "pumpkin given up: 1 iron held, the shears want 2"),
        "{ev:#?}"
    );
    assert_ne!(p.end_portal.phase, KitPhase::Pumpkin);
}

#[test]
fn the_end_kit_row_keeps_the_shears_iron_ahead_of_the_boots() {
    let t = table();
    let row = t.until("end-kit").unwrap();
    let out = shears_first(row);
    let names: Vec<String> = out.provides.iter().map(|(n, _)| format!("{n:?}")).collect();
    let at = |s: &str| names.iter().position(|n| n.contains(s)).unwrap();
    assert!(at("Shears") < at("IronBoots"), "{names:?}");
    assert_eq!(shears_first(&out).provides.len(), out.provides.len());
}

/// The bot on the way down, the helmet worn and a carved pumpkin held.
fn on_the_way_down() -> (World, Plan) {
    let w = load(&ground(), FEET);
    let mut p = Plan::with_table(Aim::Race, table());
    p.end_portal.begun = true;
    p.end_portal.phase = KitPhase::Down;
    (w, p)
}

#[test]
fn the_pumpkin_goes_on_and_the_helmet_is_held() {
    let (mut w, mut p) = on_the_way_down();
    w.inventory.slots.insert(5, (ItemKind::IronHelmet, 1));
    w.inventory.slots.insert(21, (ItemKind::CarvedPumpkin, 1));
    assert!(p.pumpkin_leg(&w));
    assert!(p.helmet_off(&w));
    // The helmet off first.
    assert!(p.pumpkin_head(&w, 1));
    let acts = p.take_acts();
    assert!(
        acts.contains(&Act::Click {
            slot: 5,
            button: 0,
            mode: 1
        }),
        "{acts:?}"
    );
    // The helmet in the pack, the head empty: never back on, the pumpkin goes on.
    w.inventory.slots.remove(&5);
    w.inventory.slots.insert(20, (ItemKind::IronHelmet, 1));
    assert_eq!(plan::unworn_armour(&w.inventory.slots), Some(20));
    assert_eq!(
        plan::unworn_armour_kept(&w.inventory.slots, p.helmet_off(&w)),
        None
    );
    assert!(p.pumpkin_head(&w, 30));
    let acts = p.take_acts();
    assert!(
        acts.contains(&Act::Click {
            slot: 21,
            button: 0,
            mode: 1
        }),
        "{acts:?}"
    );
    // Worn: noted once, nothing more clicked.
    w.inventory.slots.remove(&21);
    w.inventory.slots.insert(5, (ItemKind::CarvedPumpkin, 1));
    assert!(!p.pumpkin_head(&w, 60));
    assert!(!p.pumpkin_head(&w, 90));
    let worn = whats(&p)
        .iter()
        .filter(|e| *e == "pumpkin worn (helmet held)")
        .count();
    assert_eq!(worn, 1, "{:#?}", whats(&p));
    assert!(look::pumpkin_worn(&w));
}

/// Issue 80c: `pumpkin = false` is a real off. A pumpkin already worn (a wearer's snapshot)
/// comes off, noted, and the helmet is free to go back on; the switch on leaves it worn.
#[test]
fn the_switch_off_takes_a_worn_pumpkin_off() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let text = std::fs::read_to_string(path).unwrap();
    let off = text.replacen("\npumpkin = true\n", "\npumpkin = false\n", 1);
    let goals: plan::make::Goals = toml::from_str(&off).unwrap();
    assert!(!goals.end_kit.pumpkin);
    let (mut w, _) = on_the_way_down();
    let mut p = Plan::with_table(
        Aim::Race,
        std::sync::Arc::new(plan::make::Table::new(&goals).unwrap()),
    );
    p.end_portal.begun = true;
    p.end_portal.phase = KitPhase::Down;
    w.inventory.slots.insert(5, (ItemKind::CarvedPumpkin, 1));
    w.inventory.slots.insert(21, (ItemKind::IronHelmet, 1));
    assert!(!p.helmet_off(&w));
    assert!(p.pumpkin_head(&w, 1));
    let acts = p.take_acts();
    assert!(
        acts.contains(&Act::Click {
            slot: 5,
            button: 0,
            mode: 1
        }),
        "{acts:?}"
    );
    assert!(
        whats(&p)
            .iter()
            .any(|e| e == "pumpkin off: the switch is off"),
        "{:#?}",
        whats(&p)
    );
    // Off the head: the helmet goes on next, on the step's own call (the End's steps return
    // before `equip`), not before `equip`'s clock.
    w.inventory.slots.remove(&5);
    w.inventory.slots.insert(22, (ItemKind::CarvedPumpkin, 1));
    assert!(!look::pumpkin_worn(&w));
    assert_eq!(
        plan::unworn_armour_kept(&w.inventory.slots, p.helmet_off(&w)),
        Some(21)
    );
    assert!(!p.pumpkin_switch_off(&w, 10));
    assert!(p.pumpkin_switch_off(&w, 30));
    let acts = p.take_acts();
    assert!(
        acts.contains(&Act::Click {
            slot: 21,
            button: 0,
            mode: 1
        }),
        "{acts:?}"
    );
    assert!(
        whats(&p)
            .iter()
            .any(|e| e == "helmet on: the switch is off")
    );
    // The helmet worn: nothing more.
    w.inventory.slots.remove(&21);
    w.inventory.slots.insert(5, (ItemKind::IronHelmet, 1));
    assert!(!p.pumpkin_switch_off(&w, 60));
    assert!(!p.pumpkin_head(&w, 90));
    assert!(p.take_acts().is_empty());
}

/// The switch on: `pumpkin_switch_off` never touches a worn pumpkin.
#[test]
fn the_switch_on_leaves_the_pumpkin_worn() {
    let (mut w, mut p) = on_the_way_down();
    w.inventory.slots.insert(5, (ItemKind::CarvedPumpkin, 1));
    w.inventory.slots.insert(21, (ItemKind::IronHelmet, 1));
    assert!(!p.pumpkin_switch_off(&w, 100));
    assert!(p.take_acts().is_empty());
}

#[test]
fn before_the_way_down_the_helmet_stays_on() {
    let (mut w, mut p) = on_the_way_down();
    p.end_portal.phase = KitPhase::Pumpkin;
    w.inventory.slots.insert(5, (ItemKind::IronHelmet, 1));
    w.inventory.slots.insert(21, (ItemKind::CarvedPumpkin, 1));
    assert!(!p.pumpkin_leg(&w));
    assert!(!p.helmet_off(&w));
    assert!(!p.pumpkin_head(&w, 1));
    assert!(p.take_acts().is_empty());
}

fn enderman_world(feet: [f64; 3], at: [f64; 3]) -> World {
    let mut w = World::new();
    w.body = Some(physics::Body {
        pos: feet,
        ..physics::Body::default()
    });
    w.step(&Event::Packet(S2c::AddEntity {
        id: 41,
        uuid: [0; 16],
        kind: EntityKind::Enderman.id(),
        x: at[0],
        y: at[1],
        z: at[2],
        velocity: [0.0; 3],
    }));
    w
}

#[test]
fn with_the_pumpkin_on_the_guard_counts_rather_than_bends() {
    let feet = [0.5, 64.0, 0.5];
    let at = [10.5, 64.0, 0.5];
    let eye = [feet[0], feet[1] + physics::EYE_HEIGHT, feet[2]];
    let (yaw, pitch) = plan::walk::look_at(eye, [at[0], at[1] + look::ENDERMAN_EYE, at[2]]);
    let c = Controls {
        yaw,
        pitch: Some(pitch),
        ..Controls::default()
    };
    let mut w = enderman_world(feet, at);
    // Bare-headed: bent, nothing spared.
    let (bent, why) = look::keep_off(&w, c);
    assert_eq!(why, Some(41));
    assert_ne!(bent.pitch, c.pitch);
    assert_eq!(spared(&w, &c, None), None);
    // The pumpkin on: sent as asked, and counted as the stare it spared.
    w.inventory.slots.insert(5, (ItemKind::CarvedPumpkin, 1));
    let (sent, why) = look::keep_off(&w, c);
    assert_eq!(why, None);
    assert_eq!(sent, c);
    assert_eq!(spared(&w, &c, None), Some((41, Kept::Stare)));
}

#[test]
fn the_spared_count_notes_the_first_and_every_nth() {
    let mut counts = Vec::new();
    let noted: Vec<u64> = (0..2 * look::SPARED_NOTE_EVERY)
        .filter_map(|_| count_spared(&mut counts, 41))
        .collect();
    assert_eq!(
        noted,
        vec![1, look::SPARED_NOTE_EVERY, 2 * look::SPARED_NOTE_EVERY]
    );
    assert_eq!(
        count_spared(&mut counts, 7),
        Some(1),
        "a count per enderman"
    );
    assert_eq!(counts.len(), 2);
}

/// The armed pack (race 46164460791): three stone pickaxes, an iron sword, the iron boots worn,
/// one ingot, no raw iron; in the kit's row phase.
fn armed_row(s: &Stage) -> (World, Plan) {
    let mut w = load(s, FEET);
    w.stage_reached = Some(world::stage::Stage::PortalRoom);
    give(&mut w, 0, ItemKind::StonePickaxe, 1);
    give(&mut w, 1, ItemKind::StonePickaxe, 1);
    give(&mut w, 2, ItemKind::StonePickaxe, 1);
    give(&mut w, 3, ItemKind::IronSword, 1);
    give(&mut w, 4, ItemKind::IronIngot, 1);
    give(&mut w, 9, ItemKind::OakPlanks, 8);
    // Sticks held (the armed pack has 18): the row would craft them first otherwise (CI
    // 46172298175: "end kit: craft stick" was the only note).
    give(&mut w, 10, ItemKind::Stick, 18);
    w.inventory.slots.insert(8, (ItemKind::IronBoots, 1));
    let mut p = Plan::with_table(Aim::Race, table());
    p.end_portal.begun = true;
    p.end_portal.phase = KitPhase::Row;
    (w, p)
}

// >>> pumpkin (issue 80, wall 5): the shears' iron searched for on its own clock.
/// The armed row with the iron its first need: an exposed ore beside it, the smelt's table and
/// furnace at hand, fuel, and `mine-iron`'s spare pickaxe and sticks held.
fn shears_ready() -> (World, Plan) {
    let ore: Cell = (1614, 64, -32);
    let mut s = ground();
    s.set(ore, BlockKind::IronOre);
    // The smelt's table and furnace standing at hand and its fuel held, so the iron itself is the
    // row's first need (with none the row crafts, then places, its table first: CI 46182794550,
    // probe 46184705087).
    s.set((1607, 64, -31), BlockKind::CraftingTable);
    s.set((1607, 64, -33), BlockKind::Furnace);
    let (mut w, p) = armed_row(&s);
    give(&mut w, 11, ItemKind::Coal, 8);
    // `mine-iron` (config/goals.toml) holds one stone pickaxe and keeps a spare one and 24 sticks
    // beside the row's three: with fewer the row makes them first (a wooden pickaxe toward a
    // stone one, probes 46185274416 and 46185778771).
    give(&mut w, 12, ItemKind::StonePickaxe, 1);
    give(&mut w, 13, ItemKind::StonePickaxe, 1);
    give(&mut w, 14, ItemKind::Stick, 6);
    (w, p)
}

#[test]
fn with_one_iron_held_the_row_searches_for_the_shears_iron() {
    let (w, mut p) = shears_ready();
    let t = p.end_portal_task(&w, 1);
    let ev = whats(&p);
    // Race 46221362912 gave the pumpkin up with 1 iron; now the row's mine act runs the search.
    assert!(
        ev.iter()
            .any(|e| e == "end kit: iron search for the shears"),
        "{t:?} {ev:#?}"
    );
    assert!(t.is_some(), "{ev:#?}");
    assert!(!p.end_portal.shears_given_up, "{ev:#?}");
    assert_eq!(p.end_portal.shears_mine_from, Some(1));
}

#[test]
fn the_shears_iron_search_gives_up_on_its_clock() {
    let (w, mut p) = shears_ready();
    let clock = toml::from_str::<plan::make::Goals>(
        &std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../config/goals.toml"
        ))
        .unwrap(),
    )
    .unwrap()
    .end_kit
    .shears_mine_ticks;
    p.end_portal.shears_mine_from = Some(100);
    p.end_portal.since = 100;
    // Many failed tasks inside the search's clock do not end the row (wall 5).
    p.end_portal.fails = 40;
    let _ = p.end_portal_task(&w, clock);
    let _ = p.take_acts();
    assert_eq!(p.end_portal.phase, KitPhase::Row, "{:#?}", whats(&p));
    assert!(!p.end_portal.shears_given_up, "{:#?}", whats(&p));
    for tick in [clock + 120, clock + 140, clock + 160] {
        let _ = p.end_portal_task(&w, tick);
        let _ = p.take_acts();
        if p.end_portal.shears_given_up {
            break;
        }
    }
    let ev = whats(&p);
    assert!(p.end_portal.shears_given_up, "{ev:#?}");
    assert!(
        ev.iter()
            .any(|e| e.starts_with("pumpkin given up: the shears' iron not found in")),
        "{ev:#?}"
    );
}
// <<< pumpkin

#[test]
fn an_unexposed_ore_in_reach_is_never_mined_for_the_shears() {
    // Buried in the floor: every face against the floor's blocks.
    let mut s = ground();
    s.set((1612, 60, -32), BlockKind::IronOre);
    let (w, mut p) = armed_row(&s);
    for tick in 1..=6 {
        let _ = p.end_portal_task(&w, tick * 20);
        let _ = p.take_acts();
        if p.end_portal.phase != KitPhase::Row {
            break;
        }
    }
    let ev = whats(&p);
    // The search may cut stairs or a strip, but never goes for the buried ore itself.
    assert!(!ev.iter().any(|e| e.contains("(1612, 60, -32)")), "{ev:#?}");
}

/// Wall 5: a pickaxe broken in the search (4 held, the row's 3 and the search's 2 wanted) does
/// not send the row for wood (race 47498344030, both lanes); the search goes on, noted.
#[test]
fn a_broken_pickaxe_in_the_search_does_not_send_the_row_for_wood() {
    let (mut w, mut p) = shears_ready();
    // The spare broke: its slot now holds dirt.
    give(&mut w, 13, ItemKind::Dirt, 1);
    p.end_portal.shears_mine_from = Some(1);
    let _ = p.end_portal_task(&w, 200);
    let ev = whats(&p);
    assert!(
        ev.iter()
            .any(|e| e == "end kit: the shears' search first in the row"),
        "{ev:#?}"
    );
    assert!(
        ev.iter()
            .any(|e| e == "end kit: iron search for the shears"),
        "{ev:#?}"
    );
    assert!(
        !ev.iter().any(|e| e.starts_with("end kit: legs toward")),
        "{ev:#?}"
    );
}

/// Wall 5: with the shears still wanted, the row's clock stands still through the night (race
/// 47492421300: five lanes spent the row's 6,000 ticks in the hut and never searched), noted.
#[test]
fn the_rows_clock_stands_still_at_night_while_the_shears_are_wanted() {
    let (mut w, mut p) = shears_ready();
    // Day time 18,000: midnight.
    w.step(&Event::Packet(S2c::SetTime {
        game_time: 18_000,
        clocks: vec![protocol::ClockUpdate {
            clock: protocol::OVERWORLD_CLOCK,
            total_ticks: 18_000,
            partial_tick: 0.0,
            rate: 1.0,
        }],
    }));
    assert_eq!(w.is_night(), Some(true));
    p.end_portal.since = 100;
    p.end_portal.row_clock_at = 120;
    // A night's calls, 9,000 ticks past the row's 6,000: the clock stands still.
    for tick in (140..9_140).step_by(1_000) {
        let _ = p.end_portal_task(&w, tick);
        let _ = p.take_acts();
    }
    let ev = whats(&p);
    assert_eq!(p.end_portal.phase, KitPhase::Row, "{ev:#?}");
    assert!(
        p.end_portal.row_paused >= 8_000,
        "{}",
        p.end_portal.row_paused
    );
    assert_eq!(
        ev.iter()
            .filter(|e| *e == "end kit: the row's clock stands still for the night")
            .count(),
        1,
        "{ev:#?}"
    );
}
