//! Issue 82 (docs/problems/barter.md, brain/ruststeve/design/barter.md): the barter's rows on
//! hand-built Nether worlds. Gold counted; gold chosen only seen exposed and never with a piglin in
//! the anger box; the stand's site and shell; the boots on before the first throw (the feet slot
//! only) and the best boots back after; the throw, the pick-up, and the stops.

use std::sync::Arc;

use data::{BlockKind, EntityKind, ItemKind};
use plan::barter::{self, BarterRules, Gold, Stand};
use plan::give::How;
use plan::{Aim, Plan, Task, make};
use protocol::S2c;
use protocol::chunk::{Column, Paletted, Section};
use protocol::metadata::MetaValue;
use world::{Act, Event, World};

/// B, the bot's cell: the netherrack floor tops out at y 63.
const B: [i32; 3] = [8, 64, 8];
/// The stand's window faces east.
const DIR: [i32; 2] = [1, 0];
/// The piglin's id.
const PIGLIN: i32 = 50;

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

/// A Nether column: netherrack to y 63, air above.
fn column() -> Column {
    let mut sections = vec![section(BlockKind::Netherrack); 4];
    sections.extend(std::iter::repeat_n(section(BlockKind::Air), 12));
    Column { min_y: 0, sections }
}

fn table() -> Arc<make::Table> {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../config/goals.toml"
    ))
    .unwrap_or_default();
    let goals: make::Goals = toml::from_str(&text).unwrap_or_else(|e| panic!("goals.toml: {e}"));
    let mut t = make::Table::new(&goals).unwrap_or_else(|e| panic!("table: {e}"));
    // goals.toml has the barter off since #82 was parked; its rows are tested switched on.
    t.barter.enabled = true;
    // The stand's rows are tested with the stand on; goals.toml barters open (wall 16).
    t.barter.stand = true;
    Arc::new(t)
}

/// The goal table as goals.toml has it: the barter open, no stand (wall 16).
fn table_open() -> Arc<make::Table> {
    let mut t = (*table()).clone();
    t.barter.stand = false;
    Arc::new(t)
}

fn rules() -> BarterRules {
    table().barter.clone()
}

/// The goal table with `[barter] dig_gold` on (goals.toml's own since gen-seeded).
fn table_dig() -> Arc<make::Table> {
    let mut t = (*table()).clone();
    t.barter.dig_gold = true;
    Arc::new(t)
}

/// The goal table with `[barter] dig_gold` off: gold in hand only.
fn table_nodig() -> Arc<make::Table> {
    let mut t = (*table()).clone();
    t.barter.dig_gold = false;
    Arc::new(t)
}

fn floor_world(feet: [i32; 3]) -> World {
    let mut w = World::new();
    w.step(&Event::Packet(S2c::Login {
        entity_id: 1,
        view_distance: 8,
        simulation_distance: 3,
        dimension_type: 3,
        dimension: "minecraft:the_nether".to_owned(),
        game_type: 0,
    }));
    let col = Arc::new(column());
    for x in -3..=3 {
        for z in -3..=3 {
            w.step(&Event::Packet(S2c::LevelChunkWithLight {
                x,
                z,
                column: Arc::clone(&col),
            }));
        }
    }
    let pos = Stand::centre(feet);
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

fn set(w: &mut World, c: [i32; 3], k: BlockKind) {
    w.step(&Event::Packet(S2c::BlockUpdate {
        pos: (c[0], c[1], c[2]),
        state: state(k),
    }));
}

fn add(w: &mut World, id: i32, kind: EntityKind, at: [f64; 3]) {
    w.step(&Event::Packet(S2c::AddEntity {
        id,
        uuid: [0; 16],
        kind: kind.id(),
        x: at[0],
        y: at[1],
        z: at[2],
        velocity: [0.0; 3],
    }));
}

fn meta(w: &mut World, id: i32, entries: Vec<(u8, MetaValue)>) {
    w.step(&Event::Packet(S2c::SetEntityData { id, entries }));
}

/// The world with the stand at B, toward east, built of cobblestone, and a calm adult piglin at O.
fn built() -> (World, Stand) {
    let mut w = floor_world(B);
    let s = Stand::at(B, DIR);
    for c in s.shell() {
        set(&mut w, c, BlockKind::Cobblestone);
    }
    add(&mut w, PIGLIN, EntityKind::Piglin, Stand::centre(s.o));
    (w, s)
}

/// A planner in a barter at its built stand: three ingots in slot 20, golden boots worn.
fn trader(w: &mut World, s: Stand) -> Plan {
    w.inventory.slots.insert(20, (ItemKind::GoldIngot, 3));
    w.inventory
        .slots
        .insert(barter::FEET, (ItemKind::GoldenBoots, 1));
    let mut p = Plan::with_table(Aim::Race, table());
    p.barter.on = true;
    p.barter.started = Some(100);
    p.barter.starts = 1;
    p.barter.progress_at = 100;
    p.barter.stand = Some(s);
    p.barter.built = true;
    p
}

/// The give in hand: the piglin, the slot and how.
fn giving(p: &Plan) -> Option<(i32, i16, How)> {
    match &p.task {
        Task::Give(g) => Some((g.entity, g.slot, g.how)),
        _ => None,
    }
}

fn notes(p: &Plan) -> Vec<String> {
    p.events.iter().map(|e| e.what.clone()).collect()
}

fn noted(p: &Plan, prefix: &str) -> usize {
    notes(p).iter().filter(|n| n.starts_with(prefix)).count()
}

fn clicks(acts: &[Act]) -> Vec<(i16, i8, i32)> {
    acts.iter()
        .filter_map(|a| match a {
            Act::Click { slot, button, mode } => Some((*slot, *button, *mode)),
            _ => None,
        })
        .collect()
}

// --- gold counting ---

#[test]
fn gold_is_counted_in_ingots_nuggets_and_blocks() {
    let mut w = floor_world(B);
    w.inventory.slots.insert(20, (ItemKind::GoldIngot, 2));
    w.inventory.slots.insert(21, (ItemKind::GoldNugget, 20));
    w.inventory.slots.insert(22, (ItemKind::GoldBlock, 1));
    let g = Gold::held(&w);
    assert_eq!((g.ingots, g.nuggets, g.blocks), (2, 20, 1));
    // The recipes' own numbers: 9 nuggets an ingot, 9 ingots a block, 4 ingots the boots.
    assert_eq!(barter::nuggets_per_ingot(), 9);
    assert_eq!(barter::ingots_per_block(), 9);
    assert_eq!(barter::boots_ingots(), 4);
    assert_eq!(g.worth(), 2 + 9 + 2);
}

// --- the gold source: seen exposed only, never in a piglin's anger box ---

/// A world with nether gold ore at `ore` and a stone pickaxe held.
fn ore_world(ore: [i32; 3]) -> World {
    let mut w = floor_world(B);
    set(&mut w, ore, BlockKind::NetherGoldOre);
    w.inventory.slots.insert(36, (ItemKind::StonePickaxe, 1));
    w
}

#[test]
fn seen_gold_ore_is_chosen() {
    // In the floor's top, its upper face open to the air: seen.
    let ore = [12, 63, 8];
    let w = ore_world(ore);
    let s = barter::source(&w, &rules(), &[]).unwrap();
    assert_eq!(s.cell, ore);
    assert_eq!(s.kind, BlockKind::NetherGoldOre);
}

#[test]
fn unseen_gold_ore_is_never_chosen() {
    // Two below the floor's top: every face against netherrack, so never seen (no X-ray).
    let w = ore_world([12, 61, 8]);
    assert_eq!(barter::source(&w, &rules(), &[]), None);
    assert_eq!(barter::held_back(&w, &rules(), &[]), None);
}

#[test]
fn a_gold_dig_with_a_piglin_in_the_anger_box_is_never_chosen() {
    let ore = [12, 63, 8];
    let mut w = ore_world(ore);
    // 10 off and behind a wall: the anger needs no sight (probe 46182032410).
    for y in 64..=66 {
        for z in 4..=12 {
            set(&mut w, [16, y, z], BlockKind::Cobblestone);
        }
    }
    add(&mut w, PIGLIN, EntityKind::Piglin, [22.5, 64.0, 8.5]);
    assert_eq!(barter::source(&w, &rules(), &[]), None);
    let (s, id, _) = barter::held_back(&w, &rules(), &[]).unwrap();
    assert_eq!((s.cell, id), (ore, PIGLIN));
}

#[test]
fn a_piglin_out_of_the_box_lets_the_dig_go() {
    let ore = [12, 63, 8];
    let mut w = ore_world(ore);
    // 20 east of the ore's open face: past 16 plus the boxes.
    add(&mut w, PIGLIN, EntityKind::Piglin, [32.5, 64.0, 8.5]);
    assert_eq!(barter::source(&w, &rules(), &[]).map(|s| s.cell), Some(ore));
}

#[test]
fn a_gold_block_needs_an_iron_pickaxe() {
    let mut w = floor_world(B);
    set(&mut w, [12, 63, 8], BlockKind::GoldBlock);
    w.inventory.slots.insert(36, (ItemKind::StonePickaxe, 1));
    w.inventory.slots.insert(37, (ItemKind::IronPickaxe, 1));
    // Skipped with `gold_blocks` off; goals.toml has it on (the ruling: gold from bastions).
    let off = BarterRules {
        gold_blocks: false,
        ..rules()
    };
    assert_eq!(barter::source(&w, &off, &[]), None);
    let r = rules();
    assert!(r.gold_blocks);
    assert_eq!(
        barter::source(&w, &r, &[]).map(|s| s.kind),
        Some(BlockKind::GoldBlock)
    );
    w.inventory.slots.remove(&37);
    assert_eq!(barter::source(&w, &r, &[]), None);
}

#[test]
fn gold_past_the_ticks_an_ingot_is_never_walked_to() {
    let ore = [12, 63, 8];
    let w = ore_world(ore);
    let r = BarterRules {
        max_ticks_per_ingot: 10,
        ..rules()
    };
    assert_eq!(barter::source(&w, &r, &[]), None);
}

// --- the stand ---

#[test]
fn the_stand_is_a_window_a_piglin_cannot_stand_in() {
    let s = Stand::at(B, DIR);
    let shell = s.shell();
    assert_eq!(shell.len(), 12);
    // The sill is full, the window over it open, the roof over the window full: one cell high.
    assert!(shell.contains(&s.sill()));
    assert!(!shell.contains(&s.window()));
    assert!(shell.contains(&[s.m[0], s.m[1] + 2, s.m[2]]));
    // B two high and O two high stay open.
    for c in s.open() {
        assert!(!shell.contains(&c), "{c:?}");
    }
    assert_eq!(s.o, [10, 64, 8]);
}

#[test]
fn a_site_is_found_on_open_floor_toward_the_piglin() {
    let w = floor_world(B);
    let s = barter::site(&w, B, Some([20.5, 64.0, 8.5]), &[], &rules()).unwrap();
    assert_eq!(s.b, B);
    assert_eq!(s.dir, DIR);
    assert_eq!(barter::missing(&w, &s).len(), 11);
}

#[test]
fn a_site_near_a_repellent_is_refused() {
    let mut w = floor_world(B);
    let s = Stand::at(B, DIR);
    set(&mut w, [14, 64, 8], BlockKind::SoulLantern);
    let mut cells = plan::path::Cells::new(&w);
    assert_eq!(
        barter::refuse(&w, &mut cells, &s, &rules()),
        Some("a piglin repellent near O")
    );
}

#[test]
fn the_stand_is_built_from_b_and_noted() {
    let mut w = floor_world(B);
    w.inventory.slots.insert(36, (ItemKind::Cobblestone, 64));
    w.inventory.slots.insert(20, (ItemKind::GoldIngot, 3));
    w.inventory
        .slots
        .insert(barter::FEET, (ItemKind::GoldenBoots, 1));
    add(&mut w, PIGLIN, EntityKind::Piglin, [14.5, 64.0, 8.5]);
    let mut p = Plan::with_table(Aim::Race, table());
    p.barter.on = true;
    p.barter.started = Some(100);
    p.barter.progress_at = 100;
    p.barter_step(&w, 100);
    let acts = p.take_acts();
    assert!(
        acts.iter().any(|a| matches!(a, Act::UseOn { .. })),
        "{acts:?}"
    );
    assert_eq!(noted(&p, "barter stand site at"), 1);
    assert_eq!(noted(&p, "barter stand block at"), 1);
    // Every block in place: the stand is noted built.
    let s = p.barter.stand.unwrap();
    for c in s.shell() {
        set(&mut w, c, BlockKind::Cobblestone);
    }
    p.barter_step(&w, 120);
    assert!(p.barter.built);
    assert_eq!(noted(&p, "barter stand at"), 1, "{:?}", notes(&p));
}

// --- the throw and the pick-up ---

#[test]
fn a_calm_adult_piglin_by_o_is_given_one_ingot() {
    let (mut w, s) = built();
    let mut p = trader(&mut w, s);
    // The give begins and runs this tick (a right-click: the piglin is 2 off).
    assert_eq!(p.barter_step(&w, 200), None);
    assert_eq!(giving(&p), Some((PIGLIN, 20, How::Hand)));
    assert_eq!(noted(&p, "barter task give"), 1);
    // The give in flight lets the give task run.
    assert_eq!(p.barter_step(&w, 201), None);
    // The ingot leaves: the throw is counted and the admire waited for, looking out.
    w.inventory.slots.insert(20, (ItemKind::GoldIngot, 2));
    let c = p.barter_step(&w, 210).unwrap();
    assert!((c.yaw - s.out_yaw()).abs() < 1e-9);
    assert_eq!(p.barter.thrown, 1);
    assert_eq!(noted(&p, "barter gold thrown to piglin 50"), 1);
    // A pearl the piglin threw back is picked up and noted.
    add(&mut w, 60, EntityKind::Item, [8.5, 64.0, 8.5]);
    meta(
        &mut w,
        60,
        vec![(
            8,
            MetaValue::Item(protocol::slot::Slot::item(ItemKind::EnderPearl.id(), 2)),
        )],
    );
    w.pickups.push(world::Pickup {
        at_tick: 300,
        item_entity: 60,
        amount: 2,
    });
    w.item_takes.push((300, 60, 1));
    p.barter_step(&w, 330);
    assert_eq!(noted(&p, "barter got EnderPearl x2"), 1, "{:?}", notes(&p));
    assert_eq!(p.barter.pearls_got, 2);
    // No second give until the admire and the loot's flight are over.
    assert!(p.barter.given.is_some());
    // The give task ended when the ingot went (`give done`).
    p.task = Task::Idle;
    p.barter_step(&w, 210 + 119 + 30);
    assert_eq!(giving(&p), None);
    p.barter_step(&w, 210 + 119 + 41);
    assert_eq!(giving(&p), Some((PIGLIN, 20, How::Hand)), "{:?}", notes(&p));
}

#[test]
fn a_baby_an_admiring_piglin_or_none_gets_no_ingot() {
    // A baby.
    let (mut w, s) = built();
    meta(&mut w, PIGLIN, vec![(17, MetaValue::Bool(true))]);
    let mut p = trader(&mut w, s);
    p.barter_step(&w, 200);
    assert_eq!(giving(&p), None);
    // One admiring.
    let (mut w, s) = built();
    if let Some(e) = w.entities.get_mut(&PIGLIN) {
        e.equipment.insert(1, ItemKind::GoldIngot);
    }
    let mut p = trader(&mut w, s);
    p.barter_step(&w, 200);
    assert_eq!(giving(&p), None);
}

#[test]
fn a_give_left_held_is_dropped_again_then_given_up() {
    let (mut w, s) = built();
    let mut p = trader(&mut w, s);
    p.barter_step(&w, 200);
    assert!(giving(&p).is_some());
    let r = rules();
    // The give fails (`give failed: NotTaken`): its task ends, the ingot still held.
    p.task = Task::Idle;
    assert!(p.barter_step(&w, 220).is_some());
    p.barter_step(&w, 200 + r.give_wait + 1);
    assert_eq!(giving(&p).map(|g| g.2), Some(How::Drop));
    assert_eq!(noted(&p, "barter give again"), 1);
    p.task = Task::Idle;
    p.barter_step(&w, 200 + 2 * r.give_wait + 2);
    p.task = Task::Idle;
    p.barter_step(&w, 200 + 3 * r.give_wait + 3);
    assert!(!p.barter.on);
    assert_eq!(noted(&p, "barter end: throw"), 1, "{:?}", notes(&p));
}

// --- the boots: on before the first throw, the feet slot only; the best back after ---

#[test]
fn golden_boots_go_on_the_feet_before_the_first_throw() {
    let (mut w, s) = built();
    let mut p = trader(&mut w, s);
    w.inventory
        .slots
        .insert(barter::FEET, (ItemKind::IronBoots, 1));
    w.inventory.slots.insert(5, (ItemKind::IronHelmet, 1));
    w.inventory.slots.insert(21, (ItemKind::GoldenBoots, 1));
    // Pick the golden pair up.
    p.barter_step(&w, 200);
    let acts = p.take_acts();
    assert_eq!(clicks(&acts), vec![(21, 0, 0)]);
    assert_eq!(giving(&p), None);
    // On the feet; iron comes back on the cursor.
    w.inventory.slots.remove(&21);
    w.inventory.carried = Some((ItemKind::GoldenBoots, 1));
    p.barter_step(&w, 201);
    assert_eq!(clicks(&p.take_acts()), vec![(barter::FEET, 0, 0)]);
    assert_eq!(noted(&p, "barter boots on"), 1);
    assert_eq!(giving(&p), None);
    // The iron pair put down.
    w.inventory
        .slots
        .insert(barter::FEET, (ItemKind::GoldenBoots, 1));
    w.inventory.carried = Some((ItemKind::IronBoots, 1));
    p.barter_step(&w, 202);
    let down = clicks(&p.take_acts());
    assert_eq!(down.len(), 1);
    assert!(down[0].0 >= 9, "{down:?}");
    assert_eq!(giving(&p), None);
    // Then the throw.
    w.inventory
        .slots
        .insert(down[0].0, (ItemKind::IronBoots, 1));
    w.inventory.carried = None;
    p.barter_step(&w, 203);
    assert!(giving(&p).is_some());
    // The head was never clicked.
    assert_eq!(w.inventory.slots.get(&5), Some(&(ItemKind::IronHelmet, 1)));
}

#[test]
fn the_best_boots_go_back_on_after_the_barter() {
    let mut w = floor_world(B);
    w.inventory
        .slots
        .insert(barter::FEET, (ItemKind::GoldenBoots, 1));
    w.inventory.slots.insert(5, (ItemKind::IronHelmet, 1));
    w.inventory.slots.insert(22, (ItemKind::IronBoots, 1));
    let mut p = Plan::with_table(Aim::Race, table());
    p.barter.boots_ours = true;
    p.barter.ended = Some((100, "pearls held".to_owned()));
    p.barter.starts = 1;
    // No piglin near: iron picked up, onto the feet, the golden pair put down.
    p.barter_step(&w, 200);
    assert_eq!(clicks(&p.take_acts()), vec![(22, 0, 0)]);
    w.inventory.slots.remove(&22);
    w.inventory.carried = Some((ItemKind::IronBoots, 1));
    p.barter_step(&w, 201);
    assert_eq!(clicks(&p.take_acts()), vec![(barter::FEET, 0, 0)]);
    assert_eq!(noted(&p, "barter boots off"), 1);
    w.inventory
        .slots
        .insert(barter::FEET, (ItemKind::IronBoots, 1));
    w.inventory.carried = Some((ItemKind::GoldenBoots, 1));
    p.barter_step(&w, 202);
    let down = clicks(&p.take_acts());
    assert_eq!(down.len(), 1);
    assert!(down[0].0 >= 9 && down[0].0 != 5, "{down:?}");
    // Done: nothing more.
    w.inventory
        .slots
        .insert(down[0].0, (ItemKind::GoldenBoots, 1));
    w.inventory.carried = None;
    assert_eq!(p.barter_step(&w, 203), None);
    assert!(!p.barter.boots_ours);
    assert_eq!(w.inventory.slots.get(&5), Some(&(ItemKind::IronHelmet, 1)));
}

#[test]
fn golden_boots_stay_on_while_a_piglin_is_near() {
    let (mut w, _) = built();
    w.inventory
        .slots
        .insert(barter::FEET, (ItemKind::GoldenBoots, 1));
    w.inventory.slots.insert(22, (ItemKind::IronBoots, 1));
    let mut p = Plan::with_table(Aim::Race, table());
    p.barter.boots_ours = true;
    p.barter.ended = Some((100, "pearls held".to_owned()));
    p.barter.starts = 3;
    assert_eq!(p.barter_step(&w, 200), None);
    assert!(clicks(&p.take_acts()).is_empty());
}

// --- the stops and the hand-back ---

#[test]
fn the_barter_ends_at_the_pearls_goal() {
    let (mut w, s) = built();
    let mut p = trader(&mut w, s);
    w.inventory.slots.insert(30, (ItemKind::EnderPearl, 12));
    p.barter_step(&w, 200);
    assert!(!p.barter.on);
    assert_eq!(noted(&p, "barter end: done"), 1);
    // Handed back: the hunt's rows run (nothing from the barter).
    assert_eq!(p.barter_step(&w, 201), None);
}

#[test]
fn the_barter_ends_on_a_stall() {
    let (mut w, s) = built();
    let mut p = trader(&mut w, s);
    let r = rules();
    p.barter_step(&w, 100 + r.stall_ticks + 1);
    assert!(!p.barter.on);
    assert_eq!(noted(&p, "barter end: stall"), 1);
}

#[test]
fn the_barter_ends_at_danger_health_or_a_brute_in_sight() {
    let (mut w, s) = built();
    let mut p = trader(&mut w, s);
    w.player.health = Some(6.0);
    p.barter_step(&w, 200);
    assert_eq!(noted(&p, "barter end: danger"), 1);
    let (mut w, s) = built();
    add(&mut w, 51, EntityKind::PiglinBrute, [12.5, 64.0, 8.5]);
    let mut p = trader(&mut w, s);
    p.barter_step(&w, 200);
    assert_eq!(noted(&p, "barter end: danger"), 1);
    assert_eq!(giving(&p), None);
}

#[test]
fn the_barter_ends_when_the_gold_is_out() {
    let (mut w, s) = built();
    let mut p = trader(&mut w, s);
    w.inventory.slots.remove(&20);
    p.barter_step(&w, 200);
    assert!(!p.barter.on);
    assert_eq!(noted(&p, "barter end: out"), 1);
}

#[test]
fn a_barter_starts_with_gold_and_a_calm_piglin_near() {
    let (mut w, _) = built();
    w.inventory.slots.insert(20, (ItemKind::GoldIngot, 3));
    w.inventory
        .slots
        .insert(barter::FEET, (ItemKind::GoldenBoots, 1));
    let mut p = Plan::with_table(Aim::Race, table());
    // Wall 14: a stand left from an earlier barter, far off, is dropped at the start.
    p.barter.stand = Some(Stand {
        b: [8, 64, 128],
        m: [9, 64, 128],
        o: [10, 64, 128],
        dir: [1, 0],
    });
    p.barter.built = true;
    p.barter.stand_blocks = 9;
    p.barter_step(&w, 100);
    assert!(p.barter.on);
    assert_eq!(noted(&p, "barter start"), 1);
    assert_eq!(
        noted(&p, "barter stand of the last barter dropped"),
        1,
        "{:?}",
        notes(&p)
    );
    assert!(
        p.barter.stand.is_none_or(|s| s.b[2] != 128),
        "{:?}",
        p.barter.stand
    );
    // No gold and none seen: no start, and the note says why, once a note_every.
    let (w, _) = built();
    let mut p = Plan::with_table(Aim::Race, table());
    p.barter_step(&w, 100);
    assert!(!p.barter.on);
    assert_eq!(noted(&p, "barter not started: gold short"), 1);
    p.barter_step(&w, 101);
    assert_eq!(noted(&p, "barter not started: gold short"), 1);
}

/// The sight rule (#102): a calm piglin sealed in the rock under the floor is never a partner,
/// and is noted once as out of sight; the same piglin on the floor starts the barter.
#[test]
fn a_piglin_out_of_sight_never_starts_a_barter() {
    let mut w = floor_world(B);
    w.inventory.slots.insert(20, (ItemKind::GoldIngot, 3));
    w.inventory
        .slots
        .insert(barter::FEET, (ItemKind::GoldenBoots, 1));
    // A two-high pocket 4 east and 6 down, netherrack on every side.
    set(&mut w, [12, 58, 8], BlockKind::Air);
    set(&mut w, [12, 59, 8], BlockKind::Air);
    add(
        &mut w,
        PIGLIN,
        EntityKind::Piglin,
        Stand::centre([12, 58, 8]),
    );
    let mut p = Plan::with_table(Aim::Race, table());
    p.barter_step(&w, 100);
    assert!(!p.barter.on);
    assert_eq!(noted(&p, "not in sight, never a target: Piglin 50"), 1);
    p.barter_step(&w, 120);
    assert_eq!(noted(&p, "not in sight, never a target: Piglin 50"), 1);
    // The same piglin on the floor, 4 east in the open: seen, the barter starts.
    let mut w = floor_world(B);
    w.inventory.slots.insert(20, (ItemKind::GoldIngot, 3));
    w.inventory
        .slots
        .insert(barter::FEET, (ItemKind::GoldenBoots, 1));
    add(
        &mut w,
        PIGLIN,
        EntityKind::Piglin,
        Stand::centre([12, 64, 8]),
    );
    let mut p = Plan::with_table(Aim::Race, table());
    p.barter_step(&w, 100);
    assert!(p.barter.on);
    assert_eq!(noted(&p, "not in sight"), 0);
}

// --- the gold dig ---

#[test]
fn a_gold_dig_stops_when_a_piglin_comes_into_the_box() {
    let ore = [10, 63, 8];
    let mut w = ore_world(ore);
    w.inventory
        .slots
        .insert(barter::FEET, (ItemKind::GoldenBoots, 1));
    w.inventory.slots.insert(23, (ItemKind::CraftingTable, 1));
    let mut p = Plan::with_table(Aim::Race, table_dig());
    p.barter.on = true;
    p.barter.started = Some(100);
    p.barter.progress_at = 100;
    p.barter_step(&w, 100);
    assert_eq!(p.barter.dig.map(|d| d.0), Some(ore));
    assert!(noted(&p, "barter task dig") == 1, "{:?}", notes(&p));
    // A piglin walks into the box mid-dig: the dig stops before the block breaks.
    add(&mut w, PIGLIN, EntityKind::Piglin, [20.5, 64.0, 8.5]);
    p.barter_step(&w, 101);
    assert_eq!(noted(&p, "barter dig held at"), 1, "{:?}", notes(&p));
    assert_eq!(p.barter.dig, None);
    assert!(p.barter.source_refused.contains(&ore));
}

#[test]
fn a_gold_dig_done_is_noted_mined() {
    let ore = [10, 63, 8];
    let mut w = ore_world(ore);
    w.inventory.slots.insert(23, (ItemKind::CraftingTable, 1));
    let mut p = Plan::with_table(Aim::Race, table_dig());
    p.barter.on = true;
    p.barter.started = Some(100);
    p.barter.progress_at = 100;
    p.barter_step(&w, 100);
    assert!(p.barter.dig.is_some());
    set(&mut w, ore, BlockKind::Air);
    w.inventory.slots.insert(21, (ItemKind::GoldNugget, 4));
    p.barter_step(&w, 140);
    assert_eq!(
        noted(&p, "barter gold mined NetherGoldOre"),
        1,
        "{:?}",
        notes(&p)
    );
    assert_eq!(p.barter.mined, 1);
}

#[test]
fn barter_rules_read_from_goals_toml() {
    let r = rules();
    assert_eq!(r.admire_ticks, 119);
    assert_eq!(r.anger_radius, 16.0);
    assert_eq!(r.gold_radius, 64.0);
    assert_eq!(r.gold_dy, 8);
    assert!(r.gold_blocks);
    assert!(r.bastion);
    assert!(r.max_ticks_per_ingot > 0);
}

#[test]
fn feet_step_never_clicks_the_head() {
    let mut w = floor_world(B);
    w.inventory.slots.insert(5, (ItemKind::GoldenHelmet, 1));
    w.inventory.slots.insert(21, (ItemKind::GoldenBoots, 1));
    // Bare feet: a quick move of the boots, which the server puts on the feet.
    assert_eq!(
        barter::feet_step(&w, ItemKind::GoldenBoots),
        barter::Feet::Click {
            slot: 21,
            button: 0,
            mode: 1
        }
    );
}

// --- the census's gates (82-jar, probes 46181770684 and 46182212010) ---

#[test]
fn a_clump_of_ore_shares_its_walk() {
    // One ore 40 off is too dear alone; four together are not.
    let far = [48, 63, 8];
    let w = ore_world(far);
    assert_eq!(barter::source(&w, &rules(), &[]), None);
    let mut w = ore_world(far);
    for c in [
        [49, 63, 8],
        [48, 63, 9],
        [49, 63, 9],
        [47, 63, 8],
        [48, 63, 7],
    ] {
        set(&mut w, c, BlockKind::NetherGoldOre);
    }
    let r = rules();
    let s = barter::source(&w, &r, &[]).unwrap();
    assert!(s.ticks_per_ingot <= r.max_ticks_per_ingot, "{s:?}");
    let sv = barter::survey(&w, &r, &barter::seen_gold(&w, &r), &[]);
    assert_eq!(sv.cheap, 6);
    assert_eq!(sv.ingots(&r), 2);
}

#[test]
fn gold_out_of_the_height_band_is_not_seen() {
    let mut w = ore_world([12, 63, 8]);
    set(&mut w, [12, 63, 8], BlockKind::Netherrack);
    // 10 over the feet, on a pillar's top face: past gold_dy 8.
    set(&mut w, [12, 74, 8], BlockKind::NetherGoldOre);
    assert!(barter::seen_gold(&w, &rules()).is_empty());
}

#[test]
fn no_table_held_near_or_makeable_starts_no_barter_and_says_so() {
    // rods_7's bots: six nuggets, stone pickaxes, no table, no wood.
    let ore = [12, 63, 8];
    let mut w = ore_world(ore);
    w.inventory.slots.insert(21, (ItemKind::GoldNugget, 6));
    add(&mut w, PIGLIN, EntityKind::Piglin, [20.5, 64.0, 8.5]);
    let mut p = Plan::with_table(Aim::Race, table());
    p.barter_step(&w, 100);
    assert!(!p.barter.on);
    assert_eq!(noted(&p, "barter end: no table"), 1, "{:?}", notes(&p));
    // In a barter, the same ends it.
    let mut p = Plan::with_table(Aim::Race, table());
    p.barter.on = true;
    p.barter.started = Some(100);
    p.barter.progress_at = 100;
    p.barter_step(&w, 100);
    assert!(!p.barter.on);
    assert_eq!(noted(&p, "barter end: out"), 1, "{:?}", notes(&p));
}

#[test]
fn a_table_is_made_from_planks_or_a_log() {
    let mut w = floor_world(B);
    w.inventory.slots.insert(21, (ItemKind::BirchLog, 3));
    assert!(barter::table_recipe(&w).is_some_and(|r| r.result == ItemKind::BirchPlanks));
    w.inventory.slots.insert(22, (ItemKind::BirchPlanks, 4));
    assert_eq!(
        barter::table_recipe(&w).map(|r| r.id),
        Some("crafting_table")
    );
    let w = floor_world(B);
    assert_eq!(barter::table_recipe(&w), None);
}

#[test]
fn the_boots_wait_for_gold_enough_for_three_trades() {
    // Four ingots make the boots and leave no throw: no start.
    let (mut w, _) = built();
    w.inventory.slots.insert(20, (ItemKind::GoldIngot, 4));
    w.inventory.slots.insert(23, (ItemKind::CraftingTable, 1));
    let mut p = Plan::with_table(Aim::Race, table());
    p.barter_step(&w, 100);
    assert!(!p.barter.on);
    // Seven: the boots and three throws.
    w.inventory.slots.insert(20, (ItemKind::GoldIngot, 7));
    let mut p = Plan::with_table(Aim::Race, table());
    p.barter_step(&w, 100);
    assert!(p.barter.on, "{:?}", notes(&p));
}

#[test]
fn the_pickaxe_reserve_holds_the_dig() {
    let ore = [10, 63, 8];
    let mut w = ore_world(ore);
    w.inventory
        .slots
        .insert(barter::FEET, (ItemKind::GoldenBoots, 1));
    w.inventory.slots.insert(23, (ItemKind::CraftingTable, 1));
    // A stone pickaxe with 40 uses left, under the reserve.
    w.inventory.wear.insert(
        36,
        protocol::slot::Wear {
            damage: Some(91),
            max_damage: Some(131),
        },
    );
    let mut p = Plan::with_table(Aim::Race, table_dig());
    p.barter.on = true;
    p.barter.started = Some(100);
    p.barter.progress_at = 100;
    p.barter_step(&w, 100);
    assert_eq!(p.barter.dig, None);
    assert_eq!(
        noted(&p, "barter dig held: pickaxe reserve"),
        1,
        "{:?}",
        notes(&p)
    );
}

#[test]
fn no_partner_by_o_ends_the_wait() {
    let (mut w, s) = built();
    let mut p = trader(&mut w, s);
    // The piglin walks off, out of give_reach of O.
    w.step(&Event::Packet(S2c::RemoveEntities { ids: vec![PIGLIN] }));
    let r = rules();
    p.barter_step(&w, 100 + r.partner_wait + 1);
    assert!(!p.barter.on);
    assert_eq!(noted(&p, "barter end: wait"), 1, "{:?}", notes(&p));
}

#[test]
fn gold_ore_beside_a_sealed_air_pocket_is_never_chosen() {
    // A pocket of air shut in the netherrack, never seen and never walked: the ore beside it has
    // an "exposed" face by the old rule (a face next to any air); no source of gen-xray's sees it.
    let mut w = floor_world(B);
    w.inventory.slots.insert(36, (ItemKind::StonePickaxe, 1));
    set(&mut w, [12, 57, 8], BlockKind::Air);
    set(&mut w, [12, 58, 8], BlockKind::NetherGoldOre);
    assert!(barter::seen_gold(&w, &rules()).is_empty());
    assert_eq!(barter::source(&w, &rules(), &[]), None);
}

#[test]
fn with_dig_gold_off_only_gold_in_hand_is_traded() {
    // The switch off: an ore in view is never walked to.
    let ore = [10, 63, 8];
    let mut w = ore_world(ore);
    w.inventory
        .slots
        .insert(barter::FEET, (ItemKind::GoldenBoots, 1));
    w.inventory.slots.insert(23, (ItemKind::CraftingTable, 1));
    add(&mut w, PIGLIN, EntityKind::Piglin, [14.5, 64.0, 8.5]);
    assert!(
        rules().dig_gold,
        "goals.toml digs seen gold since gen-seeded"
    );
    let mut p = Plan::with_table(Aim::Race, table_nodig());
    p.barter_step(&w, 100);
    assert!(!p.barter.on);
    // In a barter with no gold in hand, it ends and says why.
    p.barter.on = true;
    p.barter.started = Some(100);
    p.barter.progress_at = 100;
    p.barter_step(&w, 101);
    assert!(!p.barter.on);
    assert_eq!(p.barter.dig, None);
    assert!(
        p.events
            .iter()
            .any(|e| e.what == "barter end: out" && e.why.starts_with("no gold in hand, dig off")),
        "{:?}",
        notes(&p)
    );
    // Gold in hand is traded as before.
    w.inventory.slots.insert(20, (ItemKind::GoldIngot, 2));
    let mut p = Plan::with_table(Aim::Race, table_nodig());
    p.barter_step(&w, 5000);
    assert!(p.barter.on, "{:?}", notes(&p));
}

#[test]
fn a_gold_cell_walked_to_three_times_is_dropped() {
    let ore = [20, 63, 8];
    let mut w = ore_world(ore);
    w.inventory.slots.insert(23, (ItemKind::CraftingTable, 1));
    let mut p = Plan::with_table(Aim::Race, table_dig());
    p.barter.on = true;
    p.barter.started = Some(100);
    p.barter.progress_at = 100;
    p.barter.approaches.insert(ore, 3);
    p.barter_step(&w, 100);
    assert_eq!(
        noted(&p, "barter gold dropped at [20, 63, 8]"),
        1,
        "{:?}",
        notes(&p)
    );
    assert!(p.barter.source_refused.contains(&ore));
}

// --- the defend's barter block: a calm piglin is no foe with gold worn ---

fn survival() -> make::SurvivalRules {
    table().survival.clone()
}

/// A piglin 2 off the bot, calm or aggressive (Mob flags bit 4 at index 15).
fn piglin_by(kind: EntityKind, aggressive: bool) -> World {
    let mut w = floor_world(B);
    add(&mut w, PIGLIN, kind, [10.5, 64.0, 8.5]);
    if aggressive {
        meta(&mut w, PIGLIN, vec![(15, MetaValue::Byte(4))]);
    }
    w
}

#[test]
fn a_calm_piglin_with_gold_worn_is_no_foe() {
    let mut w = piglin_by(EntityKind::Piglin, false);
    w.inventory
        .slots
        .insert(barter::FEET, (ItemKind::GoldenBoots, 1));
    assert_eq!(plan::defend::foe(&w, &survival(), &[]), None);
    // Noted once for that piglin.
    let mut p = Plan::with_table(Aim::Race, table());
    p.barter.starts = 3;
    p.barter_step(&w, 100);
    p.barter_step(&w, 101);
    assert_eq!(
        noted(&p, "defend: piglin calm, gold worn"),
        1,
        "{:?}",
        notes(&p)
    );
}

#[test]
fn an_aggressive_piglin_is_a_foe_with_gold_worn() {
    let mut w = piglin_by(EntityKind::Piglin, true);
    w.inventory
        .slots
        .insert(barter::FEET, (ItemKind::GoldenBoots, 1));
    assert_eq!(
        plan::defend::foe(&w, &survival(), &[]),
        Some((PIGLIN, EntityKind::Piglin))
    );
}

#[test]
fn a_brute_is_always_a_foe() {
    let mut w = piglin_by(EntityKind::PiglinBrute, false);
    w.inventory
        .slots
        .insert(barter::FEET, (ItemKind::GoldenBoots, 1));
    assert_eq!(
        plan::defend::foe(&w, &survival(), &[]),
        Some((PIGLIN, EntityKind::PiglinBrute))
    );
}

#[test]
fn a_calm_piglin_with_no_gold_worn_is_a_foe() {
    let mut w = piglin_by(EntityKind::Piglin, false);
    w.inventory
        .slots
        .insert(barter::FEET, (ItemKind::IronBoots, 1));
    assert_eq!(
        plan::defend::foe(&w, &survival(), &[]),
        Some((PIGLIN, EntityKind::Piglin))
    );
}

// --- end to end, through Plan::step (the lead's hook: barter_step ahead of pearls_step) ---

#[test]
fn with_dig_off_and_no_gold_the_hunt_runs() {
    let mut w = floor_world(B);
    w.inventory.slots.insert(36, (ItemKind::IronSword, 1));
    w.inventory.slots.insert(37, (ItemKind::Cobblestone, 64));
    // A calm piglin 10 off: within start_near, out of defend_radius.
    add(&mut w, PIGLIN, EntityKind::Piglin, [18.5, 64.0, 8.5]);
    let mut p = Plan::with_table(Aim::Race, table());
    p.ender.left = true;
    p.ender.phase = plan::endermen::EnderPhase::Hunt;
    p.base.over = true;
    w.ticks = 100;
    p.step(&w);
    assert!(!p.barter.on);
    assert!(p.pearls.started, "the hunt's rows ran: {:?}", notes(&p));
    // The one barter note is why it did not start.
    assert!(
        notes(&p)
            .iter()
            .all(|n| !n.starts_with("barter") || n == "barter not started: gold short"),
        "{:?}",
        notes(&p)
    );
    assert_eq!(noted(&p, "barter not started: gold short"), 1);
}

#[test]
fn boots_are_made_and_worn_then_an_ingot_is_given() {
    let (mut w, s) = built();
    // The piglin 20 off first: with no gold on it is a foe within defend_radius.
    if let Some(e) = w.entities.get_mut(&PIGLIN) {
        e.pos = [28.5, 64.0, 8.5];
    }
    // Seven ingots (the boots' four and three throws) and a table beside the stand.
    w.inventory.slots.insert(20, (ItemKind::GoldIngot, 7));
    set(&mut w, [5, 64, 8], BlockKind::CraftingTable);
    let mut p = Plan::with_table(Aim::Race, table());
    w.ticks = 100;
    p.step(&w);
    assert!(p.barter.on, "{:?}", notes(&p));
    assert!(
        matches!(&p.task, Task::Craft(c) if c.recipe == "golden_boots"),
        "{:?} / {:?}",
        p.task.name(),
        notes(&p)
    );
    // The craft done: four ingots for the boots.
    p.task = Task::Idle;
    w.inventory.slots.insert(20, (ItemKind::GoldIngot, 3));
    w.inventory.slots.insert(21, (ItemKind::GoldenBoots, 1));
    w.ticks = 101;
    p.step(&w);
    let acts = p.take_acts();
    assert!(
        clicks(&acts).contains(&(21, 0, 1)),
        "{acts:?} / {:?}",
        notes(&p)
    );
    assert_eq!(noted(&p, "barter boots on"), 1);
    // On the feet; the piglin comes to O, calm: no defend, and the ingot goes.
    w.inventory.slots.remove(&21);
    w.inventory
        .slots
        .insert(barter::FEET, (ItemKind::GoldenBoots, 1));
    if let Some(e) = w.entities.get_mut(&PIGLIN) {
        e.pos = Stand::centre(s.o);
    }
    w.ticks = 102;
    p.step(&w);
    assert!(
        matches!(&p.task, Task::Give(g) if g.entity == PIGLIN),
        "{:?} / {:?}",
        p.task.name(),
        notes(&p)
    );
    assert_eq!(noted(&p, "defend: piglin calm, gold worn"), 1);
    assert!(
        notes(&p).iter().all(|n| !n.starts_with("defend ")),
        "{:?}",
        notes(&p)
    );
}

#[test]
fn after_a_barter_the_best_boots_go_back_on_through_plan_step() {
    let mut w = floor_world(B);
    w.inventory
        .slots
        .insert(barter::FEET, (ItemKind::GoldenBoots, 1));
    w.inventory.slots.insert(22, (ItemKind::IronBoots, 1));
    let mut p = Plan::with_table(Aim::Race, table());
    p.barter.boots_ours = true;
    p.barter.ended = Some((100, "pearls held".to_owned()));
    p.barter.starts = 1;
    w.ticks = 200;
    p.step(&w);
    assert!(
        clicks(&p.take_acts()).contains(&(22, 0, 0)),
        "{:?}",
        notes(&p)
    );
    w.inventory.slots.remove(&22);
    w.inventory.carried = Some((ItemKind::IronBoots, 1));
    w.ticks = 201;
    p.step(&w);
    assert!(
        clicks(&p.take_acts()).contains(&(barter::FEET, 0, 0)),
        "{:?}",
        notes(&p)
    );
    assert_eq!(noted(&p, "barter boots off"), 1);
}

#[test]
fn a_fight_never_turns_to_a_calm_piglin_with_gold_worn() {
    // A zombie in the fight, a piglin 2 off: the pressing foe is never the calm piglin.
    let mut w = piglin_by(EntityKind::Piglin, false);
    add(&mut w, 70, EntityKind::Zombie, [6.5, 64.0, 8.5]);
    w.inventory
        .slots
        .insert(barter::FEET, (ItemKind::GoldenBoots, 1));
    assert_eq!(plan::defend::pressing(&w, &survival(), 70), None);
    // An aggressive one still can be.
    meta(&mut w, PIGLIN, vec![(15, MetaValue::Byte(4))]);
    assert_eq!(
        plan::defend::pressing(&w, &survival(), 70),
        Some((PIGLIN, EntityKind::Piglin))
    );
}

#[test]
fn loot_a_piglin_takes_back_is_noted_not_got() {
    let (mut w, s) = built();
    let mut p = trader(&mut w, s);
    p.barter_step(&w, 200);
    w.inventory.slots.insert(20, (ItemKind::GoldIngot, 2));
    p.barter_step(&w, 210);
    assert_eq!(p.barter.thrown, 1);
    // Gravel thrown, then taken by the piglin (id 50), not the bot (id 1).
    add(&mut w, 61, EntityKind::Item, [9.5, 65.0, 8.5]);
    meta(
        &mut w,
        61,
        vec![(
            8,
            MetaValue::Item(protocol::slot::Slot::item(ItemKind::Gravel.id(), 13)),
        )],
    );
    p.barter_step(&w, 300);
    w.item_takes.push((310, 61, PIGLIN));
    p.barter_step(&w, 311);
    assert_eq!(
        noted(&p, "barter loot taken back Gravel x13"),
        1,
        "{:?}",
        notes(&p)
    );
    assert_eq!(noted(&p, "barter got"), 0);
    // Read once.
    p.barter_step(&w, 312);
    assert_eq!(noted(&p, "barter loot taken back"), 1);
}

// --- the gold supply out of a barter (wall 3) ---

#[test]
fn a_seen_gold_ore_near_is_gathered_between_tasks() {
    // Out of a barter (no piglin near), the task in hand done: the ore 2 east, within reach, is
    // dug from where the bot stands, noted `barter gather`; its dig done is `barter gold mined`.
    let ore = [10, 63, 8];
    let mut w = ore_world(ore);
    assert!(rules().gather);
    let mut p = Plan::with_table(Aim::Race, table());
    assert!(p.barter_step(&w, 100).is_none());
    assert!(!p.barter.on);
    assert_eq!(
        noted(&p, "barter gather NetherGoldOre at [10, 63, 8]"),
        1,
        "{:?}",
        notes(&p)
    );
    assert!(matches!(p.task, Task::Dig(_)), "{:?}", p.task);
    assert_eq!(p.barter.dig, Some((ore, BlockKind::NetherGoldOre)));
    set(&mut w, ore, BlockKind::Air);
    w.inventory.slots.insert(21, (ItemKind::GoldNugget, 4));
    p.barter_step(&w, 140);
    assert_eq!(
        noted(&p, "barter gold mined NetherGoldOre"),
        1,
        "{:?}",
        notes(&p)
    );
}

#[test]
fn no_gather_while_a_task_runs_or_with_enough_gold_or_switched_off() {
    let ore = [10, 63, 8];
    // A task in hand: never cut for gold.
    let w = ore_world(ore);
    let mut p = Plan::with_table(Aim::Race, table());
    p.task = Task::Dig(plan::dig::Dig::new(&w, (8, 63, 9), 90));
    p.barter_step(&w, 100);
    assert_eq!(noted(&p, "barter gather"), 0);
    // Gold enough held (`gather_ingots`).
    let mut w = ore_world(ore);
    w.inventory
        .slots
        .insert(20, (ItemKind::GoldIngot, rules().gather_ingots));
    w.inventory
        .slots
        .insert(barter::FEET, (ItemKind::GoldenBoots, 1));
    let mut p = Plan::with_table(Aim::Race, table());
    p.barter_step(&w, 100);
    assert_eq!(noted(&p, "barter gather"), 0);
    // The switch off.
    let w = ore_world(ore);
    let mut t = (*table()).clone();
    t.barter.gather = false;
    let mut p = Plan::with_table(Aim::Race, Arc::new(t));
    p.barter_step(&w, 100);
    assert_eq!(noted(&p, "barter gather"), 0);
}

#[test]
fn a_travel_leg_just_begun_is_cut_once_for_gold_in_reach() {
    // Race 46986280367: a task's end and the next one's start fall in one step, so the search's
    // legs never left the supply an idle step. The first step of a new leg is looked at once.
    let ore = [10, 63, 8];
    let w = ore_world(ore);
    let walk = || {
        plan::walk::Walk::new(
            (30, 64, 8),
            plan::path::Goal::Block { pos: (30, 64, 8) },
            plan::walk::Arrive::Goal,
            90,
        )
    };
    // A leg already looked at is kept.
    let mut p = Plan::with_table(Aim::Race, table());
    p.task = Task::Explore(walk());
    p.task_serial = 7;
    p.barter.leg_seen = 7;
    p.barter_step(&w, 100);
    assert_eq!(noted(&p, "barter gather"), 0, "{:?}", notes(&p));
    assert!(matches!(p.task, Task::Explore(_)));
    // A new leg: cut for the ore in reach, noted.
    p.task_serial = 8;
    p.barter_step(&w, 101);
    assert_eq!(
        noted(&p, "barter gather NetherGoldOre at [10, 63, 8]"),
        1,
        "{:?}",
        notes(&p)
    );
    assert_eq!(
        noted(&p, "barter supply between legs"),
        1,
        "{:?}",
        notes(&p)
    );
    assert!(matches!(p.task, Task::Dig(_)), "{:?}", p.task);
}

#[test]
fn a_far_gold_ore_is_not_gathered() {
    // 16 east, alone: past `gather_ticks_per_ingot`, within the barter's own price.
    let w = ore_world([24, 63, 8]);
    let src = barter::source(&w, &rules(), &[]).unwrap();
    assert!(
        src.ticks_per_ingot > rules().gather_ticks_per_ingot,
        "{src:?}"
    );
    let mut p = Plan::with_table(Aim::Race, table());
    p.barter_step(&w, 100);
    assert_eq!(noted(&p, "barter gather"), 0);
    assert!(matches!(p.task, Task::Idle));
}

#[test]
fn golden_boots_are_made_early_from_nuggets_at_a_held_table() {
    // 36 nuggets (4 ingots) and a table held, no boots, no piglin: the boots come first.
    let mut w = floor_world(B);
    w.inventory.slots.insert(21, (ItemKind::GoldNugget, 36));
    w.inventory.slots.insert(23, (ItemKind::CraftingTable, 1));
    let mut p = Plan::with_table(Aim::Race, table());
    p.barter_step(&w, 100);
    assert_eq!(noted(&p, "barter boots early"), 1, "{:?}", notes(&p));
    assert!(
        matches!(p.task, Task::Place(_) | Task::Craft(_)),
        "{:?}",
        p.task
    );
    // Golden boots held: no early boots.
    let mut w = floor_world(B);
    w.inventory.slots.insert(21, (ItemKind::GoldNugget, 36));
    w.inventory.slots.insert(23, (ItemKind::CraftingTable, 1));
    w.inventory.slots.insert(24, (ItemKind::GoldenBoots, 1));
    let mut p = Plan::with_table(Aim::Race, table());
    p.barter_step(&w, 100);
    assert_eq!(noted(&p, "barter boots early"), 0);
}

#[test]
fn a_barter_craft_waits_after_failures_and_stops_at_the_cap() {
    // Wall 11: two failed tasks in a row hold the craft `craft_settle_ticks`; at
    // `craft_fails_max` none is begun, short of the planner's stuck line.
    let mut w = floor_world(B);
    w.inventory.slots.insert(21, (ItemKind::GoldNugget, 36));
    w.inventory.slots.insert(23, (ItemKind::CraftingTable, 1));
    let mut p = Plan::with_table(Aim::Race, table());
    p.crafts_failed_in_row = 2;
    p.barter_step(&w, 100);
    assert_eq!(
        noted(&p, "barter craft held: settling"),
        1,
        "{:?}",
        notes(&p)
    );
    assert!(matches!(p.task, Task::Idle), "{:?}", p.task);
    p.barter_step(&w, 100 + rules().craft_settle_ticks);
    assert!(
        matches!(p.task, Task::Place(_) | Task::Craft(_)),
        "{:?} {:?}",
        p.task,
        notes(&p)
    );
    let mut p = Plan::with_table(Aim::Race, table());
    p.crafts_failed_in_row = rules().craft_fails_max;
    p.barter_step(&w, 100);
    assert_eq!(
        noted(&p, "barter craft given up: failures in a row"),
        1,
        "{:?}",
        notes(&p)
    );
    assert!(matches!(p.task, Task::Idle), "{:?}", p.task);
}

#[test]
fn craft_failures_are_forgotten_once_the_bot_has_moved_on() {
    // Wall 31: held at the cap where they failed; 20 blocks on, forgotten, and the craft begun.
    let mut w = floor_world(B);
    w.inventory.slots.insert(21, (ItemKind::GoldNugget, 36));
    w.inventory.slots.insert(23, (ItemKind::CraftingTable, 1));
    let mut p = Plan::with_table(Aim::Race, table());
    p.crafts_failed_in_row = rules().craft_fails_max;
    p.barter_step(&w, 100);
    assert_eq!(noted(&p, "barter craft given up: failures in a row"), 1);
    assert!(matches!(p.task, Task::Idle), "{:?}", p.task);
    let mut w = floor_world([B[0] + 20, B[1], B[2]]);
    w.inventory.slots.insert(21, (ItemKind::GoldNugget, 36));
    w.inventory.slots.insert(23, (ItemKind::CraftingTable, 1));
    p.barter_step(&w, 100 + rules().note_every);
    assert_eq!(
        noted(&p, "barter craft failures forgotten: moved on"),
        1,
        "{:?}",
        notes(&p)
    );
    assert_eq!(p.crafts_failed_in_row, 0);
    assert!(
        matches!(p.task, Task::Place(_) | Task::Craft(_)),
        "{:?} {:?}",
        p.task,
        notes(&p)
    );
}

#[test]
fn other_tasks_failures_never_hold_a_barter_craft() {
    // Wall 27: the search's failed legs counted in `failed_in_row`; only crafts' and places'
    // failures hold the barter's craft.
    let mut w = floor_world(B);
    w.inventory.slots.insert(21, (ItemKind::GoldNugget, 36));
    w.inventory.slots.insert(23, (ItemKind::CraftingTable, 1));
    let mut p = Plan::with_table(Aim::Race, table());
    p.failed_in_row = rules().craft_fails_max;
    p.barter_step(&w, 100);
    assert_eq!(
        noted(&p, "barter craft let through: other tasks' failures"),
        1,
        "{:?}",
        notes(&p)
    );
    assert_eq!(noted(&p, "barter craft given up: failures in a row"), 0);
    assert!(
        matches!(p.task, Task::Place(_) | Task::Craft(_)),
        "{:?} {:?}",
        p.task,
        notes(&p)
    );
}

// --- the gather's walk (wall 4): one walk a cluster, no piglin near the gold, a way back ---

/// Wall 30: the bot walled in (three high all round), a gold ore seen outside: no walk reaches
/// it, so it is cut toward instead of its clump refused.
#[test]
fn gold_with_no_walk_to_it_is_cut_toward() {
    let mut w = ore_world([14, 63, 8]);
    for x in 6..=10 {
        for z in 6..=10 {
            if x == 6 || x == 10 || z == 6 || z == 10 {
                for y in 64..=66 {
                    set(&mut w, [x, y, z], BlockKind::Netherrack);
                }
            }
        }
    }
    // Wall 35: before the rods, no cut; held, and noted.
    let mut p = Plan::with_table(Aim::Race, table());
    p.barter_step(&w, 100);
    assert_eq!(noted(&p, "barter gather cut toward"), 0, "{:?}", notes(&p));
    assert_eq!(
        noted(&p, "barter gather cut held: before the rods"),
        1,
        "{:?}",
        notes(&p)
    );
    w.stage_reached = Some(world::stage::Stage::Rods7);
    let mut p = Plan::with_table(Aim::Race, table());
    p.barter_step(&w, 100);
    assert_eq!(noted(&p, "barter gather cut toward"), 1, "{:?}", notes(&p));
    assert_eq!(noted(&p, "barter gather walk refused: no way back"), 0);
    assert!(!matches!(p.task, Task::Idle), "{:?}", p.task);
    assert_eq!(p.barter.cuts.get(&[14, 63, 8]).copied(), Some(1));
    // Past `gather_cut_reach`: no cut, and the refusal says why.
    let mut t = (*table()).clone();
    t.barter.gather_cut_reach = 2;
    let mut p = Plan::with_table(Aim::Race, Arc::new(t));
    p.barter_step(&w, 100);
    assert_eq!(noted(&p, "barter gather cut toward"), 0, "{:?}", notes(&p));
    assert_eq!(noted(&p, "barter gather cut refused"), 1, "{:?}", notes(&p));
}

/// An ore 5 east on the open floor, out of reach: a walk, every move level, so reversible.
#[test]
fn a_gold_ore_out_of_reach_is_walked_to_on_a_level_route() {
    let w = ore_world([13, 63, 8]);
    let mut p = Plan::with_table(Aim::Race, table());
    p.barter_step(&w, 100);
    assert!(
        matches!(p.task, Task::Explore(_)),
        "{:?} / {:?}",
        p.task,
        notes(&p)
    );
    assert_eq!(
        noted(&p, "barter gather NetherGoldOre at [13, 63, 8]"),
        1,
        "{:?}",
        notes(&p)
    );
    let Task::Explore(walk) = &p.task else {
        return;
    };
    assert_eq!(barter::no_way_back(walk), None);
    // Its own walk is no travel leg: the next step keeps it and its cluster (race 47006859800).
    p.barter_step(&w, 101);
    assert!(matches!(p.task, Task::Explore(_)), "{:?}", p.task);
    assert_eq!(
        noted(&p, "barter gather cluster given up"),
        0,
        "{:?}",
        notes(&p)
    );
    assert_eq!(
        noted(&p, "barter supply between legs"),
        0,
        "{:?}",
        notes(&p)
    );
}

#[test]
fn a_gather_walk_with_a_piglin_near_the_gold_is_refused() {
    let mut w = ore_world([13, 63, 8]);
    // 20 past the ore: within piglin_clear (24) of the gold.
    add(&mut w, PIGLIN, EntityKind::Piglin, [33.5, 64.0, 8.5]);
    let mut p = Plan::with_table(Aim::Race, table());
    p.barter_step(&w, 100);
    assert!(matches!(p.task, Task::Idle), "{:?}", p.task);
    assert_eq!(
        noted(&p, "barter gather walk refused: piglin near"),
        1,
        "{:?}",
        notes(&p)
    );
}

#[test]
fn a_cluster_walked_to_once_and_still_out_of_reach_is_given_up() {
    let ore = [13, 63, 8];
    let w = ore_world(ore);
    let mut p = Plan::with_table(Aim::Race, table());
    p.barter.approaches.insert(ore, 1);
    p.barter_step(&w, 100);
    assert_eq!(
        noted(&p, "barter gather cluster given up at [13, 63, 8]"),
        1,
        "{:?}",
        notes(&p)
    );
    assert!(p.barter.source_refused.contains(&ore));
    assert!(matches!(p.task, Task::Idle));
}

/// The ore in the wall of a pit two deep, two under the feet's level: refused before any walk
/// (wall 6's rule; wall 4's way back is the next test's).
#[test]
fn a_gather_down_into_a_pit_is_refused() {
    let mut w = floor_world(B);
    w.inventory.slots.insert(36, (ItemKind::StonePickaxe, 1));
    for x in 11..=14 {
        for z in 6..=10 {
            set(&mut w, [x, 62, z], BlockKind::Air);
            set(&mut w, [x, 63, z], BlockKind::Air);
        }
    }
    let ore = [15, 62, 8];
    set(&mut w, ore, BlockKind::NetherGoldOre);
    assert!(
        barter::source(&w, &rules(), &[]).is_some(),
        "the ore is seen"
    );
    let mut p = Plan::with_table(Aim::Race, table());
    p.barter_step(&w, 100);
    assert!(matches!(p.task, Task::Idle), "{:?}", p.task);
    assert_eq!(
        noted(&p, "barter gather NetherGoldOre"),
        0,
        "{:?}",
        notes(&p)
    );
    assert_eq!(
        noted(&p, "barter gather refused: under the feet or by lava"),
        1,
        "{:?}",
        notes(&p)
    );
}

/// A route with a fall of two has no way back; a level one and a step down of one have.
#[test]
fn a_fall_of_two_on_a_route_is_no_way_back() {
    let mut walk = plan::walk::Walk::to_dig((12, 64, 8), 0);
    walk.more.from = Some((8, 64, 8));
    walk.waypoints = Some(vec![(9, 64, 8), (10, 63, 8), (11, 63, 8)]);
    assert_eq!(barter::no_way_back(&walk), None);
    walk.waypoints = Some(vec![(9, 64, 8), (10, 62, 8), (11, 62, 8)]);
    assert_eq!(barter::no_way_back(&walk), Some(((10, 62, 8), 2)));
}

// --- quiet first (wall 5): no barter work while hurt or shot at ---

#[test]
fn no_gather_while_a_skeleton_is_in_range_or_a_hit_is_fresh() {
    let ore = [10, 63, 8];
    // A skeleton 10 off: a shooter in range.
    let mut w = ore_world(ore);
    add(&mut w, 60, EntityKind::Skeleton, [18.5, 64.0, 8.5]);
    let mut p = Plan::with_table(Aim::Race, table());
    p.barter_step(&w, 100);
    assert_eq!(noted(&p, "barter gather"), 0, "{:?}", notes(&p));
    assert_eq!(noted(&p, "barter held: not quiet"), 1, "{:?}", notes(&p));
    // At danger_health, nothing near: no gather (the danger row holds it first).
    let mut w = ore_world(ore);
    w.player.health = Some(8.0);
    let mut p = Plan::with_table(Aim::Race, table());
    p.barter_step(&w, 100);
    assert_eq!(noted(&p, "barter gather"), 0, "{:?}", notes(&p));
    // Under engage_health but over danger, nothing near, no hit: the gather goes (wall 10:
    // health never mends under food 18), noted.
    let mut w = ore_world(ore);
    w.player.health = Some(8.9);
    let mut p = Plan::with_table(Aim::Race, table());
    p.barter_step(&w, 100);
    assert_eq!(noted(&p, "barter gather"), 1, "{:?}", notes(&p));
    assert_eq!(noted(&p, "barter quiet under engage health"), 1);
    // Quiet: the gather goes.
    let w = ore_world(ore);
    let mut p = Plan::with_table(Aim::Race, table());
    p.barter_step(&w, 100);
    assert_eq!(noted(&p, "barter gather"), 1, "{:?}", notes(&p));
}

// --- never down, never by lava (wall 6) ---

#[test]
fn no_gather_two_under_the_feet_or_beside_lava() {
    // Two under the feet's level, 2 east, its face open to a dug cell over it: refused.
    let mut w = ore_world([10, 62, 8]);
    set(&mut w, [10, 63, 8], BlockKind::Air);
    let mut p = Plan::with_table(Aim::Race, table());
    p.barter_step(&w, 100);
    assert_eq!(
        noted(&p, "barter gather NetherGoldOre"),
        0,
        "{:?}",
        notes(&p)
    );
    // In the floor's top 2 east, lava beside it: refused, and said why.
    let mut w = ore_world([10, 63, 8]);
    set(&mut w, [11, 63, 8], BlockKind::Lava);
    let mut p = Plan::with_table(Aim::Race, table());
    p.barter_step(&w, 100);
    assert_eq!(
        noted(&p, "barter gather NetherGoldOre"),
        0,
        "{:?}",
        notes(&p)
    );
    assert_eq!(
        noted(&p, "barter gather refused: under the feet or by lava"),
        1
    );
}

/// Wall 7: seen gold held back only by the pickaxe reserve, and a stone pickaxe's makings and a
/// table held (race 46859347828's bots): the table is placed, the pickaxe made at it, and the
/// table taken along before the gold. With the makings short, the reserve just holds the dig.
#[test]
fn a_pickaxe_is_made_when_the_reserve_holds_seen_gold() {
    let worn = |w: &mut World| {
        w.inventory.wear.insert(
            36,
            protocol::slot::Wear {
                damage: Some(91),
                max_damage: Some(131),
            },
        );
    };
    let mut w = ore_world([10, 63, 8]);
    worn(&mut w);
    w.inventory.slots.insert(23, (ItemKind::CraftingTable, 1));
    w.inventory.slots.insert(24, (ItemKind::Cobblestone, 3));
    w.inventory.slots.insert(25, (ItemKind::Stick, 2));
    let mut p = Plan::with_table(Aim::Race, table());
    p.barter_step(&w, 100);
    assert!(matches!(p.task, Task::Place(_)), "{:?}", notes(&p));
    assert!(p.barter.table_out);
    // The table stands: the pickaxe is crafted at it.
    set(&mut w, [8, 64, 9], BlockKind::CraftingTable);
    w.inventory.slots.remove(&23);
    p.task = Task::Idle;
    // Wall 12: a craft held to settle spends no pickaxe task.
    let spent = p.barter.pick_tasks;
    p.crafts_failed_in_row = 2;
    p.barter_step(&w, 120);
    assert_eq!(p.barter.pick_tasks, spent, "{:?}", notes(&p));
    assert!(matches!(p.task, Task::Idle), "{:?}", p.task);
    p.crafts_failed_in_row = 0;
    p.barter_step(&w, 140);
    assert_eq!(noted(&p, "barter pickaxe"), 1, "{:?}", notes(&p));
    assert!(matches!(p.task, Task::Craft(_)), "{:?}", p.task);
    // The pickaxe is made: the table comes along, then the gold is dug.
    w.inventory.slots.remove(&24);
    w.inventory.slots.remove(&25);
    w.inventory.slots.insert(26, (ItemKind::StonePickaxe, 1));
    p.task = Task::Idle;
    p.barter_step(&w, 180);
    assert_eq!(noted(&p, "barter table along"), 1, "{:?}", notes(&p));
    assert!(matches!(p.task, Task::Dig(_)), "{:?}", p.task);
    set(&mut w, [8, 64, 9], BlockKind::Air);
    w.inventory.slots.insert(23, (ItemKind::CraftingTable, 1));
    p.task = Task::Idle;
    p.barter_step(&w, 220);
    assert_eq!(noted(&p, "barter gather"), 1, "{:?}", notes(&p));
    // One stick: no pickaxe.
    let mut w = ore_world([10, 63, 8]);
    worn(&mut w);
    w.inventory.slots.insert(23, (ItemKind::CraftingTable, 1));
    w.inventory.slots.insert(24, (ItemKind::Cobblestone, 3));
    w.inventory.slots.insert(25, (ItemKind::Stick, 1));
    let mut p = Plan::with_table(Aim::Race, table());
    p.barter_step(&w, 100);
    assert!(matches!(p.task, Task::Idle), "{:?}", p.task);
    assert_eq!(noted(&p, "barter dig held: pickaxe reserve"), 1);
}

/// Wall 8 (race 46977607686 lane 1): a partner 20 off is walked to before any stand is sought,
/// and one with no walk to it (on a pillar) starts no barter.
#[test]
fn a_partner_far_off_is_walked_to_and_one_without_a_route_starts_no_barter() {
    let trading = || {
        let mut w = floor_world(B);
        w.inventory.slots.insert(20, (ItemKind::GoldIngot, 3));
        w.inventory
            .slots
            .insert(barter::FEET, (ItemKind::GoldenBoots, 1));
        w
    };
    let mut w = trading();
    add(
        &mut w,
        PIGLIN,
        EntityKind::Piglin,
        Stand::centre([28, 64, 8]),
    );
    let mut p = Plan::with_table(Aim::Race, table());
    p.barter_step(&w, 100);
    assert!(p.barter.on, "{:?}", notes(&p));
    assert_eq!(
        noted(&p, "barter walk to the partner"),
        1,
        "{:?}",
        notes(&p)
    );
    assert_eq!(noted(&p, "barter stand site at"), 0);
    let Task::Explore(walk) = &p.task else {
        panic!("{:?}", p.task);
    };
    assert_eq!(walk.target, (28, 64, 8));
    // On a pillar 13 high: seen, no route within 9 of it.
    let mut w = trading();
    for y in 64..84 {
        set(&mut w, [28, y, 8], BlockKind::Netherrack);
    }
    add(
        &mut w,
        PIGLIN,
        EntityKind::Piglin,
        Stand::centre([28, 84, 8]),
    );
    let mut p = Plan::with_table(Aim::Race, table());
    p.barter_step(&w, 100);
    assert!(!p.barter.on, "{:?}", notes(&p));
    assert_eq!(
        noted(&p, "barter not started: no route to the partner"),
        1,
        "{:?}",
        notes(&p)
    );
}

/// Wall 8: the table the barter crafted at is taken along before the stand is sought.
#[test]
fn the_table_comes_along_before_the_stand() {
    let mut w = floor_world(B);
    w.inventory.slots.insert(20, (ItemKind::GoldIngot, 3));
    w.inventory
        .slots
        .insert(barter::FEET, (ItemKind::GoldenBoots, 1));
    set(&mut w, [8, 64, 9], BlockKind::CraftingTable);
    add(
        &mut w,
        PIGLIN,
        EntityKind::Piglin,
        Stand::centre([12, 64, 8]),
    );
    let mut p = Plan::with_table(Aim::Race, table());
    p.barter.table_out = true;
    p.barter_step(&w, 100);
    assert!(p.barter.on, "{:?}", notes(&p));
    assert_eq!(noted(&p, "barter table along"), 1, "{:?}", notes(&p));
    assert_eq!(noted(&p, "barter stand site at"), 0);
    assert!(matches!(p.task, Task::Dig(_)), "{:?}", p.task);
}

// --- open: no stand (wall 16) ---

/// A planner in an open barter on the bare floor at B: three ingots in slot 20, golden boots worn.
fn open_trader(w: &mut World) -> Plan {
    w.inventory.slots.insert(20, (ItemKind::GoldIngot, 3));
    w.inventory
        .slots
        .insert(barter::FEET, (ItemKind::GoldenBoots, 1));
    let mut p = Plan::with_table(Aim::Race, table_open());
    p.barter.on = true;
    p.barter.started = Some(100);
    p.barter.starts = 1;
    p.barter.progress_at = 100;
    p
}

#[test]
fn goals_toml_barters_open() {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../config/goals.toml"
    ))
    .unwrap_or_default();
    let goals: make::Goals = toml::from_str(&text).unwrap_or_else(|e| panic!("goals.toml: {e}"));
    let t = make::Table::new(&goals).unwrap_or_else(|e| panic!("table: {e}"));
    // #82 parked: the barter is off on main by default (the judge's deaths 12 vs 9).
    assert!(!t.barter.enabled);
    assert!(!t.barter.stand);
    assert!(t.barter.open_reach <= t.barter.hand_reach);
    assert!(t.barter.open_walks > 0);
}

#[test]
fn open_a_calm_piglin_by_the_bot_is_given_by_hand_with_no_stand() {
    let mut w = floor_world(B);
    add(&mut w, PIGLIN, EntityKind::Piglin, [10.5, 64.0, 8.5]);
    let mut p = open_trader(&mut w);
    assert_eq!(p.barter_step(&w, 200), None);
    assert_eq!(giving(&p), Some((PIGLIN, 20, How::Hand)), "{:?}", notes(&p));
    assert!(p.barter.stand.is_none());
    assert_eq!(noted(&p, "barter stand"), 0);
}

#[test]
fn open_a_partner_far_off_is_walked_to_then_waited_for() {
    let mut w = floor_world(B);
    add(&mut w, PIGLIN, EntityKind::Piglin, [22.5, 64.0, 8.5]);
    let mut p = open_trader(&mut w);
    p.barter_step(&w, 200);
    assert_eq!(noted(&p, "barter open walk"), 1, "{:?}", notes(&p));
    assert!(matches!(p.task, Task::Explore(_)), "{:?}", notes(&p));
    assert_eq!(giving(&p), None);
    // The walks are capped: past `open_walks` the bot waits where it is, and a partner gone
    // `partner_wait` ends the barter `wait`.
    p.task = Task::Idle;
    p.barter.partner_walks = p.barter_rules().open_walks;
    let c = p.barter_step(&w, 300);
    assert!(c.is_some());
    assert_eq!(noted(&p, "barter open walk"), 1);
    w.entities.remove(&PIGLIN);
    p.barter.progress_at = 300 + p.barter_rules().partner_wait;
    p.barter_step(&w, 301 + p.barter_rules().partner_wait);
    assert!(!p.barter.on, "{:?}", notes(&p));
    assert_eq!(noted(&p, "barter end: wait"), 1, "{:?}", notes(&p));
}

#[test]
fn open_parallel_a_second_calm_piglin_is_given_while_the_first_admires() {
    let mut w = floor_world(B);
    add(&mut w, PIGLIN, EntityKind::Piglin, [10.5, 64.0, 8.5]);
    add(&mut w, PIGLIN + 1, EntityKind::Piglin, [8.5, 64.0, 10.5]);
    let mut p = open_trader(&mut w);
    assert!(p.barter_rules().parallel);
    p.barter_step(&w, 200);
    let (first, _, _) = giving(&p).unwrap_or_else(|| panic!("{:?}", notes(&p)));
    // The ingot leaves; the first piglin admires it (an ingot in its off hand).
    p.barter_step(&w, 201);
    w.inventory.slots.insert(20, (ItemKind::GoldIngot, 2));
    p.barter_step(&w, 210);
    assert_eq!(p.barter.thrown, 1);
    if let Some(e) = w.entities.get_mut(&first) {
        e.equipment.insert(1, ItemKind::GoldIngot);
    }
    p.task = Task::Idle;
    p.barter_step(&w, 211);
    assert_eq!(noted(&p, "barter give parallel"), 1, "{:?}", notes(&p));
    let (second, _, _) = giving(&p).unwrap_or_else(|| panic!("{:?}", notes(&p)));
    assert_ne!(first, second);
    // Off: the first's admire is waited out.
    let mut w = floor_world(B);
    add(&mut w, PIGLIN, EntityKind::Piglin, [10.5, 64.0, 8.5]);
    add(&mut w, PIGLIN + 1, EntityKind::Piglin, [8.5, 64.0, 10.5]);
    let state = open_trader(&mut w).barter;
    let mut t = (*table_open()).clone();
    t.barter.parallel = false;
    let mut p = Plan::with_table(Aim::Race, Arc::new(t));
    p.barter = state;
    p.barter_step(&w, 200);
    p.barter_step(&w, 201);
    w.inventory.slots.insert(20, (ItemKind::GoldIngot, 2));
    p.barter_step(&w, 210);
    p.task = Task::Idle;
    p.barter_step(&w, 211);
    assert_eq!(noted(&p, "barter give parallel"), 0);
    assert_eq!(giving(&p), None);
}

// --- wall 18: no table beside a nether portal ---

#[test]
fn a_table_is_never_put_beside_a_nether_portal() {
    let mut w = floor_world(B);
    for dx in -1..=1 {
        set(&mut w, [B[0] + dx, B[1], B[2] + 1], BlockKind::NetherPortal);
        set(&mut w, [B[0] + dx, B[1], B[2] - 1], BlockKind::NetherPortal);
    }
    let table = plan::place::Place::new(BlockKind::CraftingTable, 0)
        .unwrap_or_else(|| panic!("a table place"));
    assert!(!table.has_room(&w));
    assert!(plan::place::by_portal(&w, (B[0] + 1, B[1], B[2])));
    // A filler block may go there: only what is taken back is kept off the portal.
    let block = plan::place::Place::new(BlockKind::Cobblestone, 0)
        .unwrap_or_else(|| panic!("a block place"));
    assert!(block.has_room(&w));
    // No portal: the table has room.
    let w = floor_world(B);
    assert!(table.has_room(&w));
}

/// stand-cell: race 50762252670 lane 0 on a soul sand floor (feet at y + 0.875, in the soul
/// sand's own cell): no room for the table as before, room when asked.
#[test]
fn a_table_has_room_on_soul_sand_only_when_asked() {
    let mut w = floor_world(B);
    for dx in -2..=2 {
        for dz in -2..=2 {
            set(
                &mut w,
                [B[0] + dx, B[1] - 1, B[2] + dz],
                BlockKind::SoulSand,
            );
        }
    }
    if let Some(b) = w.body.as_mut() {
        b.pos[1] = f64::from(B[1]) - 0.125;
    }
    let table = plan::place::Place::new(BlockKind::CraftingTable, 0)
        .unwrap_or_else(|| panic!("a table place"));
    assert!(!table.has_room(&w), "as before: no floor, no room");
    assert!(table.clone().on_stand(true).has_room(&w));
    assert!(!plan::place::floor_for(Some(BlockKind::SoulSand), false));
    assert!(plan::place::floor_for(Some(BlockKind::SoulSand), true));
    assert!(plan::place::floor_for(Some(BlockKind::Netherrack), false));
    assert!(!plan::place::floor_for(Some(BlockKind::Air), true));
    // Ships off.
    assert!(!plan::make::Survival::default().place_stand_cell);
}

#[test]
fn a_table_place_in_a_portal_fails_no_room_at_once() {
    // The bot stands in a portal two high, its obsidian frame on each side (race 47428491729).
    let mut w = floor_world(B);
    for y in [B[1], B[1] + 1] {
        set(&mut w, [B[0], y, B[2]], BlockKind::NetherPortal);
        set(&mut w, [B[0] - 1, y, B[2]], BlockKind::Obsidian);
        set(&mut w, [B[0] + 1, y, B[2]], BlockKind::Obsidian);
    }
    w.inventory.slots.insert(36, (ItemKind::CraftingTable, 1));
    w.held = 0;
    let mut p = plan::place::Place::new(BlockKind::CraftingTable, 0)
        .unwrap_or_else(|| panic!("a table place"));
    let status = (0..5)
        .map(|t| p.step(&w, t).1)
        .find(|s| *s != plan::place::PlaceStatus::Running);
    assert_eq!(
        status,
        Some(plan::place::PlaceStatus::Failed(
            plan::place::PlaceFailure::NoRoom
        ))
    );
    assert!(p.clearing.is_none());
}

#[test]
fn by_a_portal_the_bot_steps_off_before_a_table() {
    let mut w = floor_world(B);
    for y in [B[1], B[1] + 1] {
        set(&mut w, [B[0], y, B[2]], BlockKind::NetherPortal);
        set(&mut w, [B[0] - 1, y, B[2]], BlockKind::Obsidian);
        set(&mut w, [B[0] + 1, y, B[2]], BlockKind::Obsidian);
    }
    w.inventory.slots.insert(36, (ItemKind::CraftingTable, 1));
    w.inventory.slots.insert(20, (ItemKind::GoldNugget, 18));
    let mut p = Plan::with_table(Aim::Race, table_open());
    p.barter.on = true;
    p.barter.started = Some(100);
    p.barter.starts = 1;
    p.barter.progress_at = 100;
    for t in 200..210 {
        p.barter_step(&w, t);
    }
    assert!(!matches!(p.task, Task::Place(_)), "{:?}", notes(&p));
    assert_eq!(p.barter.pick_tasks, 0);
    // It steps off the portal to a cell two clear of it, by a walk.
    assert_eq!(
        noted(&p, "barter step off the portal"),
        1,
        "{:?}",
        notes(&p)
    );
    assert!(matches!(p.task, Task::Explore(_)), "{:?}", notes(&p));
    let c = barter::off_portal(&w, B).unwrap_or_else(|| panic!("an off-portal cell"));
    assert!(!plan::place::by_portal(&w, (c[0], c[1], c[2])));
    // The walks spent, it waits and says so.
    p.task = Task::Idle;
    p.barter.off_portal = barter::OFF_PORTAL_WALKS;
    p.barter_step(&w, 300);
    assert!(!matches!(p.task, Task::Place(_)));
    assert_eq!(
        noted(&p, "barter table held: by a portal"),
        1,
        "{:?}",
        notes(&p)
    );
}

// --- the bastion (the director's ruling on #82) ---

/// A bastion's markers seen exposed 32 east of B (gilded blackstone and polished bricks, as race
/// 47418552798 lane 0 saw one), in memory.
fn bastion_world() -> World {
    let mut w = floor_world(B);
    let air = Some(state(BlockKind::Air));
    let rock = Some(state(BlockKind::Netherrack));
    let open = [rock, air, rock, rock, rock, rock];
    for (k, c) in [
        (BlockKind::GildedBlackstone, (40, 64, 8)),
        (BlockKind::PolishedBlackstoneBricks, (40, 64, 9)),
        (BlockKind::PolishedBlackstoneBricks, (41, 64, 8)),
    ] {
        set(&mut w, [c.0, c.1, c.2], k);
        let seen = memory::Seen::check(
            "minecraft:the_nether",
            c,
            state(k),
            open,
            Some(memory::sight::Source::Ray),
        )
        .unwrap_or_else(|| panic!("seen"));
        w.memory.record_marker(&seen, open, 100);
    }
    w
}

fn bastion_planner(w: &mut World) -> Plan {
    w.inventory
        .slots
        .insert(barter::FEET, (ItemKind::GoldenBoots, 1));
    w.inventory.slots.insert(37, (ItemKind::StonePickaxe, 1));
    let mut p = Plan::with_table(Aim::Race, table_open());
    p.structures.rules = Some(Arc::new(
        plan::structures::rules().unwrap_or_else(|e| panic!("structures.toml: {e}")),
    ));
    p
}

#[test]
fn a_barter_ready_bot_walks_to_a_seen_bastion() {
    let mut w = bastion_world();
    let mut p = bastion_planner(&mut w);
    p.barter_step(&w, 200);
    assert_eq!(noted(&p, "barter bastion walk to"), 1, "{:?}", notes(&p));
    assert!(matches!(p.task, Task::Explore(_)), "{:?}", notes(&p));
    assert_eq!(p.barter.bastion_walks, 1);
}

#[test]
fn no_bastion_walk_without_gold_worn_or_with_a_brute_in_sight() {
    // No golden boots: no walk.
    let mut w = bastion_world();
    let mut p = bastion_planner(&mut w);
    w.inventory.slots.remove(&barter::FEET);
    p.barter_step(&w, 200);
    assert_eq!(noted(&p, "barter bastion walk"), 0, "{:?}", notes(&p));
    // A brute 6 off in sight: refused, and said.
    let mut w = bastion_world();
    let mut p = bastion_planner(&mut w);
    add(&mut w, 70, EntityKind::PiglinBrute, [14.5, 64.0, 8.5]);
    p.barter_step(&w, 200);
    assert_eq!(noted(&p, "barter bastion walk to"), 0, "{:?}", notes(&p));
    assert_eq!(
        noted(&p, "barter bastion walk refused: a brute in sight"),
        1,
        "{:?}",
        notes(&p)
    );
}

// --- the bastion search (wall 20) ---

/// A barter-ready bot holding the race's rods, on open ground with no bastion seen.
fn search_planner(w: &mut World) -> Plan {
    let p = bastion_planner(w);
    w.inventory
        .slots
        .insert(20, (ItemKind::BlazeRod, plan::RODS_WANTED));
    // The rods_7 snapshot's food: 3 cooked mutton, 18 points (wall 29's line is 12).
    w.inventory.slots.insert(19, (ItemKind::CookedMutton, 3));
    p
}

#[test]
fn spiral_legs_turn_a_quarter_each() {
    assert_eq!(barter::spiral_dir((0, 1), 0), (0, 1));
    assert_eq!(barter::spiral_dir((0, 1), 1), (-1, 0));
    assert_eq!(barter::spiral_dir((0, 1), 2), (0, -1));
    assert_eq!(barter::spiral_dir((0, 1), 3), (1, 0));
    assert_eq!(barter::spiral_dir((0, 1), 4), (0, 1));
}

#[test]
fn a_barter_ready_bot_with_no_bastion_seen_searches_by_a_spiral() {
    let mut w = floor_world(B);
    let mut p = search_planner(&mut w);
    p.barter_step(&w, 200);
    assert_eq!(
        noted(&p, "barter bastion search leg toward"),
        1,
        "{:?}",
        notes(&p)
    );
    assert!(matches!(p.task, Task::Explore(_)), "{:?}", notes(&p));
    assert_eq!(p.barter.search_legs, 1);
    // The first corner is a leg's length along the heading from the feet.
    let at = p.barter.search_at.unwrap_or_default();
    assert_eq!((at[0], at[2]), (B[0], B[2] + rules().search_leg), "{at:?}");
    // Wall 28: the leg ended where it began, so the next is laid from the feet, not the
    // unreached corner.
    p.task = Task::Idle;
    p.barter_step(&w, 200 + rules().bastion_every);
    assert_eq!(
        noted(&p, "barter bastion search corner moved to the feet"),
        1,
        "{:?}",
        notes(&p)
    );
    assert_eq!(p.barter.search_legs, 2);
}

#[test]
fn no_search_leg_without_food_for_it() {
    // Wall 29: one cooked mutton (6 points) is under `search_food`: no leg, and it says so.
    let mut w = floor_world(B);
    let mut p = search_planner(&mut w);
    w.inventory.slots.insert(19, (ItemKind::CookedMutton, 1));
    p.barter_step(&w, 200);
    assert_eq!(noted(&p, "barter bastion search leg"), 0, "{:?}", notes(&p));
    assert_eq!(
        noted(&p, "barter bastion search held: food"),
        1,
        "{:?}",
        notes(&p)
    );
}

#[test]
fn short_of_the_carry_a_seen_hoglin_is_hunted_before_a_leg() {
    // Wall 33: one cooked mutton (6 points) is under `search_carry`; an adult hoglin in view on
    // the floor is hunted for its pork, a baby is not, and with none the leg waits on
    // `search_food` as before.
    let mut w = floor_world(B);
    let mut p = search_planner(&mut w);
    w.inventory.slots.insert(19, (ItemKind::CookedMutton, 1));
    add(
        &mut w,
        77,
        EntityKind::Hoglin,
        [
            f64::from(B[0]) + 6.5,
            f64::from(B[1]),
            f64::from(B[2]) + 0.5,
        ],
    );
    meta(&mut w, 77, vec![(16, MetaValue::Bool(true))]);
    p.barter_step(&w, 200);
    assert!(!matches!(p.task, Task::Hunt(_)), "{:?}", notes(&p));
    assert_eq!(
        noted(&p, "barter bastion search held: food"),
        1,
        "{:?}",
        notes(&p)
    );
    let mut w = floor_world(B);
    let mut p = search_planner(&mut w);
    w.inventory.slots.insert(19, (ItemKind::CookedMutton, 1));
    add(
        &mut w,
        78,
        EntityKind::Hoglin,
        [
            f64::from(B[0]) + 6.5,
            f64::from(B[1]),
            f64::from(B[2]) + 0.5,
        ],
    );
    p.barter_step(&w, 200);
    assert!(matches!(p.task, Task::Hunt(_)), "{:?}", notes(&p));
    assert_eq!(noted(&p, "barter task hunt"), 1, "{:?}", notes(&p));
    assert_eq!(noted(&p, "barter bastion search leg"), 0, "{:?}", notes(&p));
    // Pork lying near (a hoglin the defend killed) is walked to before any hoglin.
    let mut w = floor_world(B);
    let mut p = search_planner(&mut w);
    w.inventory.slots.insert(19, (ItemKind::CookedMutton, 1));
    add(
        &mut w,
        78,
        EntityKind::Hoglin,
        [
            f64::from(B[0]) + 6.5,
            f64::from(B[1]),
            f64::from(B[2]) + 0.5,
        ],
    );
    add(
        &mut w,
        79,
        EntityKind::Item,
        [
            f64::from(B[0]) + 3.5,
            f64::from(B[1]),
            f64::from(B[2]) + 0.5,
        ],
    );
    meta(
        &mut w,
        79,
        vec![(
            8,
            MetaValue::Item(protocol::slot::Slot::item(ItemKind::Porkchop.id(), 2)),
        )],
    );
    p.barter_step(&w, 200);
    assert!(matches!(p.task, Task::Explore(_)), "{:?}", notes(&p));
    assert_eq!(noted(&p, "barter task explore"), 1, "{:?}", notes(&p));
    assert_eq!(noted(&p, "barter bastion search leg"), 0, "{:?}", notes(&p));
}

#[test]
fn with_no_food_for_a_leg_a_hoglin_is_looked_for_to_the_starving_radius() {
    // Wall 34 (judge race 47584311812 lane 1): a hoglin 30 off is past the hunt radius (24).
    // With 18 points (a leg's 12 held) it is only noted; with 6 (no leg) it is hunted.
    let far = [
        f64::from(B[0]) + 30.5,
        f64::from(B[1]),
        f64::from(B[2]) + 0.5,
    ];
    let mut w = floor_world(B);
    let mut p = search_planner(&mut w);
    add(&mut w, 80, EntityKind::Hoglin, far);
    p.barter_step(&w, 200);
    assert!(!matches!(p.task, Task::Hunt(_)), "{:?}", notes(&p));
    assert_eq!(
        noted(&p, "barter search food: hoglin 80 past the radius"),
        1,
        "{:?}",
        notes(&p)
    );
    let mut w = floor_world(B);
    let mut p = search_planner(&mut w);
    w.inventory.slots.insert(19, (ItemKind::CookedMutton, 1));
    add(&mut w, 80, EntityKind::Hoglin, far);
    p.barter_step(&w, 200);
    assert!(matches!(p.task, Task::Hunt(_)), "{:?}", notes(&p));
}

#[test]
fn no_search_with_a_bastion_seen_without_rods_or_switched_off() {
    // A bastion seen: the walk to it, not the search.
    let mut w = bastion_world();
    let mut p = search_planner(&mut w);
    p.barter_step(&w, 200);
    assert_eq!(noted(&p, "barter bastion search leg"), 0, "{:?}", notes(&p));
    // No rods: no search (the blaze stage comes first).
    let mut w = floor_world(B);
    let mut p = bastion_planner(&mut w);
    p.barter_step(&w, 200);
    assert_eq!(noted(&p, "barter bastion search leg"), 0, "{:?}", notes(&p));
    // Switched off.
    let mut w = floor_world(B);
    let mut p = search_planner(&mut w);
    let mut t = (*table_open()).clone();
    t.barter.bastion_search = false;
    p.table = Some(Arc::new(t));
    p.barter_step(&w, 200);
    assert_eq!(noted(&p, "barter bastion search leg"), 0, "{:?}", notes(&p));
}

// --- the boots priced up past the rods (wall 22) ---

#[test]
fn past_the_rods_with_no_boots_a_far_gold_ore_is_gathered() {
    // The far ore of `a_far_gold_ore_is_not_gathered`, with the rods reached: the boots' gold
    // is worth more, so it is gathered, and the rule says so.
    let mut w = ore_world([24, 63, 8]);
    w.stage_reached = Some(world::stage::Stage::Rods7);
    let mut p = Plan::with_table(Aim::Race, table());
    p.barter_step(&w, 100);
    assert_eq!(noted(&p, "barter boots priced up"), 1, "{:?}", notes(&p));
    assert_eq!(noted(&p, "barter gather"), 1, "{:?}", notes(&p));
    // With golden boots held: the old price, no gather.
    let mut w = ore_world([24, 63, 8]);
    w.stage_reached = Some(world::stage::Stage::Rods7);
    w.inventory.slots.insert(22, (ItemKind::GoldenBoots, 1));
    let mut p = Plan::with_table(Aim::Race, table());
    p.barter_step(&w, 100);
    assert_eq!(noted(&p, "barter boots priced up"), 0, "{:?}", notes(&p));
    assert_eq!(noted(&p, "barter gather"), 0, "{:?}", notes(&p));
}

// --- the iron pickaxe from a bastion's iron (wall 23) ---

#[test]
fn a_barter_ready_bot_makes_an_iron_pickaxe_from_three_ingots() {
    let mut w = floor_world(B);
    w.stage_reached = Some(world::stage::Stage::Rods7);
    w.inventory
        .slots
        .insert(barter::FEET, (ItemKind::GoldenBoots, 1));
    w.inventory.slots.insert(20, (ItemKind::IronIngot, 3));
    w.inventory.slots.insert(21, (ItemKind::Stick, 2));
    w.inventory.slots.insert(23, (ItemKind::CraftingTable, 1));
    let mut p = Plan::with_table(Aim::Race, table());
    p.barter_step(&w, 100);
    assert_eq!(noted(&p, "barter iron pickaxe"), 1, "{:?}", notes(&p));
    assert!(
        matches!(p.task, Task::Place(_) | Task::Craft(_)),
        "{:?}",
        p.task
    );
    // An iron pickaxe held already: none made.
    w.inventory.slots.insert(36, (ItemKind::IronPickaxe, 1));
    let mut p = Plan::with_table(Aim::Race, table());
    p.barter_step(&w, 100);
    assert_eq!(noted(&p, "barter iron pickaxe"), 0, "{:?}", notes(&p));
}

// --- a Nether chest's opening held while a piglin is in the anger box (wall 24) ---

/// A chest 2 east of B, seen with its top open, and a fetch of gold from it in hand.
fn chest_fetch_planner(w: &mut World) -> Plan {
    let chest = [10, 64, 8];
    set(w, chest, BlockKind::Chest);
    let air = Some(state(BlockKind::Air));
    let rock = Some(state(BlockKind::Netherrack));
    let open = [rock, air, air, air, air, air];
    let seen = memory::Seen::check(
        "minecraft:the_nether",
        (chest[0], chest[1], chest[2]),
        state(BlockKind::Chest),
        open,
        Some(memory::sight::Source::Ray),
    )
    .unwrap_or_else(|| panic!("seen"));
    w.memory.record(seen, 5);
    let f = plan::stash::Fetch::new(w, (10, 64, 8), &[(ItemKind::GoldIngot, 64)], 0)
        .unwrap_or_else(|| panic!("a fetch"));
    let mut p = Plan::with_table(Aim::Race, table());
    p.task = Task::Fetch(Box::new(f));
    p
}

#[test]
fn a_nether_chest_is_not_opened_with_a_piglin_in_the_anger_box() {
    let mut w = floor_world(B);
    let mut p = chest_fetch_planner(&mut w);
    add(&mut w, 70, EntityKind::Piglin, [16.5, 64.0, 8.5]);
    assert!(p.barter_step(&w, 100).is_some());
    assert_eq!(noted(&p, "barter chest held"), 1, "{:?}", notes(&p));
    assert!(matches!(p.task, Task::Fetch(_)));
    // Past the wait: given up.
    assert!(p.barter_step(&w, 800).is_some());
    assert_eq!(
        noted(&p, "barter chest given up: watched"),
        1,
        "{:?}",
        notes(&p)
    );
    assert!(matches!(p.task, Task::Idle), "{:?}", p.task);
    // No piglin: the fetch goes on untouched.
    let mut w = floor_world(B);
    let mut p = chest_fetch_planner(&mut w);
    let _ = p.barter_step(&w, 100);
    assert_eq!(noted(&p, "barter chest held"), 0, "{:?}", notes(&p));
    assert!(matches!(p.task, Task::Fetch(_)));
}

// --- the pickaxe tasks renewed away from where they were spent (wall 25) ---

#[test]
fn spent_pickaxe_tasks_renew_once_the_bot_has_moved_on() {
    let mut w = ore_world([10, 63, 8]);
    w.inventory.wear.insert(
        36,
        protocol::slot::Wear {
            damage: Some(91),
            max_damage: Some(131),
        },
    );
    w.inventory.slots.insert(23, (ItemKind::CraftingTable, 1));
    w.inventory.slots.insert(24, (ItemKind::Cobblestone, 3));
    w.inventory.slots.insert(25, (ItemKind::Stick, 2));
    // All spent 40 blocks off: renewed, and a place begun.
    let mut p = Plan::with_table(Aim::Race, table());
    p.barter.pick_tasks = rules().pick_tasks;
    p.barter.pick_spent_at = Some([48, 64, 8]);
    p.barter_step(&w, 100);
    assert_eq!(
        noted(&p, "barter pickaxe tasks renewed"),
        1,
        "{:?}",
        notes(&p)
    );
    assert!(matches!(p.task, Task::Place(_)), "{:?}", notes(&p));
    // All spent where the bot stands: none renewed, nothing begun.
    let mut p = Plan::with_table(Aim::Race, table());
    p.barter.pick_tasks = rules().pick_tasks;
    p.barter.pick_spent_at = Some([8, 64, 8]);
    p.barter_step(&w, 100);
    assert_eq!(noted(&p, "barter pickaxe tasks renewed"), 0);
    assert!(!matches!(p.task, Task::Place(_)), "{:?}", notes(&p));
}

// --- golden boots on bare feet past the rods (wall 26) ---

#[test]
fn past_the_rods_golden_boots_go_on_bare_feet_with_no_piglin_near() {
    let mut w = floor_world(B);
    w.stage_reached = Some(world::stage::Stage::Rods7);
    w.inventory.slots.insert(22, (ItemKind::GoldenBoots, 1));
    let mut p = Plan::with_table(Aim::Race, table());
    assert!(p.barter_step(&w, 100).is_some());
    assert_eq!(
        noted(&p, "barter boots on: bare feet past the rods"),
        1,
        "{:?}",
        notes(&p)
    );
    // Before the rods: kept in the pack until a piglin comes near.
    let mut w = floor_world(B);
    w.inventory.slots.insert(22, (ItemKind::GoldenBoots, 1));
    let mut p = Plan::with_table(Aim::Race, table());
    let _ = p.barter_step(&w, 100);
    assert_eq!(noted(&p, "barter boots on: bare feet past the rods"), 0);
    // Wall 32: the table's window still open from the boots' craft: the row stands aside, so
    // the craft can close it.
    let mut w = floor_world(B);
    w.stage_reached = Some(world::stage::Stage::Rods7);
    w.inventory.slots.insert(22, (ItemKind::GoldenBoots, 1));
    w.window = Some(world::Window::default());
    let mut p = Plan::with_table(Aim::Race, table());
    let _ = p.barter_step(&w, 100);
    assert_eq!(noted(&p, "barter boots on: bare feet past the rods"), 0);
}
