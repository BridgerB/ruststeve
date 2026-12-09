//! Issue 78, the food plan (docs/problems/food.md wall 1, G1): a leg's expected spend against the
//! food held, the cheapest cover seen, and the opening look's progress invariant.
//!
//! Hand-built world: stone to y 63, air from y 64, chunks -4 to 4; the bot stands at
//! (0.5, 64, 0.5) with a full bar (20) and saturation 5, the spawn's.

use std::sync::Arc;

use data::{BlockKind, EntityKind, ItemKind};
use plan::food::{self, Cover, FoodRules, Leg, Look, LookStep};
use plan::make::{Goals, SurvivalRules, Table};
use protocol::S2c;
use protocol::chunk::{Column, Paletted, Section};
use world::{Event, World};

fn table() -> Table {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let goals: Goals = toml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    Table::new(&goals).unwrap()
}

fn rules() -> SurvivalRules {
    table().survival
}

fn food_rules() -> FoodRules {
    FoodRules::compiled().unwrap()
}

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

fn world() -> World {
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
    let pos = [0.5, 64.0, 0.5];
    w.body = Some(physics::Body {
        pos,
        on_ground: true,
        ..physics::Body::default()
    });
    w.player.pos = Some(pos);
    w.player.health = Some(20.0);
    w.player.food = Some(20);
    w.player.saturation = Some(5.0);
    w
}

fn give(w: &mut World, slot: i16, item: ItemKind, n: i32) {
    w.inventory.slots.insert(slot, (item, n));
}

/// A crop at its last age: the block's first state plus its `age` index (age is the crop's
/// only property in the blocks report; `World::crop_age` reads it back).
fn ripe(w: &mut World, kind: BlockKind, c: (i32, i32, i32)) {
    let info = kind.info().unwrap();
    let age = info.properties.iter().find(|p| p.name == "age").unwrap();
    let last = u32::try_from(age.values.len() - 1).unwrap();
    w.step(&Event::Packet(S2c::BlockUpdate {
        pos: c,
        state: info.first_state + last,
    }));
    assert!(
        w.crop_age(world::BlockPos::new(c.0, c.1, c.2))
            .is_some_and(world::CropAge::ripe),
        "{kind:?} at {c:?} reads ripe"
    );
}

fn cow(w: &mut World, id: i32, pos: [f64; 3]) {
    w.step(&Event::Packet(S2c::AddEntity {
        id,
        uuid: [0; 16],
        kind: EntityKind::Cow.id(),
        x: pos[0],
        y: pos[1],
        z: pos[2],
        velocity: [0.0; 3],
    }));
}

/// The exhaustion rows mirror config/sprint.toml's, read from the same jar (probe 46115253148).
#[test]
fn the_exhaustion_rows_are_sprint_toml_s() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/sprint.toml");
    let sprint: toml::Table = toml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let ex = sprint["exhaustion"].as_table().unwrap();
    let f = food_rules().exhaustion;
    let v = |k: &str| ex[k].as_float().unwrap();
    assert_eq!(f.sprint_per_metre, v("sprint_per_metre"));
    assert_eq!(f.jump, v("jump"));
    assert_eq!(f.sprint_jump, v("sprint_jump"));
    assert_eq!(f.per_point, v("per_point"));
    assert!(food_rules().leg("opening").is_some());
}

/// The issue's first test: a 30-minute leg with 3 steak asks for more when the leg is a fighting
/// one (the blaze leg heals some 100 health: goals.toml `meat_stock`'s count, 14 blazes at 6 to
/// 8 health a kill), at 1.5 points a health point; 30 minutes of the opening's walk does not.
#[test]
fn a_30_minute_leg_with_3_steak_asks_for_more() {
    let r = rules();
    let f = food_rules();
    let mut w = world();
    give(&mut w, 36, ItemKind::CookedBeef, 3);
    let opening = f.leg("opening").unwrap();
    let fights = Leg {
        name: "fights".to_owned(),
        ticks: 36_000,
        rate_per_1000: opening.rate_per_1000,
        hurt_hp: 100.0,
        sprint_m: 0.0,
    };
    let p = food::plan(&w, &r, &f, &fights, &[]);
    // Held: the bar down to hungry_below (6), saturation 5, three steak at 8 and 12.8 each.
    assert!((p.have - (6.0 + 5.0 + 3.0 * 20.8)).abs() < 1e-3, "{p:?}");
    assert!(!p.covered(), "{}", p.say());
    assert!(p.gap > 80.0, "{}", p.say());
    let walk = Leg {
        hurt_hp: 0.0,
        ..fights
    };
    let q = food::plan(&w, &r, &f, &walk, &[]);
    assert!(q.covered(), "{}", q.say());
}

/// The issue's second test: a seen village's ripe carrots (six, 20 blocks off) are the cover over
/// a cow 60 blocks off: 6 × 2.71 carrots at 6.6 points in some 180 ticks against 2 beef at 4.8
/// in some 480.
#[test]
fn a_seen_village_s_carrots_beat_a_far_cow() {
    let r = rules();
    let f = food_rules();
    let mut w = world();
    for z in 0..6 {
        ripe(&mut w, BlockKind::Carrots, (20, 64, z));
    }
    cow(&mut w, 40, [60.5, 64.0, 0.5]);
    let p = food::plan(&w, &r, &f, f.leg("opening").unwrap(), &[]);
    assert!(!p.covered(), "{}", p.say());
    assert!(
        matches!(
            p.best(),
            Some(Cover::Crops {
                kind: BlockKind::Carrots,
                ..
            })
        ),
        "{}",
        p.say()
    );
    assert!(
        p.covers
            .iter()
            .any(|c| matches!(c, Cover::Hunt { entity: 40, .. })),
        "the cow is seen and ranked: {:?}",
        p.covers
    );
    // Only as many carrots as the gap wants are counted in.
    let Some(Cover::Crops { cells, .. }) = p.best() else {
        unreachable!()
    };
    assert!(cells.len() <= 6 && !cells.is_empty());
}

/// An unripe crop is no cover, and a crop under rock (no open face) is never seen (no X-ray).
#[test]
fn unripe_or_unseen_crops_are_no_cover() {
    let r = rules();
    let f = food_rules();
    let mut w = world();
    let info = BlockKind::Carrots.info().unwrap();
    w.step(&Event::Packet(S2c::BlockUpdate {
        pos: (5, 64, 0),
        state: info.first_state + 3,
    }));
    // A ripe one in the stone, sealed on every side.
    w.step(&Event::Packet(S2c::BlockUpdate {
        pos: (5, 40, 0),
        state: info.first_state + 7,
    }));
    let p = food::plan(&w, &r, &f, f.leg("opening").unwrap(), &[]);
    assert!(p.covers.is_empty(), "{:?}", p.covers);
}

/// The look's progress invariant: it ends after `look_dry_walks` walks in a row that gained no
/// food and saw no cover; a walk that gains food or sees a cover starts the count again.
#[test]
fn the_look_ends_when_its_walks_gain_nothing() {
    let rules = food_rules().plan;
    let mut look = Look::default();
    // The first walk has nothing behind it to judge.
    assert_eq!(look.walk(11.0, 0, &rules), LookStep::Walk);
    for _ in 1..rules.look_dry_walks {
        assert_eq!(look.walk(11.0, 0, &rules), LookStep::Walk);
    }
    assert_eq!(look.walk(11.0, 0, &rules), LookStep::Over);
    assert_eq!(look.walks, rules.look_dry_walks);
    // Over stays over.
    assert_eq!(look.walk(30.0, 2, &rules), LookStep::Over);

    let mut look = Look::default();
    for i in 0..3 * rules.look_dry_walks {
        // Food gained on every walk: never over.
        assert_eq!(look.walk(11.0 + f64::from(i), 0, &rules), LookStep::Walk);
    }
    let mut look2 = Look::default();
    for _ in 0..3 * rules.look_dry_walks {
        // A cover in sight on every walk: never over by the invariant.
        assert_eq!(look2.walk(11.0, 1, &rules), LookStep::Walk);
    }
}

fn race_plan() -> plan::Plan {
    plan::Plan::with_table(plan::Aim::Race, Arc::new(table()))
}

fn notes(p: &plan::Plan) -> Vec<String> {
    p.events_since(0)
        .iter()
        .map(|e| format!("{}: {} ({})", e.tick, e.what, e.why))
        .collect()
}

/// G1 through the planner: with the opening's logs held and food enough for the opening leg
/// (here three steak), the first stocking notes its food plan, covered, and is stocked at once:
/// no look for animals.
#[test]
fn a_covered_opening_goes_on_without_a_look() {
    let mut w = world();
    give(&mut w, 36, ItemKind::OakLog, 32);
    give(&mut w, 37, ItemKind::CookedBeef, 3);
    w.held = 0;
    let mut p = race_plan();
    for _ in 0..3 {
        let _ = p.step(&w);
    }
    let all = notes(&p);
    assert!(
        all.iter().any(|n| n.contains("food plan (opening leg")),
        "{all:#?}"
    );
    assert!(all.iter().any(|n| n.contains(": stocked (")), "{all:#?}");
    assert!(
        !all.iter().any(|n| n.contains("look for")),
        "no look: {all:#?}"
    );
}

/// G1 through the planner: with nothing to eat held and ripe carrots in reach, the first
/// stocking digs them (its ledger names the crop), not a walk out for animals.
#[test]
fn a_short_opening_digs_ripe_carrots_in_reach() {
    let mut w = world();
    give(&mut w, 36, ItemKind::OakLog, 32);
    w.held = 0;
    ripe(&mut w, BlockKind::Carrots, (2, 64, 0));
    let mut p = race_plan();
    for _ in 0..3 {
        let _ = p.step(&w);
    }
    let all = notes(&p);
    assert!(
        all.iter()
            .any(|n| n.contains("food: dig crop Carrots at (2, 64, 0)")),
        "{all:#?}"
    );
    assert!(!all.iter().any(|n| n.contains(": stocked (")), "{all:#?}");
}

/// Wall 2's world: a two-high pocket at y 40 in the stone, the bot in it hungry (10) with
/// nothing to eat and no saturation, the run begun on the surface at y 64.
fn under_rock_world() -> World {
    let mut w = world();
    for y in [40, 41] {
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
    w.player.food = Some(10);
    w.player.saturation = Some(0.0);
    w
}

fn stocked_plan() -> plan::Plan {
    let mut p = race_plan();
    p.stocked = true;
    p.origin = Some([0.5, 64.0, 0.5]);
    p
}

/// Wall 2: an empty-pack bot hungry under rock with no animal in view goes up for food, by
/// stairs whose reason says so; "under rock" is from its walked start and the seen roof.
#[test]
fn hungry_under_rock_with_nothing_held_goes_up_for_food() {
    let w = under_rock_world();
    assert!(food::under_rock(&w, [0.5, 64.0, 0.5], 8));
    assert!(
        !food::under_rock(&w, [0.5, 44.0, 0.5], 8),
        "within the margin of the start"
    );
    let mut p = stocked_plan();
    for _ in 0..3 {
        let _ = p.step(&w);
    }
    let all = notes(&p);
    assert!(
        all.iter().any(|n| n.contains(": food: up for food (")),
        "{all:#?}"
    );
    assert!(
        all.iter()
            .any(|n| n.contains("up for food: hungry under rock with nothing safe held")),
        "the stairs say why: {all:#?}"
    );
}

/// Wall 2 never preempts a fight: with a zombie in range, defend is chosen and no food note
/// fires.
#[test]
fn a_zombie_in_range_is_answered_before_any_trip_up() {
    let mut w = under_rock_world();
    w.step(&Event::Packet(S2c::AddEntity {
        id: 77,
        uuid: [0; 16],
        kind: EntityKind::Zombie.id(),
        x: 2.5,
        y: 40.0,
        z: 0.5,
        velocity: [0.0; 3],
    }));
    let mut p = stocked_plan();
    for _ in 0..3 {
        let _ = p.step(&w);
    }
    let all = notes(&p);
    assert!(all.iter().any(|n| n.contains("defend")), "{all:#?}");
    assert!(
        !all.iter().any(|n| n.contains(": food:")),
        "no food note: {all:#?}"
    );
}

/// Wall 2's invariant: the way up ends with "food: no way up" once `up_stall_tasks` choices in a
/// row gained no height.
#[test]
fn the_way_up_fails_fast_when_it_gains_no_height() {
    let w = under_rock_world();
    let stall = food_rules().plan.up_stall_tasks;
    let mut p = stocked_plan();
    p.food_up.since = Some(0);
    p.food_up.best_y = Some(40);
    p.food_up.stalls = stall - 1;
    let _ = p.step(&w);
    let all = notes(&p);
    assert!(
        all.iter()
            .any(|n| n.contains(": food: no way up (") && n.contains("with no height gained")),
        "{all:#?}"
    );
    assert!(p.food_up.rest_until > 0);
}

fn animal(w: &mut World, id: i32, kind: EntityKind, pos: [f64; 3]) {
    w.step(&Event::Packet(S2c::AddEntity {
        id,
        uuid: [0; 16],
        kind: kind.id(),
        x: pos[0],
        y: pos[1],
        z: pos[2],
        velocity: [0.0; 3],
    }));
}

fn clock(w: &mut World, day_time: i64) {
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

/// The opening with 32 logs held, nothing to eat, by day.
fn opening_world() -> World {
    let mut w = world();
    give(&mut w, 36, ItemKind::OakLog, 32);
    w.held = 0;
    clock(&mut w, 1000);
    w
}

/// Wall 3, rs-l01-b07 (race 46203958484, cold): two polar bears 37 and 59 off were the food
/// plan's covers, and the look turned between them every 160 ticks for 15,000. A polar bear
/// fights back: it is no cover and no prey, and the look says so once.
#[test]
fn polar_bears_are_no_cover_and_no_prey() {
    let r = rules();
    let f = food_rules();
    let mut w = opening_world();
    animal(&mut w, 50, EntityKind::PolarBear, [37.5, 64.0, 0.5]);
    animal(&mut w, 51, EntityKind::PolarBear, [-58.5, 64.0, 0.5]);
    animal(&mut w, 52, EntityKind::PolarBear, [6.5, 64.0, 0.5]);
    let p = food::plan(&w, &r, &f, f.leg("opening").unwrap(), &[]);
    assert!(p.covers.is_empty(), "{:?}", p.covers);
    assert!(plan::hunt::prey(&w, &r, 24.0, &[]).is_empty());
    let mut pl = race_plan();
    for _ in 0..3 {
        let _ = pl.step(&w);
    }
    let all = notes(&pl);
    assert_eq!(
        all.iter()
            .filter(|n| n.contains(": hunt: skip polar_bear (fights back) ("))
            .count(),
        1,
        "{all:#?}"
    );
    assert!(
        !all.iter().any(|n| n.contains("food: walk toward")),
        "{all:#?}"
    );
}

/// Wall 3: the look holds its animal. With cow 61 held, the walk goes to it, not to cow 60,
/// which now ranks first.
#[test]
fn the_look_holds_its_animal() {
    let mut w = opening_world();
    animal(&mut w, 60, EntityKind::Cow, [40.5, 64.0, 0.5]);
    animal(&mut w, 61, EntityKind::Cow, [-60.5, 64.0, 0.5]);
    let mut p = race_plan();
    p.food_look.target = Some(61);
    let _ = p.step(&w);
    let all = notes(&p);
    let walks: Vec<&String> = all
        .iter()
        .filter(|n| n.contains("food: walk toward"))
        .collect();
    assert!(
        walks
            .first()
            .is_some_and(|n| n.contains("food: walk toward (-61, 64, 0)")),
        "{all:#?}"
    );
    assert_eq!(p.food_look.target, Some(61));
}

/// Wall 3: a walk toward an animal is a look walk like any other; with no food gained the look
/// ends after `look_dry_walks` of them.
#[test]
fn walks_toward_an_animal_count_as_dry_look_walks() {
    let f = food_rules();
    let mut w = opening_world();
    animal(&mut w, 60, EntityKind::Cow, [40.5, 64.0, 0.5]);
    let mut p = race_plan();
    p.food_look.have = Some(11.0);
    p.food_look.walks = f.plan.look_dry_walks;
    p.food_look.dry = f.plan.look_dry_walks - 1;
    p.food_look.noted = true;
    let _ = p.step(&w);
    let all = notes(&p);
    assert!(
        all.iter()
            .any(|n| n.contains(": food look over (") && n.contains("no food gained")),
        "{all:#?}"
    );
    assert!(all.iter().any(|n| n.contains(": stocked (")), "{all:#?}");
}

/// Wall 3, rs-l02-b13 (race 46203958484, badlands): it walked toward far rabbits into the night
/// and a creeper killed it at 13,580. At dusk the look ends and the stocking goes on.
#[test]
fn the_look_ends_at_dusk() {
    let mut w = opening_world();
    clock(&mut w, 12_500);
    animal(&mut w, 60, EntityKind::Rabbit, [40.5, 64.0, 0.5]);
    let mut p = race_plan();
    let _ = p.step(&w);
    let all = notes(&p);
    assert!(
        all.iter()
            .any(|n| n.contains(": food look over (") && n.contains("; dusk)")),
        "{all:#?}"
    );
    assert!(
        !all.iter().any(|n| n.contains("food: walk toward")),
        "{all:#?}"
    );
}

/// Wall 5 (race 46214363674, pale-garden rs-l02-b11 at health 1 and food 0 from 30,600): a
/// starving bot under the danger line with no foe near goes up for food, and says so.
#[test]
fn at_danger_health_with_no_foe_it_still_goes_up_for_food() {
    let mut w = under_rock_world();
    w.player.health = Some(1.0);
    w.player.food = Some(0);
    let mut p = stocked_plan();
    for _ in 0..3 {
        let _ = p.step(&w);
    }
    let all = notes(&p);
    assert!(
        all.iter()
            .any(|n| n.contains(": food: up at danger health, no foe (")),
        "{all:#?}"
    );
    assert!(
        all.iter().any(|n| n.contains(": food: up for food (")),
        "{all:#?}"
    );
}

/// Wall 5: at health 1 with a zombie in range the bot neither goes up nor strikes: defend's
/// retreat under the danger line has no strike, and no food note fires.
#[test]
fn at_danger_health_with_a_foe_it_neither_goes_up_nor_strikes() {
    let mut w = under_rock_world();
    w.player.health = Some(1.0);
    w.player.food = Some(0);
    w.step(&Event::Packet(S2c::AddEntity {
        id: 78,
        uuid: [0; 16],
        kind: EntityKind::Zombie.id(),
        x: 2.0,
        y: 40.0,
        z: 0.5,
        velocity: [0.0; 3],
    }));
    let mut p = stocked_plan();
    let mut attacks = 0;
    for _ in 0..40 {
        let _ = p.step(&w);
        attacks += p
            .take_acts()
            .iter()
            .filter(|a| matches!(a, world::Act::Attack { .. }))
            .count();
    }
    let all = notes(&p);
    assert_eq!(attacks, 0, "{all:#?}");
    assert!(
        !all.iter().any(|n| n.contains(": food:")),
        "no food note: {all:#?}"
    );
}

/// Wall 5's third rule: at health 1 a walk over powder snow is refused, with the reason. The bot
/// stands on the surface (the run began there), starving, inside a ring of powder snow two out:
/// every walk away crosses it.
#[test]
fn at_danger_health_a_walk_over_powder_snow_is_refused() {
    let mut w = opening_world();
    w.inventory.slots.clear();
    w.player.health = Some(1.0);
    w.player.food = Some(0);
    w.player.saturation = Some(0.0);
    for x in -2..=2 {
        for z in -2..=2 {
            if i32::max(i32::abs(x), i32::abs(z)) == 2 {
                w.step(&Event::Packet(S2c::BlockUpdate {
                    pos: (x, 63, z),
                    state: state(BlockKind::PowderSnow),
                }));
            }
        }
    }
    let mut p = stocked_plan();
    p.origin = Some([0.5, 64.0, 0.5]);
    for _ in 0..3 {
        let _ = p.step(&w);
    }
    let all = notes(&p);
    assert!(
        all.iter()
            .any(|n| n.contains(": food: no safe way at danger health (")
                && n.contains("powder snow")),
        "{all:#?}"
    );
}

/// Wall 5 row (c), rs-l02-b11 (race 46214363674): after a dry trip, at food 0 with nothing held,
/// the bot waits: no stairs down and no walk to ore in the rest, and the wait is noted once.
#[test]
fn at_food_zero_a_dry_trip_s_rest_never_hands_back_a_dig() {
    let mut w = under_rock_world();
    w.player.food = Some(0);
    w.player.health = Some(1.0);
    give(&mut w, 36, ItemKind::StonePickaxe, 1);
    let mut p = stocked_plan();
    p.food_up.rest_until = 50_000;
    for t in 0..20 {
        w.ticks = t;
        let _ = p.step(&w);
    }
    let all = notes(&p);
    assert_eq!(
        all.iter()
            .filter(|n| n.contains(": food: wait at food 0 ("))
            .count(),
        1,
        "{all:#?}"
    );
    assert!(
        !all.iter()
            .any(|n| n.contains("stairs down") || n.contains("walk to Some(")),
        "no dig: {all:#?}"
    );
}

/// Wall 5 row (c): with food 1 the rest is the rest as before (a hungry bot that is not starving
/// may dig on), so the wait is for food 0 only.
#[test]
fn above_food_zero_the_rest_is_as_before() {
    let mut w = under_rock_world();
    w.player.food = Some(1);
    let mut p = stocked_plan();
    p.food_up.rest_until = 50_000;
    let _ = p.step(&w);
    let all = notes(&p);
    assert!(
        !all.iter().any(|n| n.contains("food: wait at food 0")),
        "{all:#?}"
    );
}

// >>> sight (78 on 76's rule)
/// A cave two high carved in the stone at (x, y, z), sealed: no face of it shows to the bot.
fn sealed_cave(w: &mut World, (x, y, z): (i32, i32, i32)) -> [f64; 3] {
    for yy in [y, y + 1] {
        w.step(&Event::Packet(S2c::BlockUpdate {
            pos: (x, yy, z),
            state: state(BlockKind::Air),
        }));
    }
    [f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5]
}

/// The sight rule (#76) for the food plan: the server tracks animals through rock, so a cow
/// sealed in a cave 14 under the bot is never a cover, while one on the surface 30 off is; the
/// planner notes the sealed one once ("not in sight, never a target") and walks to neither
/// through rock.
#[test]
fn a_sealed_animal_is_never_a_cover() {
    let r = rules();
    let f = food_rules();
    let mut w = opening_world();
    let deep = sealed_cave(&mut w, (5, 50, 0));
    cow(&mut w, 60, deep);
    assert!(!plan::seen::entity_id_seen(&w, 60), "the cave is sealed");
    let p = food::plan(&w, &r, &f, f.leg("opening").unwrap(), &[]);
    assert!(!p.covered(), "{}", p.say());
    assert!(
        p.covers.is_empty(),
        "a sealed cow is no cover: {:?}",
        p.covers
    );
    cow(&mut w, 61, [30.5, 64.0, 0.5]);
    let p = food::plan(&w, &r, &f, f.leg("opening").unwrap(), &[]);
    assert!(
        p.covers
            .iter()
            .all(|c| !matches!(c, Cover::Hunt { entity: 60, .. })),
        "{:?}",
        p.covers
    );
    assert!(
        p.covers
            .iter()
            .any(|c| matches!(c, Cover::Hunt { entity: 61, .. })),
        "the surface cow is seen and a cover: {:?}",
        p.covers
    );
    let mut pl = race_plan();
    for _ in 0..3 {
        let _ = pl.step(&w);
    }
    let all = notes(&pl);
    assert_eq!(
        all.iter()
            .filter(|n| n.contains(": not in sight, never a target: Cow 60 ("))
            .count(),
        1,
        "{all:#?}"
    );
}
// <<< sight

/// Wall 7 (#203): starving (food at or under `unripe_when_food_at_most`), an unripe potato or
/// carrot crop is a cover for its one drop, after any ripe one; a beetroot (seeds only) never
/// is, nor an unripe crop under rock. Over the line, an unripe crop is still no cover.
#[test]
fn starving_an_unripe_crop_is_a_cover_after_the_ripe() {
    let r = rules();
    let f = food_rules();
    let at = |w: &mut World, kind: BlockKind, c: (i32, i32, i32), age: u32| {
        let info = kind.info().unwrap();
        w.step(&Event::Packet(S2c::BlockUpdate {
            pos: c,
            state: info.first_state + age,
        }));
    };
    let mut w = world();
    w.player.food = Some(5);
    w.player.saturation = Some(0.0);
    at(&mut w, BlockKind::Potatoes, (5, 64, 0), 4);
    at(&mut w, BlockKind::Potatoes, (6, 64, 0), 5);
    at(&mut w, BlockKind::Beetroots, (5, 64, 2), 1);
    at(&mut w, BlockKind::Potatoes, (5, 40, 0), 4);
    assert!(f.starving(&w));
    let p = food::plan(&w, &r, &f, f.leg("opening").unwrap(), &[]);
    let crops: Vec<_> = p
        .covers
        .iter()
        .filter_map(|c| match c {
            Cover::Crops { kind, cells, .. } => Some((*kind, cells.clone())),
            Cover::Hunt { .. } => None,
        })
        .collect();
    assert_eq!(crops.len(), 1, "{:?}", p.covers);
    assert_eq!(crops[0].0, BlockKind::Potatoes);
    assert!(
        crops[0].1.iter().all(|c| c.1 == 64),
        "never the one under rock: {:?}",
        crops[0].1
    );
    // A ripe one comes first.
    at(&mut w, BlockKind::Potatoes, (7, 64, 0), 7);
    let p = food::plan(&w, &r, &f, f.leg("opening").unwrap(), &[]);
    let first = p.covers.iter().find_map(|c| match c {
        Cover::Crops { cells, .. } => cells.first().copied(),
        Cover::Hunt { .. } => None,
    });
    assert_eq!(first, Some((7, 64, 0)));

    // Over the line: unripe crops are no cover.
    let mut w = world();
    w.player.food = Some(7);
    at(&mut w, BlockKind::Potatoes, (5, 64, 0), 4);
    assert!(!f.starving(&w));
    let p = food::plan(&w, &r, &f, f.leg("opening").unwrap(), &[]);
    assert!(p.covers.is_empty(), "{:?}", p.covers);
}

/// Wall 7 (#203): a crop seen is taken outside the look. The look resting after a dry trip, at
/// food 4 with nothing held, a ripe potato in reach is dug, noted; starving, so is an unripe one.
#[test]
fn a_crop_in_reach_is_dug_while_the_look_rests() {
    let at = |w: &mut World, c: (i32, i32, i32), age: u32| {
        let info = BlockKind::Potatoes.info().unwrap();
        w.step(&Event::Packet(S2c::BlockUpdate {
            pos: c,
            state: info.first_state + age,
        }));
    };
    for age in [7, 4] {
        let mut w = world();
        w.player.food = Some(4);
        w.player.saturation = Some(0.0);
        w.player.health = Some(12.0);
        give(&mut w, 36, ItemKind::StonePickaxe, 1);
        w.held = 0;
        clock(&mut w, 1000);
        at(&mut w, (2, 64, 0), age);
        let mut p = stocked_plan();
        p.food_up.rest_until = 50_000;
        for t in 0..3 {
            w.ticks = t;
            let _ = p.step(&w);
        }
        let all = notes(&p);
        assert!(
            all.iter()
                .any(|n| n.contains(": food: crop outside the look (in reach) (the look resting")),
            "age {age}: {all:#?}"
        );
        let dig = if age == 7 {
            ": food: dig crop Potatoes at (2, 64, 0)"
        } else {
            ": food: dig unripe crop Potatoes at (2, 64, 0)"
        };
        assert!(all.iter().any(|n| n.contains(dig)), "age {age}: {all:#?}");
    }
}
