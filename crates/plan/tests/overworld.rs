//! The overworld leg (docs/problems/overworld-leg.md): spare pickaxes ahead of need (wall 2) and
//! a proportionate food check at the portal (wall 3).

use data::ItemKind;
use plan::make::{Goals, Table};
use protocol::S2c;
use protocol::slot::{Slot, Wear};

fn rules() -> plan::make::SurvivalRules {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let goals: Goals = toml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    Table::new(&goals).unwrap().survival
}

fn give(w: &mut world::World, slot: i32, item: ItemKind, n: i32, damage: Option<i32>) {
    w.step(&world::Event::Packet(S2c::SetPlayerInventory {
        slot,
        item: Slot::Item {
            item: item.id(),
            count: n,
            wear: Wear {
                damage,
                max_damage: None,
            },
        },
    }));
}

/// Wall 2 (lane 5 of race 45194253932): a stone pickaxe with 11 uses left and a wooden one are
/// no spare; with sticks, stone and a table in the pack more are made now. Two fresh ones held,
/// or no wood, and nothing is.
#[test]
fn spare_pickaxes_are_made_before_the_last_one_breaks() {
    let r = rules();
    assert_eq!(r.spare_pickaxes, 2);
    let mut w = world::World::new();
    give(&mut w, 0, ItemKind::StonePickaxe, 1, Some(120));
    give(&mut w, 1, ItemKind::WoodenPickaxe, 1, None);
    give(&mut w, 2, ItemKind::Stick, 25, None);
    give(&mut w, 3, ItemKind::Cobblestone, 64, None);
    give(&mut w, 4, ItemKind::CraftingTable, 1, None);
    assert_eq!(plan::fresh_pickaxes(&w, r.spare_uses), 0);
    assert!(plan::spares_due(&w, &r, false));
    give(&mut w, 5, ItemKind::StonePickaxe, 1, None);
    assert_eq!(plan::fresh_pickaxes(&w, r.spare_uses), 1);
    assert!(
        plan::spares_due(&w, &r, false),
        "one fresh pickaxe is no spare"
    );
    give(&mut w, 6, ItemKind::StonePickaxe, 1, Some(10));
    assert_eq!(plan::fresh_pickaxes(&w, r.spare_uses), 2);
    assert!(!plan::spares_due(&w, &r, false), "two fresh ones held");
    // No wood: never a trip for a spare.
    let mut bare = world::World::new();
    give(&mut bare, 0, ItemKind::StonePickaxe, 1, Some(120));
    give(&mut bare, 3, ItemKind::Cobblestone, 64, None);
    assert!(!plan::spares_due(&bare, &r, true));
}

/// Wall 3 (lanes 1 and 10 of race 45204423376): the portal is entered with 36 hunger points,
/// not the whole reserve of 48 (wall 4); unset, the reserve stands.
#[test]
fn the_portal_food_check_is_proportionate() {
    let mut r = rules();
    assert_eq!(r.food_reserve, 48);
    assert_eq!(plan::portal_food(&r), 36);
    assert!(plan::portal_food(&r) < r.food_reserve);
    r.portal_food = 0;
    assert_eq!(plan::portal_food(&r), r.food_reserve);
    r.portal_food = 99;
    assert_eq!(
        plan::portal_food(&r),
        r.food_reserve,
        "never over the reserve"
    );
}

/// Wall 1: the lava hunt's own stairs head for a known pool of ten along the longer axis until
/// it is within a leg, then (and with no pool) turn a quarter a leg. No terrain is read.
#[test]
fn own_stairs_head_for_the_pool_then_spiral() {
    use plan::{SPIRAL, own_heading};
    let feet = (55, 70, -133);
    assert_eq!(own_heading(feet, Some((118, -45, -99)), 0), (1, 0));
    assert_eq!(own_heading(feet, Some((60, -45, -99)), 3), (0, 1));
    assert_eq!(own_heading(feet, Some((58, -45, -130)), 2), SPIRAL[2]);
    let legs: Vec<_> = (0..5).map(|n| own_heading(feet, None, n)).collect();
    assert_eq!(legs, [(1, 0), (0, 1), (-1, 0), (0, -1), (1, 0)]);
}

fn table() -> Table {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let goals: Goals = toml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    Table::new(&goals).unwrap()
}

/// The cook phase's next step through the needs planner on the real goal table, with a table
/// and a furnace near or not.
fn cook_step(held: &[(ItemKind, i32)], table_near: bool, furnace_near: bool) -> String {
    use plan::make::{Choice, Counts, Wear, make_with_wear};
    let t = table();
    let counts: Counts = held.iter().copied().collect();
    let Some(goal) = plan::cook_goal(&counts, &t.survival) else {
        return "nothing raw".to_owned();
    };
    let near = move |k: data::BlockKind| match k {
        data::BlockKind::CraftingTable => table_near,
        data::BlockKind::Furnace => furnace_near,
        _ => false,
    };
    match make_with_wear(&t, &counts, &near, true, &Wear::default(), &goal) {
        Choice::Act(r) => r.id.clone(),
        Choice::Done => "done".to_owned(),
        Choice::Stuck => "stuck".to_owned(),
    }
}

/// Wall 4: a dozen raw porkchops and four raw chickens with the snapshot bot's pack. First the
/// planks that burn for all sixteen (11, from logs), then a furnace made and placed where the
/// bot stands, then the smelt; cooked food and nothing raw is nothing to cook.
#[test]
fn raw_meat_is_cooked_through_the_needs_planner() {
    use ItemKind::{
        BirchLog, Chicken, Cobblestone, CookedPorkchop, CraftingTable, Furnace, OakPlanks, Porkchop,
    };
    let r = table().survival;
    assert_eq!(r.meat_stock, 30);
    let pack = [
        (Porkchop, 12),
        (Chicken, 4),
        (BirchLog, 4),
        (Cobblestone, 64),
        (CraftingTable, 1),
    ];
    let counts: plan::make::Counts = pack.iter().copied().collect();
    assert_eq!(
        plan::eat::meat_pieces(&counts, &r),
        16,
        "raw chicken counts"
    );
    let fuel = plan::cook_goal(&counts, &r).unwrap();
    assert_eq!(fuel.id, "cook-fuel");
    assert_eq!(
        fuel.provides[0].1, 11,
        "16 pieces at 200 ticks, a plank burns 300"
    );
    let step = cook_step(&pack, false, false);
    assert!(
        step.starts_with("craft:") && step.ends_with("planks"),
        "{step}"
    );
    // The planks held: the furnace is made at a placed table, placed, and the meat smelted.
    let fuelled = [
        (Porkchop, 12),
        (Chicken, 4),
        (OakPlanks, 12),
        (Cobblestone, 64),
        (CraftingTable, 1),
    ];
    assert_eq!(
        plan::cook_goal(&fuelled.iter().copied().collect(), &r)
            .unwrap()
            .id,
        "cook"
    );
    assert_eq!(cook_step(&fuelled, false, false), "place-table");
    assert_eq!(cook_step(&fuelled, true, false), "craft:furnace");
    let mut with_furnace = fuelled.to_vec();
    with_furnace.push((Furnace, 1));
    assert_eq!(cook_step(&with_furnace, true, false), "place-furnace");
    let smelt = cook_step(&fuelled, true, true);
    assert!(smelt.starts_with("smelt:cooked_"), "{smelt}");
    assert_eq!(
        cook_step(&[(CookedPorkchop, 12), (OakPlanks, 4)], true, true),
        "nothing raw"
    );
    // The kit's ingots after the meat: three of the eight raw iron, in the same furnace.
    // Four planks are short of the shields' twelve and the iron's fuel: planks first.
    let short = [(CookedPorkchop, 12), (OakPlanks, 4), (ItemKind::RawIron, 8)];
    let fuel = plan::cook_goal(&short.iter().copied().collect(), &r).unwrap();
    assert_eq!((fuel.id.as_str(), fuel.provides[0].1), ("cook-fuel", 14));
    let ore = [
        (CookedPorkchop, 12),
        (OakPlanks, 16),
        (ItemKind::RawIron, 8),
    ];
    assert_eq!(r.kit_ingots, 3);
    let iron = plan::cook_goal(&ore.iter().copied().collect(), &r).unwrap();
    assert_eq!((iron.id.as_str(), iron.provides[0].1), ("cook-iron", 3));
    let step = cook_step(&ore, true, true);
    assert!(step.starts_with("smelt:iron_ingot"), "{step}");
    let done = [
        (CookedPorkchop, 12),
        (ItemKind::IronIngot, 3),
        (ItemKind::RawIron, 5),
    ];
    assert_eq!(r.kit_shields, 2);
    assert_ne!(cook_step(&done, true, true), "nothing raw", "the shields");
}

/// Wall 8: with the meat cooked and the ingots smelted, two shields are made at the cook's
/// table (planks from a held log first); a shield made counts as its ingot, so no more iron is
/// smelted for it; two held, or no ingot, is nothing to do.
#[test]
fn the_shields_are_made_at_the_cook_site() {
    use ItemKind::{CookedPorkchop, IronIngot, OakLog, OakPlanks, RawIron, Shield};
    let r = table().survival;
    let logs = [
        (CookedPorkchop, 30),
        (IronIngot, 3),
        (RawIron, 5),
        (OakLog, 4),
    ];
    let goal = plan::cook_goal(&logs.iter().copied().collect(), &r).unwrap();
    assert_eq!((goal.id.as_str(), goal.provides[0].1), ("cook-shield", 2));
    let step = cook_step(&logs, true, true);
    assert!(step.ends_with("planks"), "{step}");
    let planks = [(CookedPorkchop, 30), (IronIngot, 3), (OakPlanks, 16)];
    assert_eq!(cook_step(&planks, true, true), "craft:shield");
    // No table near: the held one is put down (none held: one is made).
    let mut carried = planks.to_vec();
    carried.push((ItemKind::CraftingTable, 1));
    assert_eq!(cook_step(&carried, false, true), "place-table");
    assert_eq!(cook_step(&planks, false, true), "craft:crafting_table");
    // One made: one more, from the two ingots left, with no smelt for the one spent.
    let one = [
        (CookedPorkchop, 30),
        (IronIngot, 2),
        (Shield, 1),
        (RawIron, 5),
        (OakPlanks, 10),
    ];
    assert_eq!(cook_step(&one, true, true), "craft:shield");
    let two = [
        (CookedPorkchop, 30),
        (IronIngot, 1),
        (Shield, 2),
        (RawIron, 5),
    ];
    assert_eq!(cook_step(&two, true, true), "nothing raw");
    let bare = [(CookedPorkchop, 30), (OakPlanks, 10)];
    assert_eq!(cook_step(&bare, true, true), "nothing raw");
}

/// Wall 4, race 45343519424 lane 2: nine porkchops with five oak planks first in the burn order
/// and twelve birch behind: the batch is the seven the oak burns for, then the birch takes the
/// rest; no fuel known, the whole batch.
#[test]
fn a_cook_batch_is_what_one_fuel_burns_for() {
    assert_eq!(plan::fuel_batch(Some(300), 5, 200, 9), 7);
    assert_eq!(plan::fuel_batch(Some(300), 12, 200, 9), 9);
    assert_eq!(plan::fuel_batch(Some(300), 0, 200, 9), 1);
    assert_eq!(plan::fuel_batch(None, 0, 200, 9), 9);
}

/// A chicken is game now (its meat is cooked before it is eaten), and raw chicken is still
/// never the food to eat.
#[test]
fn a_chicken_is_hunted_and_never_eaten_raw() {
    let r = rules();
    assert!(plan::hunt::game(data::EntityKind::Chicken, &r));
    assert!(r.unsafe_foods.contains(&ItemKind::Chicken));
    assert!(plan::eat::cooks(ItemKind::Chicken).is_some());
    assert!(plan::eat::cooks(ItemKind::CookedBeef).is_none());
}

/// The review of 2026-11-24: a hunt never cuts a scoop (a bucket in hand) or the walk into a lit
/// portal, and does cut a staircase or an explore.
#[test]
fn a_hunt_never_cuts_a_scoop() {
    use plan::{Task, hunt_may_cut};
    let scoop = Task::Scoop(Box::new(plan::scoop::Scoop::new((0, 64, 0), 0)));
    assert!(!hunt_may_cut(&scoop));
    let stairs = Task::Stairs(Box::new(plan::stairs::Stairs::new((1, 0), 0)));
    assert!(hunt_may_cut(&stairs));
    assert!(hunt_may_cut(&Task::Idle));
}

/// pit-up (race 50702632007 lane 2, boxed in a pit on a beach to no-progress): a relocation with
/// no walk takes stairs up under rock always, under the sky only when asked and walled in.
#[test]
fn a_relocation_in_a_pit_under_the_sky_climbs_only_when_asked() {
    use plan::relocate_up;
    assert!(relocate_up(false, false, false), "under rock, as before");
    assert!(relocate_up(false, true, false), "under rock, as before");
    assert!(!relocate_up(true, true, false), "off");
    assert!(relocate_up(true, true, true));
    assert!(
        !relocate_up(true, false, true),
        "open ground under the sky is no pit"
    );
}

/// The review of 2026-11-24: the portal's food check looks for animals only before the surface
/// stocking is over, under the open sky, and on its clock; a bot readied with its cooked meat
/// never walks away from its lit portal.
#[test]
fn the_portal_food_look_is_bounded() {
    use plan::portal_food_look;
    assert!(portal_food_look(false, 0, 6000, true));
    assert!(!portal_food_look(false, 6000, 6000, true), "the clock");
    assert!(!portal_food_look(false, 0, 6000, false), "under rock");
    assert!(!portal_food_look(true, 0, 6000, true), "readied");
}

/// cast-food (sprint 50622495641: 24 of 48 bots took cast first with 0 food points): cast first
/// looks for animals only when asked, under the floor, on the clock, while the look's walks go
/// somewhere, and never with dusk near.
#[test]
fn cast_first_looks_for_food_only_when_asked() {
    use plan::cast_food_look;
    assert!(!cast_food_look(0, 0, 0, 6000, false, false), "off");
    assert!(cast_food_look(36, 0, 0, 6000, false, false));
    assert!(cast_food_look(36, 35, 5999, 6000, false, false));
    assert!(
        !cast_food_look(36, 36, 0, 6000, false, false),
        "the floor held"
    );
    assert!(
        !cast_food_look(36, 0, 6000, 6000, false, false),
        "the clock"
    );
    assert!(
        !cast_food_look(36, 0, 0, 6000, true, false),
        "the look over"
    );
    assert!(!cast_food_look(36, 0, 0, 6000, false, true), "dusk near");
}

/// Wall 27 of fortress-search (#215: race 47924750683's rs-l04-b08 "stocked again" with 0 pieces
/// at night, then went down and into the Nether with nothing): short of half the stock at dusk,
/// the night is waited out, that night only; with the stock half held, or by day, not.
#[test]
fn short_of_meat_at_dusk_the_stocking_waits_the_night_out() {
    use plan::stock_waits_night;
    assert!(
        stock_waits_night(true, 0, 30, false, None, 1),
        "the first night"
    );
    assert!(
        stock_waits_night(true, 0, 30, false, Some(1), 1),
        "the same night"
    );
    assert!(
        !stock_waits_night(true, 0, 30, false, Some(1), 2),
        "one night a run"
    );
    assert!(!stock_waits_night(false, 0, 30, false, None, 1), "by day");
    // Raw meat to cook: the cook works by night (night.rs, the kit stocking at its cook).
    assert!(
        !stock_waits_night(true, 4, 30, true, None, 1),
        "the cook's work"
    );
    assert!(
        !stock_waits_night(true, 15, 30, false, None, 1),
        "half the stock held"
    );
}
