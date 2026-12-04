//! The bow against mobs (issue 76, plan::volley) and sprint wall L2 (a creeper outranks any
//! fight), on hand-built worlds: stone to y 63, air over it (the feet at 64), the bot holding a
//! bow (hotbar 0) and 16 arrows (hotbar 1), a skeleton on a stone pillar out of a strike's reach.

use std::sync::Arc;

use data::{BlockKind, EntityKind, ItemKind};
use plan::bow::{self, Stage};
use plan::defend::{Defend, DefendStatus, Stance};
use plan::make::{Goals, SurvivalRules, Table};
use plan::volley::{self, Bar, VolleyState};
use protocol::S2c;
use protocol::chunk::{Column, Paletted, Section};
use world::{Act, Event, World};

fn rules() -> SurvivalRules {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let goals: Goals = toml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    Table::new(&goals).unwrap().survival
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

fn set(w: &mut World, c: (i32, i32, i32), k: BlockKind) {
    w.step(&Event::Packet(S2c::BlockUpdate {
        pos: c,
        state: state(k),
    }));
}

const SKELETON: i32 = 20;
const FEET: [f64; 3] = [0.5, 64.0, 0.5];
/// On a pillar 7 high at (0, 10): its feet 5.4 over the eye.
const ON_PILLAR: [f64; 3] = [0.5, 71.0, 10.5];

fn add(w: &mut World, id: i32, kind: EntityKind, pos: [f64; 3]) {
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

/// The plain: stone 0 to 63, air over, 5 by 5 columns; the pillar; the bot armed at `FEET`.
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
    for x in -2..=2 {
        for z in -2..=2 {
            w.step(&Event::Packet(S2c::LevelChunkWithLight {
                x,
                z,
                column: Arc::clone(&col),
            }));
        }
    }
    for y in 64..71 {
        set(&mut w, (0, y, 10), BlockKind::Stone);
    }
    w.inventory.slots.insert(36, (ItemKind::Bow, 1));
    w.inventory.slots.insert(37, (ItemKind::Arrow, 16));
    w.held = 0;
    w.body = Some(physics::Body {
        pos: FEET,
        on_ground: true,
        ..physics::Body::default()
    });
    w.player.pos = Some(FEET);
    w.player.health = Some(20.0);
    w.player.food = Some(20);
    w
}

fn armed_with_skeleton() -> World {
    let mut w = world();
    add(&mut w, SKELETON, EntityKind::Skeleton, ON_PILLAR);
    w
}

fn by_bow(w: &World, r: &SurvivalRules) -> Defend {
    let mut d = Defend::new(w, SKELETON, EntityKind::Skeleton, r, 0);
    d.by_bow = true;
    d
}

fn notes(v: &mut VolleyState) -> Vec<String> {
    v.notes
        .drain(..)
        .map(|(w, y)| format!("{w}: {y}"))
        .collect()
}

/// Draws and lets go one arrow from `t`: the bow in hand, the use, the draw held full with the
/// look heard, the release. Returns the release's tick.
fn shoot_once(
    v: &mut VolleyState,
    w: &mut World,
    d: &mut Defend,
    r: &SurvivalRules,
    t: u64,
) -> u64 {
    let (c, act, s) = v.step(w, r, d, t).expect("the volley takes the tick");
    assert_eq!(s, DefendStatus::Running);
    assert!(act.is_none(), "{act:?}");
    assert!(!c.forward && !c.jump, "standing still to shoot");
    let (_, act, _) = v.step(w, r, d, t + 1).expect("settle");
    assert_eq!(act, Some(Act::UseItem), "the draw begins");
    let aim = v.doing.as_ref().map(|s| s.aim).expect("a shot");
    #[allow(clippy::cast_possible_truncation)]
    {
        w.player.yaw = aim.yaw as f32;
    }
    w.player.pitch = aim.pitch;
    for k in t + 2..t + 1 + bow::DRAW_HOLD {
        let (_, act, _) = v.step(w, r, d, k).expect("drawing");
        assert!(act.is_none(), "held at {k}: {act:?}");
        assert!(matches!(
            v.doing.as_ref().map(|s| s.stage),
            Some(Stage::Draw { .. })
        ));
    }
    let at = t + 1 + bow::DRAW_HOLD;
    let (_, act, _) = v.step(w, r, d, at).expect("released");
    assert_eq!(act, Some(Act::ReleaseUse), "let go at full power");
    at
}

#[test]
fn a_skeleton_on_a_pillar_is_shot_and_a_hurt_is_the_hit() {
    let r = rules();
    let mut w = armed_with_skeleton();
    let mut d = by_bow(&w, &r);
    let mut v = VolleyState::default();
    let at = shoot_once(&mut v, &mut w, &mut d, &r, 1);
    let told = notes(&mut v);
    assert!(
        told.iter()
            .any(|n| n.starts_with("volley: aim at Skeleton 20")),
        "{told:?}"
    );
    assert!(
        told.iter()
            .any(|n| n.starts_with("volley: shot at Skeleton 20")),
        "{told:?}"
    );
    assert_eq!((v.shots, v.flights.len()), (1, 1));
    // No hurt yet: in flight, nothing judged.
    v.watch(&w, &r, at + 2);
    assert_eq!((v.hits, v.misses), (0, 0));
    // The server's damage event from the bot's arrow (damage type 0: "arrow").
    w.step(&Event::Packet(S2c::DamageEvent {
        entity_id: SKELETON,
        source_type: 0,
        cause: Some(1),
        direct: Some(99),
    }));
    v.watch(&w, &r, at + 4);
    assert_eq!((v.hits, v.misses), (1, 0));
    assert_eq!(v.hit_now, vec![SKELETON]);
    assert!(
        notes(&mut v)
            .iter()
            .any(|n| n.starts_with("volley: hit Skeleton 20"))
    );
    // Its death after the hit is a kill, one arrow a kill.
    w.step(&Event::Packet(S2c::EntityEvent {
        id: SKELETON,
        status: 3,
    }));
    v.watch(&w, &r, at + 5);
    assert_eq!(v.kills, 1);
    assert_eq!(v.arrows_per_kill(), Some(1.0));
    assert_eq!(v.by_kind, vec![(EntityKind::Skeleton, 1, 1)]);
    assert!(
        notes(&mut v)
            .iter()
            .any(|n| n.starts_with("volley: kill Skeleton 20"))
    );
}

#[test]
fn a_melee_strike_is_no_arrow_hit_and_a_gone_mob_is_not_counted() {
    let r = rules();
    let mut w = armed_with_skeleton();
    let mut d = by_bow(&w, &r);
    let mut v = VolleyState::default();
    let at = shoot_once(&mut v, &mut w, &mut d, &r, 1);
    // A swing's damage (player_attack) is no arrow's.
    let attack = data::generated::registries::DAMAGE_TYPE
        .iter()
        .position(|n| *n == "player_attack")
        .unwrap();
    w.step(&Event::Packet(S2c::DamageEvent {
        entity_id: SKELETON,
        source_type: i32::try_from(attack).unwrap(),
        cause: Some(1),
        direct: Some(1),
    }));
    v.watch(&w, &r, at + 2);
    assert_eq!(v.hits, 0);
    // Gone from the entities with no hurt heard: out of sight, neither a hit nor a miss.
    w.step(&Event::Packet(S2c::RemoveEntities {
        ids: vec![SKELETON],
    }));
    v.watch(&w, &r, at + 3);
    assert_eq!((v.hits, v.misses, v.unseen), (0, 0, 1));
}

#[test]
fn four_misses_leave_the_foe_alone() {
    let r = rules();
    let mut w = armed_with_skeleton();
    let mut d = by_bow(&w, &r);
    let mut v = VolleyState::default();
    let mut t = 1;
    for n in 1..=r.volley_misses {
        let at = shoot_once(&mut v, &mut w, &mut d, &r, t);
        let ticks = u64::from(v.flights.last().unwrap().ticks);
        v.watch(&w, &r, at + ticks + 21);
        assert_eq!(v.misses, n);
        t = at + ticks + 22;
        // Each step after the watch keeps the driven tick in line (no gap).
        v.driven_at = t - 1;
    }
    assert!(v.refused(SKELETON, t));
    assert!(
        notes(&mut v)
            .iter()
            .any(|n| n.starts_with("volley: Skeleton 20 left alone"))
    );
    assert_eq!(
        volley::bar(&w, &r, SKELETON, EntityKind::Skeleton, true, true),
        Some(Bar::Refused)
    );
}

#[test]
fn no_draw_under_danger_health() {
    // Wall 21 off: the shooter on the pillar is the bow's only while the bot is whole.
    let r = SurvivalRules {
        bow_answer: false,
        ..rules()
    };
    let mut w = armed_with_skeleton();
    w.player.health = Some(r.danger_health);
    assert_eq!(
        volley::bar(&w, &r, SKELETON, EntityKind::Skeleton, false, false),
        Some(Bar::Danger)
    );
    let mut d = by_bow(&w, &r);
    let mut v = VolleyState::default();
    for t in 1..40 {
        if let Some((_, act, _)) = v.step(&w, &r, &mut d, t) {
            assert_ne!(act, Some(Act::UseItem), "a draw under danger health at {t}");
        }
    }
    assert_eq!(v.shots, 0);
}

#[test]
fn a_creeper_in_its_radius_lets_a_draw_go() {
    let r = rules();
    let mut w = armed_with_skeleton();
    let mut d = by_bow(&w, &r);
    let mut v = VolleyState::default();
    v.step(&w, &r, &mut d, 1).unwrap();
    let (_, act, _) = v.step(&w, &r, &mut d, 2).unwrap();
    assert_eq!(act, Some(Act::UseItem));
    add(&mut w, 30, EntityKind::Creeper, [-5.5, 64.0, 0.5]);
    assert!(matches!(
        volley::bar(&w, &r, SKELETON, EntityKind::Skeleton, false, false),
        Some(Bar::Creeper(30, _))
    ));
    v.step(&w, &r, &mut d, 3);
    assert_eq!(v.acts, vec![Act::ReleaseUse], "the draw let go");
    assert!(v.doing.is_none());
    assert!(
        notes(&mut v)
            .iter()
            .any(|n| n.starts_with("volley: draw on Skeleton 20 let go"))
    );
}

#[test]
fn no_draw_while_a_melee_foe_presses() {
    let r = rules();
    let mut w = armed_with_skeleton();
    add(&mut w, 31, EntityKind::Zombie, [2.5, 64.0, 0.5]);
    assert_eq!(
        volley::bar(&w, &r, SKELETON, EntityKind::Skeleton, false, false),
        Some(Bar::Pressed(31, EntityKind::Zombie))
    );
}

#[test]
fn a_bow_about_to_break_is_never_drawn() {
    let r = rules();
    let mut w = armed_with_skeleton();
    let max = data::generated::item_props::max_damage(ItemKind::Bow);
    w.inventory.wear.insert(
        36,
        protocol::slot::Wear {
            damage: Some(max - 1),
            max_damage: None,
        },
    );
    assert_eq!(volley::bow_uses(&w), Some(1));
    assert_eq!(
        volley::bar(&w, &r, SKELETON, EntityKind::Skeleton, false, true),
        Some(Bar::Worn(1))
    );
    w.inventory.slots.remove(&37);
    w.inventory.wear.clear();
    assert_eq!(
        volley::bar(&w, &r, SKELETON, EntityKind::Skeleton, false, true),
        Some(Bar::NoArrows)
    );
}

#[test]
fn endermen_creepers_and_the_dragon_are_never_shot() {
    let r = rules();
    for k in [
        EntityKind::Enderman,
        EntityKind::Creeper,
        EntityKind::EnderDragon,
    ] {
        assert!(volley::never_shot(k, &r), "{k:?}");
    }
    assert!(!volley::never_shot(EntityKind::Blaze, &r));
    // A ghast is shot (bow-mobs wall 3), but only by the bow: never in `ranged`.
    assert!(!volley::never_shot(EntityKind::Ghast, &r));
    assert!(r.shot_only.contains(&EntityKind::Ghast));
    assert!(!r.ranged.contains(&EntityKind::Ghast));
}

// bow-mobs wall 12: a shooter passed with a bow and arrows held is named with why.
#[test]
fn a_shooter_the_volley_passes_is_named_with_why() {
    // Wall 21 off: a level shooter is the melee's.
    let r = SurvivalRules {
        bow_answer: false,
        ..rules()
    };
    let v = VolleyState::default();
    // Over the reach: shot, so not passed.
    let w = armed_with_skeleton();
    assert_eq!(volley::passed_shooter(&w, &r, &v, &[], &[], 1), None);
    // On the level 8 off, not shooting: the melee's.
    let mut w = world();
    add(&mut w, SKELETON, EntityKind::Skeleton, [0.5, 64.0, 8.5]);
    let p = volley::passed_shooter(&w, &r, &v, &[], &[], 1);
    assert!(
        p.as_ref().is_some_and(|x| x.0 == SKELETON
            && x.3
                == "not shooting, not over the strike reach, not out of melee reach, not answered"),
        "{p:?}"
    );
    // Noted once: a passed id is not named again.
    let v = VolleyState {
        passed: vec![SKELETON],
        ..VolleyState::default()
    };
    assert_eq!(volley::passed_shooter(&w, &r, &v, &[], &[], 1), None);
    // A creeper in its radius: the bar.
    let v = VolleyState::default();
    add(&mut w, 30, EntityKind::Creeper, [-5.5, 64.0, 0.5]);
    let p = volley::passed_shooter(&w, &r, &v, &[], &[], 1);
    assert!(
        p.as_ref()
            .is_some_and(|x| x.3.starts_with("barred: Creeper")),
        "{p:?}"
    );
}

#[test]
fn the_shot_foe_is_one_the_melee_leaves() {
    // Wall 21 off: a level shooter is the melee's.
    let r = SurvivalRules {
        bow_answer: false,
        ..rules()
    };
    let w = armed_with_skeleton();
    let v = VolleyState::default();
    // Over the reach: the bow's.
    assert_eq!(
        volley::shot_foe(&w, &r, &v, &[], &[], 1),
        Some((SKELETON, EntityKind::Skeleton))
    );
    // Ignored for another reason (the way home, rods held): never.
    assert_eq!(volley::shot_foe(&w, &r, &v, &[], &[SKELETON], 1), None);
    // On the level 10 off: the melee's, unless wall 30 left it alone.
    let mut w = world();
    add(&mut w, SKELETON, EntityKind::Skeleton, [0.5, 64.0, 8.5]);
    assert_eq!(volley::shot_foe(&w, &r, &v, &[], &[], 1), None);
    assert_eq!(
        volley::shot_foe(&w, &r, &v, &[SKELETON], &[], 1),
        Some((SKELETON, EntityKind::Skeleton))
    );
    // A creeper in its radius: no shot begun.
    add(&mut w, 30, EntityKind::Creeper, [-5.5, 64.0, 0.5]);
    assert_eq!(volley::shot_foe(&w, &r, &v, &[SKELETON], &[], 1), None);
}

#[test]
fn an_unseen_cell_stops_the_flight() {
    let w = world();
    // Inside the stone, every neighbour full: never seen, so rock (no X-ray).
    assert!(volley::blocks_flight(&w, (0, 30, 0)));
    assert!(!volley::blocks_flight(&w, (0, 66, 3)));
    // Under the ground: the whole aim is blocked.
    let size = bow::body_of(EntityKind::Skeleton).unwrap();
    let mut blocked = |c: (i32, i32, i32)| volley::blocks_flight(&w, c);
    let a = bow::aim_moving(
        FEET,
        [0.5, 50.0, 10.5],
        [0.0; 3],
        size,
        3.0,
        24.0,
        &mut blocked,
    );
    assert!(matches!(a, Err(bow::Miss::Blocked(_))), "{a:?}");
}

#[test]
fn our_stuck_arrow_is_picked_up_in_sight() {
    let r = rules();
    let mut w = armed_with_skeleton();
    let mut d = by_bow(&w, &r);
    let mut v = VolleyState::default();
    let at = shoot_once(&mut v, &mut w, &mut d, &r, 1);
    // The arrow appears by the eye on the release, then lies 5 off.
    add(&mut w, 99, EntityKind::Arrow, [0.5, 65.5, 1.5]);
    v.watch(&w, &r, at + 1);
    assert_eq!(v.ours.len(), 1, "taken as ours");
    // It lands 5 off: followed there, then lying still it is stuck after STUCK_TICKS.
    w.entities.get_mut(&99).unwrap().pos = [0.5, 64.05, 5.5];
    v.watch(&w, &r, at + 10);
    assert_eq!(v.ours.first().map(|o| o.since), Some(at + 10));
    // An arrow that appears long after a release is not ours.
    add(&mut w, 98, EntityKind::Arrow, [0.5, 65.5, 1.5]);
    v.watch(&w, &r, at + 11);
    assert_eq!(v.ours.len(), 1);
    w.step(&Event::Packet(S2c::RemoveEntities { ids: vec![98] }));
    assert!(
        v.pickable(&w, &r, at + 15).is_empty(),
        "not yet still long enough"
    );
    let p = v.pickable(&w, &r, at + 40);
    assert_eq!(p.len(), 1, "{p:?}");
    assert_eq!(p[0].1, (0, 64, 5));
    // A foe near: no pickup walk.
    assert!(v.collect(&w, &r, false, at + 40).is_none());
}

/// Sprint wall L2: a defend on a zombie hands itself to a creeper inside `flee_radius`.
#[test]
fn a_creeper_in_its_radius_outranks_the_fight() {
    let r = rules();
    let mut w = world();
    add(&mut w, 31, EntityKind::Zombie, [2.5, 64.0, 0.5]);
    let mut d = Defend::new(&w, 31, EntityKind::Zombie, &r, 0);
    assert_eq!(d.stance, Stance::Fight);
    add(&mut w, 30, EntityKind::Creeper, [-5.5, 64.0, 0.5]);
    let (_, act, status) = d.step(&w, &r, 1);
    assert_eq!(status, DefendStatus::Running);
    assert!(act.is_none(), "no swing beside a creeper: {act:?}");
    assert_eq!(
        (d.foe, d.kind, d.stance),
        (30, EntityKind::Creeper, Stance::Retreat)
    );
    assert_eq!(d.creeper_ranks, 1);
    assert!(
        d.notes
            .iter()
            .any(|n| n.starts_with("creeper ranks first: Creeper 30")),
        "{:?}",
        d.notes
    );
}

/// Sprint wall L2: a retreat from a creeper is never handed to a mob that presses the bot while
/// the creeper is still inside its radius.
#[test]
fn a_pressing_mob_waits_for_the_creeper_to_clear() {
    let r = rules();
    let mut w = world();
    add(&mut w, 30, EntityKind::Creeper, [-5.5, 64.0, 0.5]);
    let mut d = Defend::new(&w, 30, EntityKind::Creeper, &r, 0);
    assert_eq!(d.stance, Stance::Retreat);
    add(&mut w, 31, EntityKind::Zombie, [2.5, 64.0, 0.5]);
    for t in 1..5 {
        d.step(&w, &r, t);
        assert_eq!(d.foe, 30, "still the creeper at {t}: {:?}", d.notes);
    }
    // The creeper gone: the zombie is the defend's.
    w.step(&Event::Packet(S2c::RemoveEntities { ids: vec![30] }));
    let (_, _, status) = d.step(&w, &r, 6);
    assert!(
        d.foe == 31 || status == DefendStatus::Done,
        "{:?} {status:?}",
        d.notes
    );
}

/// Bow-mobs wall 2: an arrow never hurts an enderman (it teleports), so none is drawn at one and
/// none is aimed through one: its box on the line is a block.
#[test]
fn an_enderman_is_never_a_target_nor_shot_through() {
    let r = rules();
    let mut w = world();
    add(&mut w, SKELETON, EntityKind::Skeleton, [0.5, 64.0, 8.5]);
    let skeleton = w.entities[&SKELETON].clone();
    assert!(volley::aim_at(&w, FEET, &skeleton, r.volley_max_range).is_ok());
    add(&mut w, 40, EntityKind::Enderman, [0.5, 64.0, 4.5]);
    let a = volley::aim_at(&w, FEET, &skeleton, r.volley_max_range);
    assert!(matches!(a, Err(bow::Miss::Blocked(_))), "{a:?}");
    assert_eq!(
        volley::shot_foe(&w, &r, &VolleyState::default(), &[SKELETON], &[], 1),
        None
    );
    // The enderman itself, provoked or not: never shot.
    assert!(volley::never_shot(EntityKind::Enderman, &r));
    assert_eq!(
        volley::bar(&w, &r, 40, EntityKind::Enderman, false, true),
        Some(Bar::Kind(EntityKind::Enderman))
    );
}

/// A draw left under way when an escape or another row took the task is let go, noted: the bow
/// is never held drawn through whatever runs next.
#[test]
fn a_draw_outside_the_defend_is_let_go() {
    let r = rules();
    let mut w = armed_with_skeleton();
    let mut d = by_bow(&w, &r);
    let mut v = VolleyState::default();
    v.step(&w, &r, &mut d, 1).unwrap();
    let (_, act, _) = v.step(&w, &r, &mut d, 2).unwrap();
    assert_eq!(act, Some(Act::UseItem));
    w.player.health = Some(20.0);
    v.let_go_outside("escape");
    assert_eq!(v.acts, vec![Act::ReleaseUse]);
    assert!(v.doing.is_none());
    assert_eq!(v.let_go, 1);
    // Nothing drawn: nothing to let go.
    v.acts.clear();
    v.let_go_outside("escape");
    assert!(v.acts.is_empty());
}

fn table() -> Arc<plan::make::Table> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let goals: Goals = toml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    Arc::new(Table::new(&goals).unwrap())
}

/// The whole planner, `Plan::step` a tick at a time: the defend row is begun by the bow on the
/// skeleton over the reach, and the draw (`use_item`) follows. Returns the acts and the notes.
fn run_plan(w: &mut World, ticks: u64) -> (Vec<Act>, Vec<String>) {
    run_plan_from(w, ticks, |_| {})
}

fn run_plan_from(
    w: &mut World,
    ticks: u64,
    setup: impl FnOnce(&mut plan::Plan),
) -> (Vec<Act>, Vec<String>) {
    let mut p = plan::Plan::with_table(plan::Aim::Race, table());
    setup(&mut p);
    let mut acts = Vec::new();
    for t in 0..ticks {
        w.ticks = 1000 + t;
        w.session.server_ticks = 1000 + t;
        p.step(w);
        acts.extend(p.take_acts());
    }
    let told = p
        .events
        .iter()
        .map(|e| format!("{}: {}", e.what, e.why))
        .collect();
    (acts, told)
}

#[test]
fn the_planner_shoots_the_skeleton_on_the_pillar() {
    let mut w = armed_with_skeleton();
    let (acts, told) = run_plan(&mut w, 20);
    assert!(
        told.iter()
            .any(|n| n.starts_with("defend Skeleton 20 (by the bow)")),
        "{told:?}"
    );
    assert!(
        told.iter()
            .any(|n| n.contains("volley: aim at Skeleton 20")),
        "{told:?}"
    );
    assert!(acts.contains(&Act::UseItem), "the draw begins: {acts:?}");
}

#[test]
fn the_planner_never_draws_with_a_creeper_in_its_radius() {
    let mut w = armed_with_skeleton();
    add(&mut w, 30, EntityKind::Creeper, [-5.5, 64.0, 0.5]);
    let (acts, told) = run_plan(&mut w, 20);
    assert!(
        !acts.contains(&Act::UseItem),
        "a draw beside a creeper: {told:?}"
    );
    assert!(
        !told.iter().any(|n| n.contains("volley: aim at")),
        "{told:?}"
    );
    assert!(
        told.iter().any(|n| n.starts_with("defend Creeper 30")),
        "{told:?}"
    );
}

/// The lead: the place pushed on by the seen velocity over the sample's age and one tick; still
/// with no sample.
#[test]
fn the_lead_is_from_the_sample_s_age_and_one_tick() {
    let mut w = armed_with_skeleton();
    w.ticks = 100;
    let e = w.entities[&SKELETON].clone();
    assert_eq!(volley::lead(&w, &e), (ON_PILLAR, [0.0; 3]));
    let e = world::Entity {
        seen_vel: Some([0.2, 0.0, 0.0]),
        seen_vel_at: Some(98),
        ..e
    };
    let (pos, vel) = volley::lead(&w, &e);
    assert_eq!(vel, [0.2, 0.0, 0.0]);
    assert!((pos[0] - (ON_PILLAR[0] + 0.6)).abs() < 1e-9, "{pos:?}");
}

const GHAST: i32 = 50;
/// A ghast about 24 off over the plain, its feet 6 over the ground; off the pillar's line (the
/// pillar at x 0, z 10, up to 70, would stand in the flight from `FEET`).
const GHAST_AT: [f64; 3] = [12.5, 70.0, 20.5];

fn armed_with_ghast() -> World {
    let mut w = world();
    add(&mut w, GHAST, EntityKind::Ghast, GHAST_AT);
    w
}

fn ghast_by_bow(w: &World, r: &SurvivalRules) -> Defend {
    let mut d = Defend::new(w, GHAST, EntityKind::Ghast, r, 0);
    d.by_bow = true;
    d
}

/// Bow-mobs wall 3: a ghast in sight and in range is the bow's foe, shot, and its kill counts
/// arrows by kind.
#[test]
fn a_ghast_in_sight_in_range_is_shot() {
    let r = rules();
    let mut w = armed_with_ghast();
    let v = VolleyState::default();
    assert_eq!(
        volley::shot_foe(&w, &r, &v, &[], &[], 1),
        Some((GHAST, EntityKind::Ghast))
    );
    assert_eq!(
        volley::bar(&w, &r, GHAST, EntityKind::Ghast, false, true),
        None
    );
    let mut d = ghast_by_bow(&w, &r);
    let mut v = VolleyState::default();
    let at = shoot_once(&mut v, &mut w, &mut d, &r, 1);
    let told = notes(&mut v);
    assert!(
        told.iter()
            .any(|n| n.starts_with("volley: shot at Ghast 50")),
        "{told:?}"
    );
    // Two arrow hurts (10 health, 5 to 6 a full-draw arrow), the second its death: one kill,
    // two arrows, by kind.
    w.step(&Event::Packet(S2c::DamageEvent {
        entity_id: GHAST,
        source_type: 0,
        cause: Some(1),
        direct: Some(99),
    }));
    v.watch(&w, &r, at + 8);
    assert_eq!(v.hits, 1);
    v.driven_at = at + 9;
    // The second shot later on the server's clock: its hurt is its own, not the first's.
    w.session.server_ticks = 5;
    let at = shoot_once(&mut v, &mut w, &mut d, &r, at + 10);
    w.step(&Event::Packet(S2c::DamageEvent {
        entity_id: GHAST,
        source_type: 0,
        cause: Some(1),
        direct: Some(98),
    }));
    v.watch(&w, &r, at + 8);
    let hits = v.hits;
    assert_eq!(hits, 2, "{:?}", notes(&mut v));
    w.step(&Event::Packet(S2c::EntityEvent {
        id: GHAST,
        status: 3,
    }));
    v.watch(&w, &r, at + 9);
    assert_eq!(v.by_kind, vec![(EntityKind::Ghast, 1, 2)]);
    assert!(
        notes(&mut v)
            .iter()
            .any(|n| n.starts_with("volley: kill Ghast 50")),
    );
}

#[test]
fn a_ghast_out_of_range_or_unseen_is_not_shot() {
    let r = rules();
    let v = VolleyState::default();
    // 57 off on the diagonal: over shot_only_max_range.
    let mut w = world();
    add(&mut w, GHAST, EntityKind::Ghast, [40.5, 75.0, 40.5]);
    assert!(r.shot_only_max_range < 57.0);
    assert_eq!(volley::shot_foe(&w, &r, &v, &[], &[], 1), None);
    // Inside the stone, never seen (no X-ray).
    let mut w = world();
    add(&mut w, GHAST, EntityKind::Ghast, [0.5, 30.0, 20.5]);
    assert_eq!(volley::shot_foe(&w, &r, &v, &[], &[], 1), None);
    // Behind a wall: no flight through it.
    let mut w = armed_with_ghast();
    for x in -10..=10 {
        for y in 64..=100 {
            set(&mut w, (x, y, 12), BlockKind::Stone);
        }
    }
    assert_eq!(volley::shot_foe(&w, &r, &v, &[], &[], 1), None);
    // Ignored for another reason (the way home): never.
    let w = armed_with_ghast();
    assert_eq!(volley::shot_foe(&w, &r, &v, &[], &[GHAST], 1), None);
}

/// A ghast is never the melee defend's: not in `ranged`, so `foe_except` never takes it from
/// afar, and a defend begun on it by the bow is always the volley's tick (never a walk at it).
#[test]
fn a_ghast_is_never_a_melee_defend_target() {
    let r = rules();
    let w = armed_with_ghast();
    assert_eq!(plan::defend::foe_except(&w, &r, &[], &[]), None);
    let mut d = ghast_by_bow(&w, &r);
    let mut v = VolleyState::default();
    for t in 1..10 {
        let (c, _, s) = v.step(&w, &r, &mut d, t).expect("the volley's tick");
        assert_eq!(s, DefendStatus::Running);
        assert!(!c.forward, "a step toward the ghast at {t}");
    }
}

/// Bow-mobs wall 3: a ghast within `defend_radius` (4) is no melee foe (`foe_except`'s near
/// branch skips `shot_only` kinds); a zombie as near still is one.
#[test]
fn a_ghast_within_four_is_never_a_melee_foe_and_a_zombie_still_is() {
    let r = rules();
    let mut w = world();
    add(&mut w, GHAST, EntityKind::Ghast, [0.5, 64.0, 3.5]);
    assert_eq!(plan::defend::foe_except(&w, &r, &[], &[]), None);
    add(&mut w, 31, EntityKind::Zombie, [3.5, 64.0, 0.5]);
    assert_eq!(
        plan::defend::foe_except(&w, &r, &[], &[]),
        Some((31, EntityKind::Zombie))
    );
}

/// The whole planner: a ghast within `defend_radius` begins no melee defend and draws no swing
/// (a defend by the bow may be begun; that is the volley's).
#[test]
fn the_planner_never_melees_a_ghast_within_four() {
    let mut w = world();
    add(&mut w, GHAST, EntityKind::Ghast, [0.5, 64.0, 3.5]);
    let (acts, told) = run_plan(&mut w, 20);
    assert!(
        !told
            .iter()
            .any(|n| n.starts_with("defend Ghast") && !n.contains("(by the bow)")),
        "{told:?}"
    );
    assert!(
        !acts.iter().any(|a| matches!(a, Act::Attack { .. })),
        "{acts:?}"
    );
}

#[test]
fn the_planner_shoots_a_ghast_in_range() {
    let mut w = armed_with_ghast();
    let (acts, told) = run_plan(&mut w, 20);
    assert!(
        told.iter()
            .any(|n| n.starts_with("defend Ghast 50 (by the bow)")),
        "{told:?}"
    );
    assert!(acts.contains(&Act::UseItem), "the draw begins: {acts:?}");
}

/// On the way home (issue 19d) no ghast is shot at: the trip's cover takes it.
#[test]
fn the_home_trip_never_shoots_a_ghast() {
    let mut w = armed_with_ghast();
    let (acts, told) = run_plan_from(&mut w, 20, |p| {
        p.ender.phase = plan::endermen::EnderPhase::Home;
        p.ender.home.top_up_over = true;
    });
    assert!(
        !acts.contains(&Act::UseItem),
        "a draw on the trip: {told:?}"
    );
    assert!(
        !told.iter().any(|n| n.contains("volley: aim at Ghast")),
        "{told:?}"
    );
    assert!(
        !told.iter().any(|n| n.starts_with("defend Ghast")),
        "{told:?}"
    );
}

/// The director's term for ghasts: a fireball heading at the bot during a draw lets the draw go
/// and the volley steps out of its line; one flying away bars nothing.
#[test]
fn a_fireball_at_the_bot_lets_a_ghast_draw_go_for_a_dodge() {
    let r = rules();
    let mut w = armed_with_ghast();
    let mut d = ghast_by_bow(&w, &r);
    let mut v = VolleyState::default();
    v.step(&w, &r, &mut d, 1).unwrap();
    let (_, act, _) = v.step(&w, &r, &mut d, 2).unwrap();
    assert_eq!(act, Some(Act::UseItem));
    // Flying away from the bot: no bar, the draw holds.
    add(&mut w, 60, EntityKind::Fireball, [0.5, 66.0, 10.5]);
    w.entities.get_mut(&60).unwrap().velocity = Some([0.0, 0.0, 1.0]);
    assert_eq!(
        volley::bar(&w, &r, GHAST, EntityKind::Ghast, false, false),
        None
    );
    v.step(&w, &r, &mut d, 3).unwrap();
    assert!(v.acts.is_empty(), "{:?}", v.acts);
    // Heading at the bot.
    w.entities.get_mut(&60).unwrap().velocity = Some([0.0, 0.0, -1.0]);
    assert!(matches!(
        volley::bar(&w, &r, GHAST, EntityKind::Ghast, false, false),
        Some(Bar::Fireball(60, _))
    ));
    let (c, act, s) = v.step(&w, &r, &mut d, 4).expect("the dodge");
    assert_eq!(v.acts, vec![Act::ReleaseUse], "the draw let go");
    assert!(act.is_none());
    assert_eq!(s, DefendStatus::Running);
    assert!(c.forward, "stepping out of the line");
    assert!(v.doing.is_none());
    assert_eq!(v.dodges, 1);
    let told = notes(&mut v);
    assert!(
        told.iter()
            .any(|n| n.starts_with("volley: draw on Ghast 50 let go")),
        "{told:?}"
    );
    assert!(
        told.iter()
            .any(|n| n.starts_with("volley: dodge fireball 60")),
        "{told:?}"
    );
    // The dodge holds its yaw; no new draw while the ball is in line.
    let (c2, act, _) = v.step(&w, &r, &mut d, 5).unwrap();
    assert_eq!((c2.forward, c2.yaw), (true, c.yaw));
    assert_ne!(act, Some(Act::UseItem));
    assert_eq!(v.dodges, 1, "one fireball, one dodge");
}

/// The body's middle at `FEET` (defend's figure: 0.9 over the feet).
const MID: [f64; 3] = [FEET[0], FEET[1] + 0.9, FEET[2]];

/// A fireball of `kind` 8 east of the bot, `off` to the south of its middle, flying west.
fn ball_west(w: &mut World, id: i32, kind: EntityKind, off: f64) {
    add(w, id, kind, [FEET[0] + 8.0, MID[1], FEET[2] + off]);
    w.entities.get_mut(&id).unwrap().velocity = Some([-1.0, 0.0, 0.0]);
}

/// Bow-mobs wall 3: the one finder (defend's and the volley's) takes a ghast's fireball within
/// `LARGE_FIREBALL_CLEAR` (2: its blast's reach, the jar) and a blaze's within `DODGE_CLEAR`
/// (1.5, measured); one passing wider of either is left.
#[test]
fn the_finder_takes_a_ghast_fireball_within_its_blast_reach() {
    use plan::defend::{DODGE_CLEAR, LARGE_FIREBALL_CLEAR, fireball_in_line};
    const { assert!(DODGE_CLEAR < 1.8 && 1.8 < LARGE_FIREBALL_CLEAR) };
    let mut w = world();
    ball_west(&mut w, 60, EntityKind::Fireball, 1.8);
    let b = fireball_in_line(&w, MID, &[]).expect("a ghast fireball 1.8 off is in line");
    assert_eq!((b.id, b.kind, b.known), (60, EntityKind::Fireball, true));
    assert_eq!(
        fireball_in_line(&w, MID, &[60]),
        None,
        "skipped once answered"
    );
    let mut w = world();
    ball_west(&mut w, 61, EntityKind::SmallFireball, 1.8);
    assert_eq!(
        fireball_in_line(&w, MID, &[]),
        None,
        "a blaze's 1.8 off passes"
    );
    let mut w = world();
    ball_west(&mut w, 62, EntityKind::Fireball, 2.5);
    assert_eq!(
        fireball_in_line(&w, MID, &[]),
        None,
        "a ghast's 2.5 off passes"
    );
    // No velocity heard: the spawn's is taken (it flies away here, so nothing).
    let mut w = world();
    add(
        &mut w,
        63,
        EntityKind::Fireball,
        [FEET[0] + 8.0, MID[1], FEET[2]],
    );
    let e = w.entities.get_mut(&63).unwrap();
    e.velocity = None;
    e.spawn_velocity = Some([1.0, 0.0, 0.0]);
    assert_eq!(
        fireball_in_line(&w, MID, &[]),
        None,
        "flying away by its spawn"
    );
}

const BLAZE: i32 = 40;

/// A blaze fight on the plain, 6 north of the bot, in the fight stance.
fn blaze_fight(w: &mut World, r: &SurvivalRules) -> Defend {
    add(
        w,
        BLAZE,
        EntityKind::Blaze,
        [FEET[0], FEET[1], FEET[2] - 6.0],
    );
    assert!(r.ranged.contains(&EntityKind::Blaze) && r.shooter_dodge);
    let mut d = Defend::new(w, BLAZE, EntityKind::Blaze, r, 0);
    d.stance = Stance::Fight;
    d
}

/// Bow-mobs wall 3: defend's own dodge steps out of a ghast's fireball in a blaze fight, noted
/// and counted apart from a blaze's.
#[test]
fn a_blaze_fight_dodges_a_ghast_fireball_in_line() {
    let r = rules();
    let mut w = world();
    let mut d = blaze_fight(&mut w, &r);
    ball_west(&mut w, 60, EntityKind::Fireball, 0.0);
    let (c, _, s) = d.step(&w, &r, 1);
    assert_eq!(s, DefendStatus::Running);
    assert!(c.forward, "stepping out of the line");
    assert_eq!((d.dodges, d.large_dodges), (1, 1));
    assert!(
        d.notes
            .iter()
            .any(|n| n.starts_with("dodge ghast fireball 60")),
        "{:?}",
        d.notes
    );
}

/// A blaze's small fireball is dodged as before, and not counted as a ghast's.
#[test]
fn a_blaze_fight_still_dodges_a_small_fireball() {
    let r = rules();
    let mut w = world();
    let mut d = blaze_fight(&mut w, &r);
    ball_west(&mut w, 61, EntityKind::SmallFireball, 0.0);
    let (c, _, _) = d.step(&w, &r, 1);
    assert!(c.forward, "stepping out of the line");
    assert_eq!((d.dodges, d.large_dodges), (1, 0));
    assert!(
        !d.notes
            .iter()
            .any(|n| n.starts_with("dodge ghast fireball")),
        "{:?}",
        d.notes
    );
}

/// A ghast's fireball passing wide (2.5 off, past its blast's reach) is no dodge.
#[test]
fn a_ghast_fireball_passing_wide_is_no_dodge() {
    let r = rules();
    let mut w = world();
    let mut d = blaze_fight(&mut w, &r);
    ball_west(&mut w, 62, EntityKind::Fireball, 2.5);
    d.step(&w, &r, 1);
    assert_eq!((d.dodges, d.large_dodges), (0, 0));
}

// Wall 19: cold 47254904170 b07's new bow was on the cursor (the hold's swap into the hotbar) when
// the next tick's bar read no bow, and the skeleton was left alone ("no shot ... (NoBow)").
#[test]
fn a_bow_on_the_cursor_is_held_through_its_swap() {
    let r = rules();
    let mut w = armed_with_skeleton();
    w.inventory.slots.remove(&36);
    w.inventory.carried = Some((ItemKind::Bow, 1));
    assert!(plan::volley::bow_uses(&w).is_some());
    let mut d = by_bow(&w, &r);
    let mut v = VolleyState::default();
    let (_, act, s) = v
        .step(&w, &r, &mut d, 1)
        .expect("the volley takes the tick");
    assert_eq!(s, DefendStatus::Running);
    assert!(matches!(act, Some(Act::Click { .. })), "{act:?}");
    let told = notes(&mut v);
    assert!(
        told.iter()
            .any(|n| n.starts_with("volley: the bow on the cursor, the hold goes on")),
        "{told:?}"
    );
    assert!(!told.iter().any(|n| n.contains("no shot")), "{told:?}");
    assert_eq!(v.cursor_bows, 1);
}

// bow-mobs wall 21: a shooter past defend_radius is shot back, not closed on, hurt or not.
#[test]
fn a_hurt_bot_answers_a_shooter_with_the_bow() {
    // bow_answer is off in goals.toml (unproven in races); the path is tested switched on.
    let r = SurvivalRules {
        bow_answer: true,
        ..rules()
    };
    assert!(!rules().bow_answer);
    let v = VolleyState::default();
    // On the level 9.5 off (clear of the pillar), whole: the melee's (an answer at any health cost the funnel).
    let mut w = world();
    add(&mut w, SKELETON, EntityKind::Skeleton, [3.5, 64.0, 9.5]);
    assert!(!volley::answers(&w, &r, SKELETON));
    assert_eq!(volley::shot_foe(&w, &r, &v, &[], &[], 1), None);
    // Hurt under engage_health: shot back, and the volley takes a melee defend's ticks on it.
    w.player.health = Some(r.engage_health - 1.0);
    assert!(volley::answers(&w, &r, SKELETON));
    assert_eq!(
        volley::shot_foe(&w, &r, &v, &[], &[], 1),
        Some((SKELETON, EntityKind::Skeleton))
    );
    let melee = Defend::new(&w, SKELETON, EntityKind::Skeleton, &r, 0);
    assert!(!melee.by_bow);
    assert!(volley::melee_cannot_reach(
        &w,
        &r,
        &melee,
        w.entities.get(&SKELETON).unwrap()
    ));
    let mut melee = melee;
    let mut mv = VolleyState::default();
    assert!(
        mv.step(&w, &r, &mut melee, 1).is_some(),
        "the volley takes the tick"
    );
    assert_eq!(mv.answered, 1);
    assert!(
        notes(&mut mv)
            .iter()
            .any(|n| n.starts_with("volley: the bow answers Skeleton 20 (the melee fight)"))
    );
    // A blaze on the level is the blaze fight's.
    let mut b = world();
    add(&mut b, 40, EntityKind::Blaze, [6.5, 64.0, 0.5]);
    assert!(!volley::answers(&b, &r, 40));
    // Under engage_health, over the retreat line: the melee leaves it, the bow answers.
    w.player.health = Some(r.engage_health - 1.0);
    assert!(volley::answers(&w, &r, SKELETON));
    assert_eq!(
        volley::shot_foe(&w, &r, &v, &[], &[], 1),
        Some((SKELETON, EntityKind::Skeleton))
    );
    assert_eq!(volley::passed_shooter(&w, &r, &v, &[], &[], 1), None);
    // A second shooter that sees the bot: a crossfire, the cover's (approach 4).
    let mut two = w.clone();
    add(&mut two, 21, EntityKind::Skeleton, [-3.5, 64.0, 9.5]);
    assert_eq!(volley::shooters_seeing(&two), 2);
    assert!(!volley::answers(&two, &r, SKELETON));
    // At the retreat line and under it: no answer, the old bars (the defend's cover takes it).
    for (h, b) in [
        (r.shooter_retreat_health, Bar::Hurt),
        (r.danger_health, Bar::Danger),
    ] {
        w.player.health = Some(h);
        assert!(!volley::answers(&w, &r, SKELETON), "health {h}");
        assert_eq!(
            volley::bar(&w, &r, SKELETON, EntityKind::Skeleton, false, true),
            Some(b),
            "health {h}"
        );
    }
    // A Retreat-stance defend begun for the bow never draws.
    w.player.health = Some(3.0);
    let mut d = by_bow(&w, &r);
    assert_eq!(d.stance, Stance::Retreat);
    let mut v = VolleyState::default();
    for t in 1..10 {
        if let Some((_, act, _)) = v.step(&w, &r, &mut d, t) {
            assert_ne!(act, Some(Act::UseItem), "a draw in a retreat at {t}");
        }
    }
    // Hurt, 6 off: nearer than bow_answer_min (a draw there cost 5.6 health an answer).
    let mut near = world();
    add(&mut near, SKELETON, EntityKind::Skeleton, [0.5, 64.0, 6.5]);
    near.player.health = Some(r.engage_health - 1.0);
    assert!(r.bow_answer_min > 6.0);
    assert!(!volley::answers(&near, &r, SKELETON));
    // Within defend_radius it is no answer: the danger line bars the draw.
    let mut w = world();
    add(&mut w, SKELETON, EntityKind::Skeleton, [0.5, 64.0, 3.5]);
    w.player.health = Some(r.danger_health);
    assert!(!volley::answers(&w, &r, SKELETON));
    assert_eq!(
        volley::bar(&w, &r, SKELETON, EntityKind::Skeleton, false, true),
        Some(Bar::Danger)
    );
    // Switched off: the old bars.
    let off = SurvivalRules {
        bow_answer: false,
        ..r.clone()
    };
    let mut w = world();
    add(&mut w, SKELETON, EntityKind::Skeleton, [3.5, 64.0, 9.5]);
    w.player.health = Some(r.danger_health);
    assert!(!volley::answers(&w, &off, SKELETON));
    assert_eq!(volley::shot_foe(&w, &off, &v, &[], &[], 1), None);
}

// bow-mobs wall 23: an arrow is never drawn through another player.
#[test]
fn no_draw_through_another_player() {
    let r = rules();
    // A skeleton on the level 9.5 off, clear of the pillar: a flat shot.
    let mut w = world();
    add(&mut w, SKELETON, EntityKind::Skeleton, [3.5, 64.0, 9.5]);
    assert!(volley::aim_at(&w, FEET, w.entities.get(&SKELETON).unwrap(), 24.0).is_ok());
    // Another bot stands half way, in the line.
    add(&mut w, 50, EntityKind::Player, [2.0, 64.0, 5.0]);
    let a = volley::aim_at(&w, FEET, w.entities.get(&SKELETON).unwrap(), 24.0);
    assert!(matches!(a, Err(bow::Miss::Blocked(_))), "{a:?}");
    let mut d = by_bow(&w, &r);
    let mut v = VolleyState::default();
    v.step(&w, &r, &mut d, 1);
    assert_eq!(v.player_lines, 1);
    assert!(
        notes(&mut v)
            .iter()
            .any(|n| n.starts_with("volley: a player in the line to Skeleton 20"))
    );
    // The bot's own id is never in its own way.
    let mut w = armed_with_skeleton();
    w.player.entity_id = Some(50);
    add(&mut w, 50, EntityKind::Player, [0.5, 64.0, 5.5]);
    assert!(volley::player_cells(&w).is_empty());
}
