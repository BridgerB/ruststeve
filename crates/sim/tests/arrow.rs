//! Issue 76: the model's bow and arrows (crates/sim/src/arrow.rs): a full draw looses one arrow
//! along the look, its flight meets a mob's box, and the hit is the bot's `arrow` damage.

use data::{EntityKind, ItemKind};
use protocol::{C2s, S2c, decode};
use sim::{Config, In, Sim, Wire, flat_world};

const CONFIG: Config = Config {
    view_distance: 2,
    simulation_distance: 2,
    peaceful: false,
};

fn packets(out: Vec<Wire>) -> Vec<S2c> {
    out.iter()
        .filter_map(|w| decode(w.state, w.id, &w.body).ok())
        .collect()
}

fn send(sim: &mut Sim, p: C2s) -> Vec<S2c> {
    packets(sim.step(&In::Packet(p)).unwrap())
}

fn tick(sim: &mut Sim) -> Vec<S2c> {
    packets(sim.step(&In::Tick).unwrap())
}

/// Joined at (0.5, 64, 0.5) with a bow held (hotbar 0) and 16 arrows (hotbar 1), a skeleton
/// placed at `at`; its id.
fn joined(at: [f64; 3]) -> (Sim, i32) {
    joined_seeded(at, 3)
}

/// `joined` with the sim's seed chosen.
fn joined_seeded(at: [f64; 3], seed: u64) -> (Sim, i32) {
    let w = flat_world(2, 63).unwrap();
    let mut sim = Sim::new(CONFIG, w).seeded(seed);
    sim.survival.slots[36] = Some((ItemKind::Bow, 1));
    sim.survival.slots[37] = Some((ItemKind::Arrow, 16));
    sim.survival.held = 0;
    let id = sim.summon(EntityKind::Skeleton, at);
    for p in protocol::session::opening(775, "model", 0, "rs-test") {
        send(&mut sim, p);
    }
    send(&mut sim, C2s::LoginAcknowledged);
    send(&mut sim, C2s::SelectKnownPacks);
    send(&mut sim, C2s::FinishConfiguration);
    send(&mut sim, C2s::AcceptTeleportation { teleport_id: 1 });
    send(&mut sim, C2s::MovePlayerStatusOnly { flags: 1 });
    (sim, id)
}

fn release(sim: &mut Sim) -> Vec<S2c> {
    send(
        sim,
        C2s::PlayerAction {
            status: 5,
            pos: (0, 0, 0),
            face: 0,
            sequence: 0,
        },
    )
}

/// Draw for `ticks` along yaw 0 (south) at `pitch`, let go, then `flight` ticks.
fn shoot(sim: &mut Sim, pitch: f32, ticks: u32, flight: u32) -> Vec<S2c> {
    let mut seen = send(
        sim,
        C2s::UseItem {
            hand: 0,
            sequence: 1,
            yaw: 0.0,
            pitch,
        },
    );
    for _ in 0..ticks {
        seen.extend(tick(sim));
    }
    seen.extend(release(sim));
    for _ in 0..flight {
        seen.extend(tick(sim));
    }
    seen
}

fn arrows(sim: &Sim) -> i32 {
    sim.survival
        .slots
        .iter()
        .flatten()
        .filter(|(k, _)| *k == ItemKind::Arrow)
        .map(|(_, n)| *n)
        .sum()
}

#[test]
fn a_full_draw_hits_a_skeleton_20_south() {
    let (mut sim, id) = joined([0.5, 64.0, 20.5]);
    let seen = shoot(&mut sim, 0.0, 24, 30);
    let arrow_type = data::generated::registries::DAMAGE_TYPE
        .iter()
        .position(|n| *n == "arrow")
        .and_then(|i| i32::try_from(i).ok());
    assert!(
        seen.iter().any(|p| matches!(
            p,
            S2c::DamageEvent { entity_id, source_type, .. }
                if *entity_id == id && Some(*source_type) == arrow_type
        )),
        "no arrow damage on the skeleton"
    );
    assert_eq!(sim.survival.life.arrows_shot, 1);
    assert_eq!(sim.survival.life.arrow_hits, 1);
    assert_eq!(arrows(&sim), 15, "one arrow taken");
    // ceil(|v| x 2) at about 2.8 a tick after 7 ticks of drag: 6.
    let health = sim.survival.life.mobs.get(&id).map(|m| m.health);
    assert_eq!(health, Some(14.0));
}

#[test]
fn an_arrow_aimed_wide_misses() {
    let (mut sim, _) = joined([3.5, 64.0, 20.5]);
    shoot(&mut sim, 0.0, 24, 30);
    assert_eq!(sim.survival.life.arrows_shot, 1);
    assert_eq!(sim.survival.life.arrow_hits, 0);
}

#[test]
fn a_draw_too_short_looses_nothing() {
    let (mut sim, _) = joined([0.5, 64.0, 20.5]);
    shoot(&mut sim, 0.0, 1, 5);
    assert_eq!(sim.survival.life.arrows_shot, 0);
    assert_eq!(arrows(&sim), 16);
}

/// A skeleton 8 blocks off with the player in sight draws, looses and hits the player when a
/// case replay lets mobs shoot (`Life::mobs_shoot`); a placed one stays quiet otherwise.
#[test]
fn a_skeleton_in_sight_shoots_the_player_in_a_case() {
    let (mut sim, skeleton) = joined([0.5, 64.0, 8.5]);
    sim.survival.life.mobs_shoot = true;
    let mut caused = 0;
    for _ in 0..400 {
        caused += tick(&mut sim)
            .iter()
            .filter(|p| matches!(p, S2c::DamageEvent { entity_id: 1, cause: Some(c), .. } if *c == skeleton))
            .count();
    }
    assert!(caused >= 1, "no damage event named the skeleton");
    let life = &sim.survival.life;
    assert!(life.mob_arrows_shot >= 5, "shot {}", life.mob_arrows_shot);
    assert!(
        life.mob_arrows_landed >= 1,
        "landed {}",
        life.mob_arrows_landed
    );
    assert!(sim.health < 20.0, "health {}", sim.health);
    assert!(life.hurt_by.contains_key("arrow"));
}

#[test]
fn a_skeleton_does_not_shoot_unless_the_case_lets_it() {
    let (mut sim, _) = joined([0.5, 64.0, 8.5]);
    for _ in 0..200 {
        tick(&mut sim);
    }
    assert_eq!(sim.survival.life.mob_arrows_shot, 0);
}

/// #168 (rs-l06-b11): a skeleton's line of sight passes over a partial block's top. Its eye
/// (65.74 at z 8.5) looks at the player's (65.62 at z 0.5): beside the skeleton the line is
/// above a pointed dripstone's 0.6875, near the player it has sunk under it; a full cube stops
/// it anywhere.
#[test]
fn a_sight_line_passes_over_a_partial_block_and_not_through_it() {
    let state = |k: data::BlockKind| k.info().unwrap().default_state;
    let eye = [0.5, 65.74, 8.5];
    let head = [0.5, 65.62, 0.5];
    let (mut sim, _) = joined([0.5, 64.0, 8.5]);
    assert!(sim.sight(eye, head), "the open line");
    sim.setblock((0, 65, 7), state(data::BlockKind::PointedDripstone))
        .unwrap();
    assert_eq!(sim.sight_stop(eye, head), None, "over the tip's top");
    sim.setblock((0, 65, 7), state(data::BlockKind::Stone))
        .unwrap();
    assert_eq!(sim.sight_stop(eye, head), Some((0, 65, 7)), "a full cube");
    sim.setblock((0, 65, 7), 0).unwrap();
    sim.setblock((0, 65, 2), state(data::BlockKind::PointedDripstone))
        .unwrap();
    assert_eq!(
        sim.sight_stop(eye, head),
        Some((0, 65, 2)),
        "under the tip's top"
    );
}

/// #168 (rs-l06-b11): a skeleton's arrow, loosed 0.1 under its eye and climbing, flies over
/// the top of a partial block two cells ahead of it (a pointed dripstone, 0.6875) and still
/// lands; a full cube in that cell ends every arrow.
#[test]
fn a_skeletons_arrow_flies_over_a_partial_block_and_not_through_a_cube() {
    let state = |k: data::BlockKind| k.info().unwrap().default_state;
    let landed = |block: data::BlockKind| {
        let (mut sim, _) = joined([0.5, 64.0, 8.5]);
        sim.survival.life.mobs_shoot = true;
        sim.setblock((0, 65, 6), state(block)).unwrap();
        for _ in 0..400 {
            tick(&mut sim);
        }
        let life = &sim.survival.life;
        (life.mob_arrows_shot, life.mob_arrows_landed)
    };
    let (shot, hit) = landed(data::BlockKind::PointedDripstone);
    assert!(
        shot >= 5 && hit >= 1,
        "over the tip: shot {shot}, landed {hit}"
    );
    // A cube at eye height hides the player: nothing is shot at all.
    let (shot, hit) = landed(data::BlockKind::Stone);
    assert_eq!((shot, hit), (0, 0), "a cube in the way");
}

/// #168: a mob's arrow carries its own base damage (`AbstractArrow.setBaseDamageFromMob`, read
/// from the 26.1.2 jar: `power × 2 + random.triangle(difficulty id × 0.11, 0.57425)`, so 1.65 to
/// 2.79 on normal), and a hit takes `ceil(|velocity| × base)`. From 8 blocks the arrow lands at
/// about 1.5 a tick: 3, 4 or 5 health, not always the 3 of a flat base 2 (the recorded bots of
/// sprint 48983295016 lost 3, 4 and 5 to single arrows).
#[test]
fn a_skeletons_arrow_takes_three_to_five_health_and_not_always_the_same() {
    let mut taken = Vec::new();
    for seed in 1..=12u64 {
        let (mut sim, _) = joined_seeded([0.5, 64.0, 8.5], seed);
        sim.survival.life.mobs_shoot = true;
        for _ in 0..400 {
            let before = sim.health;
            tick(&mut sim);
            if sim.survival.life.mob_arrows_landed >= 1 {
                taken.push(before - sim.health);
                break;
            }
        }
    }
    assert!(taken.len() >= 8, "first hits in 12 seeds: {taken:?}");
    assert!(
        taken.iter().all(|d| (3.0..=5.0).contains(d)),
        "each first hit takes 3 to 5: {taken:?}"
    );
    assert!(
        taken.iter().any(|d| (d - taken[0]).abs() > 0.5),
        "the base damage varies from arrow to arrow: {taken:?}"
    );
}

/// #168 (rs-l05-b02, a jungle): a bamboo stalk is a column 3 of 16 wide, not a cube
/// (`BambooStalkBlock.getCollisionShape`, read from the 26.1.2 jar). A sight line through the
/// stalk's own column is stopped; one through the same cell beside the column is clear, as it
/// is for the skeleton that shot the recorded bot through a bamboo grove. A cube stops both.
#[test]
fn a_sight_line_passes_beside_a_bamboo_stalk_and_not_through_it() {
    let state = |k: data::BlockKind| k.info().unwrap().default_state;
    let (mut sim, _) = joined([0.5, 64.0, 8.5]);
    let [x0, z0, x1, z1] = sim::life::bamboo_stalk(0, 4);
    assert!((x1 - x0 - 0.1875).abs() < 1e-9 && (z1 - z0 - 0.1875).abs() < 1e-9);
    assert!(
        x0 >= 0.15 && x1 <= 0.85 && z0 >= 4.15 && z1 <= 4.85,
        "in its cell"
    );
    // Two level lines along z through cell (0, 65, 4): one down the stalk's middle, one 0.1
    // beside it and still inside the cell.
    let through = (x0 + x1) / 2.0;
    let beside = x1 + 0.1;
    let line = |x: f64| ([x, 65.5, 8.5], [x, 65.5, 0.5]);
    sim.setblock((0, 65, 4), state(data::BlockKind::Bamboo))
        .unwrap();
    let (a, b) = line(through);
    assert_eq!(sim.sight_stop(a, b), Some((0, 65, 4)), "through the stalk");
    let (a, b) = line(beside);
    assert_eq!(sim.sight_stop(a, b), None, "beside the stalk");
    sim.setblock((0, 65, 4), state(data::BlockKind::Stone))
        .unwrap();
    assert_eq!(
        sim.sight_stop(a, b),
        Some((0, 65, 4)),
        "a cube fills the cell"
    );
}

/// #168 (rs-l04-b02): a break in sight does not shorten a skeleton's wait. The jar's
/// `RangedBowAttackGoal.tick` counts `attackTime` down from 40 after a shot whether it sees its
/// target or not, then draws 20: 60 ticks from one arrow to the next. (The sim began a new
/// 20-tick draw whenever sight came back, and its bot took a second arrow 29 ticks after the
/// first where the recorded one had 40 and more.)
#[test]
fn a_break_in_sight_does_not_shorten_a_skeletons_wait() {
    let state = |k: data::BlockKind| k.info().unwrap().default_state;
    let (mut sim, _) = joined([0.5, 64.0, 8.5]);
    sim.survival.life.mobs_shoot = true;
    let mut ticks = 0;
    while sim.survival.life.mob_arrows_shot == 0 {
        tick(&mut sim);
        ticks += 1;
        assert!(ticks < 100, "no first arrow");
    }
    sim.setblock((0, 65, 4), state(data::BlockKind::Stone))
        .unwrap();
    for _ in 0..3 {
        tick(&mut sim);
    }
    sim.setblock((0, 65, 4), 0).unwrap();
    let mut gap = 3;
    while sim.survival.life.mob_arrows_shot == 1 {
        tick(&mut sim);
        gap += 1;
        assert!(gap < 200, "no second arrow");
    }
    assert_eq!(gap, 60, "ticks from the first arrow to the second");
}
