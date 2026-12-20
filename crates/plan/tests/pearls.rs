//! Issue 18e and 18f (docs/problems/pearls-hunt.md): the burrow's site and shell, its geometry
//! (the roof cuts the stare from B, the mouth sees out from M), and the hunt's rows on hand-built
//! Nether worlds: the strike from B (torso, attack then swing), the hold, the provoke from M with
//! its one exempt stare, the breach's seal, the collect, and none of it outside the hunt.

use std::sync::Arc;

use data::{BlockKind, EntityKind, ItemKind};
use plan::burrow::{self, Burrow};
use plan::pearls::{self, PearlRules};
use plan::{Aim, Plan, make};
use protocol::S2c;
use protocol::chunk::{Column, Paletted, Section};
use protocol::metadata::MetaValue;
use world::{Act, BlockPos, Event, World};

/// B, the bot's cell: the floor (warped nylium) tops out at y 63.
const B: [i32; 3] = [8, 64, 8];
/// The burrow's mouth faces east.
const DIR: [i32; 2] = [1, 0];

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

/// A Nether column: netherrack to y 47, warped nylium 48 to 63, air above.
fn column() -> Column {
    let mut sections = vec![section(BlockKind::Netherrack); 3];
    sections.push(section(BlockKind::WarpedNylium));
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
    Arc::new(make::Table::new(&goals).unwrap_or_else(|e| panic!("table: {e}")))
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
    let pos = Burrow::centre(feet);
    w.body = Some(physics::Body {
        pos,
        on_ground: true,
        ..physics::Body::default()
    });
    w.player.pos = Some(pos);
    w.player.health = Some(12.5);
    w.player.food = Some(17);
    // >>> seen (gen): the bot looked round once where it stands (exposed means seen).
    w.look_round();
    // <<< seen (gen)
    w
}

fn set(w: &mut World, c: [i32; 3], k: BlockKind) {
    w.step(&Event::Packet(S2c::BlockUpdate {
        pos: (c[0], c[1], c[2]),
        state: state(k),
    }));
}

/// The world with the burrow at B, toward east, built of cobblestone.
fn built() -> (World, Burrow) {
    let mut w = floor_world(B);
    let b = Burrow::at(B, DIR);
    for c in b.shell() {
        set(&mut w, c, BlockKind::Cobblestone);
    }
    (w, b)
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

/// An enderman at `at`, its health 40, angry or calm.
fn enderman(w: &mut World, id: i32, at: [f64; 3], angry: bool) {
    add(w, id, EntityKind::Enderman, at);
    meta(
        w,
        id,
        vec![(9, MetaValue::Float(40.0)), (17, MetaValue::Bool(angry))],
    );
}

/// A hunting planner with its burrow built at B: an iron sword in hotbar slot 0, held, and a
/// stack of cobblestone in slot 1.
fn hunter(w: &mut World, b: Burrow) -> Plan {
    w.inventory.slots.insert(36, (ItemKind::IronSword, 1));
    w.inventory.slots.insert(37, (ItemKind::Cobblestone, 64));
    w.held = 0;
    let mut p = Plan::with_table(Aim::Race, table());
    p.ender.left = true;
    p.ender.phase = plan::endermen::EnderPhase::Hunt;
    p.base.over = true;
    p.pearls.at_hunt_point = true;
    p.pearls.burrow = Some(b);
    p.pearls.built = true;
    p.pearls.since = Some(0);
    p
}

fn notes(p: &Plan) -> Vec<String> {
    p.events.iter().map(|e| e.what.clone()).collect()
}

#[test]
fn a_flat_floor_gives_a_site_at_the_feet() {
    let w = floor_world(B);
    let s = burrow::site(&w, &w.memory, B).unwrap_or_else(|| panic!("a site"));
    assert_eq!(s.b, B, "nearest the feet: the feet");
    assert_eq!(s.m, [B[0] + s.dir[0], B[1], B[2] + s.dir[1]]);
    // Built of nothing yet: 38 shell blocks wanted (the tunnel in a solid 4 by 5), the floors
    // there.
    assert_eq!(burrow::missing(&w, &s).len(), 38);
}

#[test]
fn a_cap_over_the_mouth_moves_the_site() {
    let mut w = floor_world(B);
    // A block three high over every O round the feet: no enderman stands there.
    for d in [[1, 0], [-1, 0], [0, 1], [0, -1]] {
        set(
            &mut w,
            [B[0] + 2 * d[0], B[1] + 2, B[2] + 2 * d[1]],
            BlockKind::Netherrack,
        );
    }
    let (s, why) = burrow::site_avoiding(&w, &w.memory, B, &[], 0);
    let s = s.unwrap_or_else(|| panic!("a site elsewhere"));
    assert_ne!(s.b, B);
    assert!(
        why.iter().any(|(k, _)| *k == "under 3 clear over O"),
        "{why:?}"
    );
    // A refused site is not taken again.
    let (t, _) = burrow::site_avoiding(&w, &w.memory, B, &[s.b], 1);
    assert_ne!(t.map(|t| t.b), Some(s.b));
}

#[test]
fn lava_or_a_drop_near_the_mouth_refuses_it() {
    let mut w = floor_world(B);
    set(&mut w, [B[0] + 2, 60, B[2]], BlockKind::Lava);
    let b = Burrow::at(B, DIR);
    let mut cells = plan::path::Cells::new(&w);
    assert_eq!(
        burrow::refuse(&w, &w.memory, &mut cells, &b),
        Some("lava near O")
    );
    let mut w = floor_world(B);
    for y in 58..=63 {
        set(&mut w, [B[0] + 2, y, B[2] + 3], BlockKind::Air);
    }
    let mut cells = plan::path::Cells::new(&w);
    assert_eq!(
        burrow::refuse(&w, &w.memory, &mut cells, &b),
        Some("a drop near O")
    );
}

#[test]
fn the_roof_cuts_the_stare_from_b_and_the_mouth_sees_out_from_m() {
    let (w, b) = built();
    assert!(burrow::missing(&w, &b).is_empty());
    // An enderman at O: from B the line to its eye meets the roof; from M it does not.
    let o = Burrow::centre(b.o);
    let its_eye = [o[0], o[1] + plan::look::ENDERMAN_EYE, o[2]];
    assert!(!plan::look::clear(&w, pearls::eye_in(b.b), its_eye));
    // One 20 off on the floor is in sight from M.
    let far = [o[0] + 18.0, o[1] + plan::look::ENDERMAN_EYE, o[2]];
    assert!(plan::look::clear(&w, pearls::eye_in(b.m), far));
    // Its box at O is in the bot's reach from B (eye to box 1.7 or less), not with the blaze's.
    let eye = pearls::eye_in(b.b);
    let reach = plan::defend::box_distance_of(eye, o, EntityKind::Enderman);
    assert!(reach <= plan::defend::STRIKE_REACH, "{reach}");
}

#[test]
fn an_angry_enderman_at_the_mouth_is_struck_at_the_torso_attack_then_swing() {
    let (mut w, b) = built();
    let o = Burrow::centre(b.o);
    enderman(&mut w, 50, [o[0] - 0.2, o[1], o[2]], true);
    let mut p = hunter(&mut w, b);
    w.ticks = 100;
    let c = p.step(&w);
    let acts = p.take_acts();
    assert_eq!(
        acts,
        vec![Act::Attack { entity: 50 }, Act::Swing],
        "notes {:?}",
        notes(&p)
    );
    assert!(!c.forward, "the bot stays in B");
    // The look was the torso's, not a stare.
    #[allow(clippy::cast_possible_truncation)]
    let stare = plan::look::stares(
        &w,
        pearls::eye_in(b.b),
        c.yaw as f32,
        c.pitch.unwrap_or(0.0),
    );
    assert_eq!(stare, None);
    // The next tick, the charge is not full: no swing.
    w.ticks = 101;
    p.step(&w);
    assert!(p.take_acts().is_empty());
    assert!(notes(&p).iter().any(|n| n.starts_with("fight enderman 50")));
}

#[test]
fn an_angry_enderman_out_of_reach_is_held_for_in_b() {
    let (mut w, b) = built();
    let o = Burrow::centre(b.o);
    enderman(&mut w, 51, [o[0] + 9.0, o[1], o[2]], true);
    let mut p = hunter(&mut w, b);
    w.ticks = 100;
    let c = p.step(&w);
    assert!(p.take_acts().is_empty());
    assert_eq!(p.pearls.row, "hold");
    // Pressed back against the back wall (facing west, sneaking), never toward the mouth
    // (P4's real row e04: a bot left at B's middle drifted 0.14 toward M).
    assert!(c.forward && c.sneak, "{c:?}");
    assert!((c.yaw - 90.0).abs() < 1.0, "west: {}", c.yaw);
    // Once 0.1 or more behind B's middle it stands, looking out.
    let back = [
        f64::from(B[0]) + 0.5 - 0.18,
        f64::from(B[1]),
        f64::from(B[2]) + 0.5,
    ];
    w.body = Some(physics::Body {
        pos: back,
        on_ground: true,
        ..physics::Body::default()
    });
    w.player.pos = Some(back);
    w.ticks = 101;
    let c = p.step(&w);
    assert!(!c.forward, "{c:?}");
}

#[test]
fn a_calm_ticking_enderman_is_provoked_from_m_and_the_bot_steps_back() {
    let (mut w, b) = built();
    // The bot stands in M.
    let m = Burrow::centre(b.m);
    w.body = Some(physics::Body {
        pos: m,
        on_ground: true,
        ..physics::Body::default()
    });
    w.player.pos = Some(m);
    enderman(&mut w, 52, [m[0] + 20.0, m[1], m[2]], false);
    let mut p = hunter(&mut w, b);
    w.ticks = 100;
    w.session.server_ticks = 100;
    let c = p.step(&w);
    assert!(
        notes(&p).iter().any(|n| n == "provoke enderman 52"),
        "{:?}",
        notes(&p)
    );
    assert_eq!(p.pearls.provoking, Some(52));
    // The look goes out staring at it: the one exemption.
    #[allow(clippy::cast_possible_truncation)]
    let stare = plan::look::stares(
        &w,
        pearls::eye_in(b.m),
        c.yaw as f32,
        c.pitch.unwrap_or(0.0),
    );
    assert_eq!(stare, Some(52));
    // Its creepy flag: provoked, and back to B.
    meta(&mut w, 52, vec![(17, MetaValue::Bool(true))]);
    w.ticks = 110;
    w.session.server_ticks = 110;
    let c = p.step(&w);
    assert!(notes(&p).iter().any(|n| n == "provoked enderman 52"));
    assert!(c.forward, "stepping back to B");
    assert_eq!(p.pearls.angers, 1);
}

#[test]
fn a_stare_at_another_enderman_while_provoking_is_kept_off() {
    let (mut w, b) = built();
    let m = Burrow::centre(b.m);
    enderman(&mut w, 60, [m[0] + 20.0, m[1], m[2]], false);
    enderman(&mut w, 61, [m[0] + 30.0, m[1], m[2]], false);
    let eye = pearls::eye_in(b.m);
    let (yaw, pitch) = plan::walk::look_at(eye, [m[0] + 20.0, m[1] + 2.55, m[2]]);
    #[allow(clippy::cast_possible_truncation)]
    let yaw = yaw as f32;
    // At 60's eye the look also stares at 61 behind it on the line? No: 61's eye is at the same
    // height 10 farther, so the look is within its cone too; the exemption is 60's alone.
    assert_eq!(
        plan::look::stares_except(&w, eye, yaw, pitch, Some(60)),
        Some(61)
    );
    let (_, kept) = plan::look::keep_off_except(&w, eye, yaw, pitch, Some(60));
    assert_eq!(
        plan::look::stares_except(&w, eye, yaw, kept, Some(60)),
        None
    );
    // Exempting 61 instead leaves 60 filtered.
    assert_eq!(
        plan::look::stares_except(&w, eye, yaw, pitch, Some(61)),
        Some(60)
    );
}

/// #213: two like weapons, one in hand and one in the main inventory, are a tie the hand wins.
/// Race 47953082320 lane 0: stone pickaxes of 131 uses in slots 35 and 44 (44 held); the lower
/// slot won, the number-key swap traded like for like every tick, and no strike went out at an
/// angry enderman at the mouth for 23,000 ticks.
#[test]
fn like_weapons_keep_the_one_in_hand_and_strike() {
    let (mut w, b) = built();
    let o = Burrow::centre(b.o);
    enderman(&mut w, 50, [o[0] - 0.2, o[1], o[2]], true);
    let mut p = hunter(&mut w, b);
    w.inventory.slots.remove(&36);
    w.inventory.slots.insert(35, (ItemKind::StonePickaxe, 1));
    w.inventory.slots.insert(44, (ItemKind::StonePickaxe, 1));
    w.held = 8;
    assert_eq!(pearls::weapon_slot(&w, 0), Some(44));
    w.ticks = 100;
    p.step(&w);
    let acts = p.take_acts();
    assert_eq!(
        acts,
        vec![Act::Attack { entity: 50 }, Act::Swing],
        "{:?}",
        notes(&p)
    );
}

/// #213: an angry enderman at O behind a seal that is over: the mouth is dug open from B before
/// any fight (race 48115458398 lane 3: the fight cut the reopen every tick and park, seal and
/// "calm" went round ten times with no dig begun).
#[test]
fn a_shut_mouth_is_dug_open_before_the_fight() {
    let (mut w, b) = built();
    for c in b.mouth() {
        set(&mut w, c, BlockKind::Netherrack);
    }
    let o = Burrow::centre(b.o);
    enderman(&mut w, 14, [o[0], o[1], o[2]], true);
    let mut p = hunter(&mut w, b);
    w.inventory.slots.insert(38, (ItemKind::StonePickaxe, 1));
    w.ticks = 100;
    w.session.server_ticks = 100;
    p.step(&w);
    p.take_acts();
    assert!(
        notes(&p)
            .iter()
            .any(|n| n == "fight: the mouth reopened first"),
        "{:?}",
        notes(&p)
    );
    assert!(
        notes(&p)
            .iter()
            .any(|n| n.starts_with("burrow reopened: dig")),
        "{:?} {:?}",
        notes(&p),
        p.task
    );
    // The open mouth: the fight from B again.
    for c in b.mouth() {
        set(&mut w, c, BlockKind::Air);
    }
    p.task = plan::Task::Idle;
    w.ticks = 101;
    w.session.server_ticks = 101;
    p.step(&w);
    assert!(
        notes(&p).iter().any(|n| n == "fight enderman 14 from B"),
        "{:?}",
        notes(&p)
    );
}

/// #213: a click the server never answers (a like-for-like swap draws no reply) is resynced
/// after `CLICK_STALE_TICKS`, so the seal and the strike are not held behind it for good.
#[test]
fn an_unanswered_click_is_resynced_in_the_breach() {
    let (mut w, b) = built();
    let o = Burrow::centre(b.o);
    enderman(&mut w, 53, [o[0] - 0.2, o[1], o[2]], true);
    let mut p = hunter(&mut w, b);
    p.pearls.sealed = Some("fight with enderman 53 over 2400 ticks".to_owned());
    w.click = Some(world::PendingClick {
        window: 0,
        slot: 35,
        state_id: 7,
        at_tick: 100,
    });
    w.ticks = 150;
    p.step(&w);
    assert!(!p.take_acts().contains(&Act::Resync), "{:?}", notes(&p));
    w.ticks = 400;
    p.step(&w);
    assert_eq!(p.take_acts().first(), Some(&Act::Resync), "{:?}", notes(&p));
    assert!(
        notes(&p).iter().any(|n| n == "resync an unanswered click"),
        "{:?}",
        notes(&p)
    );
}

#[test]
fn a_hit_by_an_enderman_seals_the_mouth_from_b() {
    let (mut w, b) = built();
    let o = Burrow::centre(b.o);
    enderman(&mut w, 53, [o[0], o[1], o[2]], true);
    let mut p = hunter(&mut w, b);
    w.ticks = 100;
    w.session.server_ticks = 100;
    p.step(&w);
    p.take_acts();
    w.hits.push(world::Hit {
        at_tick: 105,
        damage_type: "mob_attack".to_owned(),
        cause: Some(EntityKind::Enderman),
        direct: Some(EntityKind::Enderman),
    });
    w.ticks = 120;
    let c = p.step(&w);
    assert!(notes(&p).iter().any(|n| n == "breach: hurt by an enderman"));
    // Cobblestone to the hand (slot 1), then the seal block into M.
    let acts = p.take_acts();
    assert_eq!(acts, vec![Act::Hold { slot: 1 }], "{:?}", notes(&p));
    assert_eq!(c.pitch, Some(plan::endermen::EYES_DOWN));
    w.held = 1;
    w.ticks = 121;
    p.step(&w);
    let acts = p.take_acts();
    assert!(
        acts.iter().any(|a| matches!(a, Act::UseOn { .. })),
        "{acts:?} {:?}",
        notes(&p)
    );
    assert!(
        notes(&p)
            .iter()
            .any(|n| n.starts_with("seal block at (9, 64, 8)"))
    );
}

#[test]
fn a_pearl_at_the_mouth_with_none_angry_is_collected_from_m() {
    let (mut w, b) = built();
    let o = Burrow::centre(b.o);
    add(&mut w, 70, EntityKind::Item, [o[0], o[1], o[2]]);
    meta(
        &mut w,
        70,
        vec![(
            8,
            MetaValue::Item(protocol::slot::Slot::item(ItemKind::EnderPearl.id(), 1)),
        )],
    );
    let mut p = hunter(&mut w, b);
    w.ticks = 100;
    let c = p.step(&w);
    assert!(
        notes(&p).iter().any(|n| n == "collect pearl 70"),
        "{:?}",
        notes(&p)
    );
    assert!(c.forward, "stepping out to M");
    assert!((c.yaw - -90.0).abs() < 1.0, "east: {}", c.yaw);
}

#[test]
fn outside_the_hunt_the_rows_do_nothing() {
    let (mut w, b) = built();
    let o = Burrow::centre(b.o);
    enderman(&mut w, 54, [o[0], o[1], o[2]], true);
    let mut p = hunter(&mut w, b);
    p.ender.phase = plan::endermen::EnderPhase::Travel;
    w.ticks = 100;
    p.step(&w);
    assert!(
        !p.take_acts()
            .iter()
            .any(|a| matches!(a, Act::Attack { .. })),
        "never a swing at an enderman outside the hunt"
    );
    assert!(!p.pearls.started);
}

#[test]
fn a_hunter_with_no_burrow_finds_a_site_and_builds_from_b() {
    let mut w = floor_world(B);
    w.inventory.slots.insert(36, (ItemKind::Cobblestone, 64));
    w.held = 0;
    let mut p = Plan::with_table(Aim::Race, table());
    p.ender.left = true;
    p.ender.phase = plan::endermen::EnderPhase::Hunt;
    p.base.over = true;
    p.pearls.at_hunt_point = true;
    w.ticks = 100;
    p.step(&w);
    let b = p
        .pearls
        .burrow
        .unwrap_or_else(|| panic!("a site: {:?}", notes(&p)));
    assert_eq!(b.b, B);
    // The bot is at B: the next ticks place the shell, one a 10 ticks.
    w.ticks = 101;
    p.step(&w);
    let acts = p.take_acts();
    assert!(
        acts.iter().any(|a| matches!(a, Act::UseOn { .. })),
        "{acts:?} {:?}",
        notes(&p)
    );
    let _ = BlockPos::new(0, 0, 0);
}

#[test]
fn the_rules_load_from_the_goal_table() {
    let t = table();
    // The hunt point is the race's geography, not a default.
    let mut loaded = t.pearls.clone();
    assert_eq!(loaded.hunt_point, Some([490, 5]));
    loaded.hunt_point = None;
    // gen-g4 (docs/problems/seeds.md wall 3): the race reads the seen point; the default keeps
    // the given point so the hand-built tests stay on it.
    assert!(loaded.hunt_point_seen);
    loaded.hunt_point_seen = false;
    assert_eq!(
        loaded,
        PearlRules::default(),
        "goals.toml [pearls] and the defaults agree"
    );
}

/// P4's closed loop: an angry enderman frozen 80 off is present; no calm one is provoked.
#[test]
fn an_angry_enderman_far_off_stops_every_provoke() {
    let (mut w, b) = built();
    let m = Burrow::centre(b.m);
    w.body = Some(physics::Body {
        pos: m,
        on_ground: true,
        ..physics::Body::default()
    });
    w.player.pos = Some(m);
    enderman(&mut w, 52, [m[0] + 20.0, m[1], m[2]], false);
    enderman(&mut w, 53, [m[0] + 80.0, m[1], m[2] + 40.0], true);
    let mut p = hunter(&mut w, b);
    w.ticks = 100;
    w.session.server_ticks = 100;
    p.step(&w);
    let n = notes(&p);
    assert!(!n.iter().any(|x| x == "provoke enderman 52"), "{n:?}");
    // Held in B (P4: an angry frozen one meant wait in M; the real server hits M).
    assert_eq!(p.pearls.row, "hold", "{n:?}");
}

/// P4's closed loop: angry with no burrow built, a pocket where the bot stands, never for good.
#[test]
fn an_angry_enderman_before_the_burrow_gets_a_capped_pocket() {
    let mut w = floor_world(B);
    enderman(
        &mut w,
        54,
        [f64::from(B[0]) + 10.5, f64::from(B[1]), 8.5],
        true,
    );
    w.inventory.slots.insert(36, (ItemKind::Cobblestone, 64));
    w.held = 0;
    let mut p = Plan::with_table(Aim::Race, table());
    p.ender.left = true;
    p.ender.phase = plan::endermen::EnderPhase::Hunt;
    p.base.over = true;
    p.pearls.at_hunt_point = true;
    w.ticks = 100;
    let c = p.step(&w);
    let n = notes(&p);
    assert!(
        n.iter()
            .any(|x| x == "enderman 54 angry with no burrow: a pocket"),
        "{n:?}"
    );
    assert_eq!(c.pitch, Some(plan::endermen::EYES_DOWN));
    // The hold's cap passed: the hunt goes on (a site looked for).
    w.ticks = 100 + 1200 + 1;
    p.step(&w);
    assert!(
        p.pearls.burrow.is_some() || notes(&p).iter().any(|x| x.starts_with("no burrow site")),
        "{:?}",
        notes(&p)
    );
}

/// The orchestrator's rule: never a burrow on the basalt deltas' ground.
#[test]
fn delta_ground_is_no_burrow_site() {
    let mut w = floor_world(B);
    set(&mut w, [B[0], 63, B[2]], BlockKind::Basalt);
    let b = Burrow::at(B, DIR);
    let mut cells = plan::path::Cells::new(&w);
    assert_eq!(
        burrow::refuse(&w, &w.memory, &mut cells, &b),
        Some("delta ground")
    );
    let mut w = floor_world(B);
    set(&mut w, [B[0] + 3, 63, B[2] + 1], BlockKind::MagmaBlock);
    let mut cells = plan::path::Cells::new(&w);
    assert_eq!(
        burrow::refuse(&w, &w.memory, &mut cells, &b),
        Some("magma or fire near O")
    );
}

/// Pearls-hunt wall 3: a drop of 3 or more within 2 of the feet is a ledge; the flat floor is not.
#[test]
fn a_ledge_is_a_drop_or_lava_beside_the_feet() {
    let mut w = floor_world(B);
    assert!(!pearls::ledge(&w, (B[0], B[1], B[2]), 2));
    for y in 59..=63 {
        set(&mut w, [B[0] + 2, y, B[2]], BlockKind::Air);
    }
    assert!(pearls::ledge(&w, (B[0], B[1], B[2]), 2));
    assert!(!pearls::ledge(&w, (B[0] - 6, B[1], B[2]), 2));
}

/// P4's seed 21 ended in a pit 9 deep: a hunter in a shaft (every side shut a block up, the sky
/// open) pillars up.
#[test]
fn a_hunter_in_a_pit_pillars_up() {
    let mut w = floor_world(B);
    for y in 61..=63 {
        set(&mut w, [B[0], y, B[2]], BlockKind::Air);
    }
    let feet = [f64::from(B[0]) + 0.5, 61.0, f64::from(B[2]) + 0.5];
    w.body = Some(physics::Body {
        pos: feet,
        on_ground: true,
        ..physics::Body::default()
    });
    w.player.pos = Some(feet);
    w.inventory.slots.insert(36, (ItemKind::Cobblestone, 64));
    w.held = 0;
    let mut p = Plan::with_table(Aim::Race, table());
    p.ender.left = true;
    p.ender.phase = plan::endermen::EnderPhase::Hunt;
    p.base.over = true;
    p.pearls.at_hunt_point = true;
    w.ticks = 100;
    let c = p.step(&w);
    assert!(
        notes(&p).iter().any(|n| n == "out of the hole"),
        "{:?}",
        notes(&p)
    );
    assert!(c.jump, "{c:?}");
    // At the top of the jump, the block goes into the cell the feet left.
    w.body = Some(physics::Body {
        pos: [feet[0], 62.1, feet[2]],
        on_ground: false,
        ..physics::Body::default()
    });
    w.ticks = 101;
    p.step(&w);
    let acts = p.take_acts();
    assert!(
        acts.contains(&Act::UseOn {
            pos: BlockPos::new(B[0], 60, B[2]),
            face: 1
        }),
        "{acts:?}"
    );
}

/// The orchestrator's rule: in the hunt a magma cube within 3 is answered by a sealed pocket
/// where the bot stands, never a swing.
#[test]
fn a_magma_cube_pressing_gets_a_pocket_not_a_fight() {
    let (mut w, b) = built();
    let o = Burrow::centre(b.o);
    add(&mut w, 80, EntityKind::MagmaCube, [o[0] - 0.5, o[1], o[2]]);
    let mut p = hunter(&mut w, b);
    w.ticks = 100;
    let c = p.step(&w);
    let acts = p.take_acts();
    assert!(
        !acts.iter().any(|a| matches!(a, Act::Attack { .. })),
        "{acts:?}"
    );
    assert!(
        notes(&p)
            .iter()
            .any(|n| n == "pocket from magma cube or piglin"),
        "{:?}",
        notes(&p)
    );
    assert_eq!(c.pitch, Some(plan::endermen::EYES_DOWN));
}

/// The orchestrator's reserve: under a pocket's filler (20) and with no way to restock, a bot
/// with no burrow holds where it stands; no site is taken and no walk begun.
#[test]
fn under_a_pockets_filler_no_walk_is_begun() {
    let mut w = floor_world(B);
    w.inventory.slots.insert(36, (ItemKind::Cobblestone, 10));
    w.held = 0;
    let mut p = Plan::with_table(Aim::Race, table());
    p.ender.left = true;
    p.ender.phase = plan::endermen::EnderPhase::Hunt;
    p.base.over = true;
    p.pearls.at_hunt_point = true;
    w.ticks = 100;
    p.step(&w);
    assert!(p.pearls.burrow.is_none(), "{:?}", notes(&p));
    assert!(
        notes(&p)
            .iter()
            .any(|n| n == "no walk: under a pocket's filler"),
        "{:?}",
        notes(&p)
    );
    // With a pocket's filler the site is taken.
    w.inventory.slots.insert(36, (ItemKind::Cobblestone, 64));
    w.ticks = 300;
    p.step(&w);
    assert!(p.pearls.burrow.is_some(), "{:?}", notes(&p));
}

/// A chunk whose floor is nylium is the forest's and gives anchors; a netherrack floor with a
/// few nylium cells (a wastes edge) gives none (race 45609209398 lane 1's walk into the wastes).
#[test]
fn new_ground_is_forest_floor_only() {
    let w = floor_world(B);
    let seen = vec![[40.5, 64.0, 40.5]];
    assert!(
        !pearls::supply_anchors(&w, &seen, B, None, None).is_empty(),
        "a nylium floor gives anchors"
    );
    let mut w = World::new();
    w.step(&Event::Packet(S2c::Login {
        entity_id: 1,
        view_distance: 8,
        simulation_distance: 3,
        dimension_type: 3,
        dimension: "minecraft:the_nether".to_owned(),
        game_type: 0,
    }));
    let rack = Arc::new(Column {
        min_y: 0,
        sections: std::iter::repeat_n(section(BlockKind::Netherrack), 4)
            .chain(std::iter::repeat_n(section(BlockKind::Air), 12))
            .collect(),
    });
    for x in -3..=3 {
        for z in -3..=3 {
            w.step(&Event::Packet(S2c::LevelChunkWithLight {
                x,
                z,
                column: Arc::clone(&rack),
            }));
        }
    }
    for i in 0..5 {
        set(&mut w, [40 + i, 63, 40], BlockKind::WarpedNylium);
    }
    assert!(
        pearls::supply_anchors(&w, &seen, B, None, None).is_empty(),
        "a few nylium cells are no forest"
    );
}

/// Race 45615781100 lane 3: provoked from the look-out, the bot sneaked to within 0.2 of O and
/// was hit at M. The run home from off the line is at a run to O (no sneak), and turns for B
/// within `THROUGH_O` of O.
#[test]
fn the_run_home_from_the_look_out_does_not_sneak_and_turns_at_o() {
    let (mut w, b) = built();
    let mut p = hunter(&mut w, b);
    let o = Burrow::centre(b.o);
    let out = [o[0], o[1], o[2] - 3.0];
    w.body = Some(physics::Body {
        pos: out,
        on_ground: true,
        ..physics::Body::default()
    });
    w.player.pos = Some(out);
    enderman(&mut w, 70, [o[0] + 20.0, o[1], o[2]], true);
    w.ticks = 100;
    let c = p.step(&w);
    assert!(c.forward && !c.sneak, "{c:?} {:?}", notes(&p));
    assert!((c.yaw - plan::walk::yaw_to(out, o)).abs() < 1.0, "{c:?}");
    // Within 0.8 of O: for B.
    let near = [o[0], o[1], o[2] - 0.5];
    w.body = Some(physics::Body {
        pos: near,
        on_ground: true,
        ..physics::Body::default()
    });
    w.player.pos = Some(near);
    w.ticks = 101;
    let c = p.step(&w);
    let bc = Burrow::centre(b.b);
    assert!((c.yaw - plan::walk::yaw_to(near, bc)).abs() < 1.0, "{c:?}");
}

/// The orchestrator's guard: from O no provoke nearer than 20, from the near look-out none
/// nearer than 30 (`look_out_near_min`).
#[test]
fn provokes_from_o_and_the_look_out_keep_their_distance() {
    let r = table().pearls.clone();
    assert!(r.provoke_out_min >= 20.0);
    assert!(r.look_out_near_min >= 30.0);
    assert!(r.provoke_out_max <= 36.0);
}

/// #239: the hunt's held step drops junk before its task. The pearls_6 relay pack (clay balls,
/// every main slot full) went to the cap with no drop: the step called the hunt's task without
/// `equip`, and every plank craft failed StaleWindow.
#[test]
fn a_full_pack_in_the_hunt_drops_its_clay_first() {
    let mut w = floor_world(B);
    for s in 9i16..=44 {
        w.inventory.slots.insert(s, (ItemKind::Bucket, 1));
    }
    for s in 9i16..=12 {
        w.inventory.slots.insert(s, (ItemKind::ClayBall, 64));
    }
    w.inventory.slots.insert(36, (ItemKind::Cobblestone, 64));
    w.held = 0;
    let mut p = Plan::with_table(Aim::Race, table());
    p.ender.left = true;
    p.ender.phase = plan::endermen::EnderPhase::Hunt;
    p.base.over = true;
    p.pearls.at_hunt_point = true;
    w.ticks = 100;
    p.step(&w);
    let acts = p.take_acts();
    // Since #260 a drop's click is held a tick for a look along an open heading (toss.rs);
    // it is the tick's drop whether sent now or held.
    let dropped = acts
        .iter()
        .chain(p.toss.iter().map(|h| &h.act))
        .find_map(|a| match a {
            Act::Click {
                slot,
                button: 1,
                mode: 4,
            } => Some(*slot),
            _ => None,
        });
    let slot = dropped.unwrap_or_else(|| panic!("a drop: {acts:?} {:?}", notes(&p)));
    assert_eq!(
        w.inventory.slots.get(&slot).map(|(k, _)| *k),
        Some(ItemKind::ClayBall)
    );
    assert!(
        notes(&p).iter().any(|n| n.starts_with("hunt: equip acted")),
        "{:?}",
        notes(&p)
    );
    // No site chosen on the drop's tick: the hunt's task waits for the next.
    assert!(p.pearls.burrow.is_none());
}

/// fx-late (#225): the next site lies `burrow_move`, twice, then three times that from the burrows
/// moved from, by the moves made without a kill; a kill (the count back to 0) starts over.
#[test]
fn the_move_distance_grows_with_the_moves_without_a_kill() {
    assert_eq!(pearls::move_dist(0, 24), 24);
    assert_eq!(pearls::move_dist(1, 24), 24);
    assert_eq!(pearls::move_dist(2, 24), 48);
    assert_eq!(pearls::move_dist(3, 24), 72);
    assert_eq!(pearls::move_dist(9, 24), 72);
}

/// The restock's floor is a fact about a place (config/goals.toml restock_floor_reach; practice
/// race 50435183072: a level read at y 69 was kept up a slope to y 86 and let the floor digs go
/// 17 down). Kept near where it was read, read again past the reach, kept always with reach 0.
#[test]
fn the_restock_floor_is_read_again_away_from_where_it_was_read() {
    use plan::pearls::restock_floor_now;
    // None kept: the stand's own level and place.
    assert_eq!(
        restock_floor_now(None, None, (596, 69, 141), 8),
        (69, [596, 141], false)
    );
    // Kept, near: as kept, lower or higher the bot stands.
    assert_eq!(
        restock_floor_now(Some(69), Some([596, 141]), (600, 68, 145), 8),
        (69, [596, 141], false)
    );
    // The race's bot: 45 east and 37 south of the read, 17 up.
    assert_eq!(
        restock_floor_now(Some(69), Some([596, 141]), (641, 86, 178), 8),
        (86, [641, 178], true)
    );
    // The switch off: kept wherever it stands.
    assert_eq!(
        restock_floor_now(Some(69), Some([596, 141]), (641, 86, 178), 0),
        (69, [596, 141], false)
    );
    // A level kept from before the place was recorded: the place is here, the level stays.
    assert_eq!(
        restock_floor_now(Some(69), None, (641, 86, 178), 8),
        (69, [641, 178], false)
    );
}

/// A hole is the standing cells joined to the feet, not the feet's cell alone (config/goals.toml
/// hole_cells; race 50452247639 lane 1: a hole of 2 cells, 2 deep, in a fungus cap, open to the
/// sky, that the single-shaft test called no hole). The flat floor, a step out and a wider pit
/// are no hole; 1 cell is the shaft as before.
#[test]
fn a_hole_two_cells_wide_is_a_hole() {
    use plan::pearls::in_hole;
    let mut w = floor_world(B);
    // The flat floor: no hole at any width.
    assert!(!in_hole(&w, B, 1));
    assert!(!in_hole(&w, B, 4));
    // Two cells side by side, 2 deep (the floor's top is y 63; the feet at y 62).
    let feet = [B[0], 62, B[2]];
    let beside = [B[0] - 1, 62, B[2]];
    for c in [feet, beside] {
        set(&mut w, c, BlockKind::Air);
        set(&mut w, [c[0], 63, c[2]], BlockKind::Air);
    }
    assert!(!in_hole(&w, feet, 1), "the single shaft does not see it");
    assert!(in_hole(&w, feet, 2));
    assert!(in_hole(&w, beside, 4), "from either cell");
    // A third cell joined: over 2, within 4.
    let third = [B[0] - 1, 62, B[2] + 1];
    set(&mut w, third, BlockKind::Air);
    set(&mut w, [third[0], 63, third[2]], BlockKind::Air);
    assert!(!in_hole(&w, feet, 2));
    assert!(in_hole(&w, feet, 4));
    // A side open a block up with a block at the feet's level: a step out, no hole.
    set(&mut w, [B[0] + 1, 63, B[2]], BlockKind::Air);
    assert!(!in_hole(&w, feet, 4));
    set(&mut w, [B[0] + 1, 63, B[2]], BlockKind::WarpedNylium);
    // A drop beside (no floor under the open cell): a way down, no hole.
    for y in 61..=63 {
        set(&mut w, [B[0], y, B[2] - 1], BlockKind::Air);
    }
    assert!(!in_hole(&w, feet, 4));
}

/// A route that ran out of ground is no ground route, whatever `route_now` said (config/goals.toml
/// descend; replan probe 50507843754).
#[test]
fn a_route_out_of_ground_is_no_ground_route() {
    use plan::path::Status;
    use plan::pearls::ground_route;
    assert!(ground_route(true, Some(Status::Found)));
    assert!(!ground_route(true, Some(Status::None)));
    assert!(!ground_route(true, Some(Status::Partial)));
    assert!(!ground_route(false, Some(Status::Found)));
    assert!(!ground_route(true, None));
    // The switch ships off.
    assert!(!table().pearls.descend);
    assert!(!PearlRules::default().descend);
}

/// A hunter on a block of netherrack 15 over the forest floor (race 50500168537 lane 1 stood on
/// its bridge 15 over it): with the switch on the hunt goes down by the travel tunnel, held on
/// one cell; with it off no descent is begun.
#[test]
fn a_hunter_over_the_forest_floor_tunnels_down() {
    let top = [B[0], 79, B[2]];
    let world = || {
        let mut w = floor_world(B);
        // A block 7 by 7, 15 high, on the floor (its top is y 63).
        for x in -3..=3 {
            for z in -3..=3 {
                for y in 64..=78 {
                    set(&mut w, [B[0] + x, y, B[2] + z], BlockKind::Netherrack);
                }
            }
        }
        let pos = Burrow::centre(top);
        w.body = Some(physics::Body {
            pos,
            on_ground: true,
            ..physics::Body::default()
        });
        w.player.pos = Some(pos);
        w.look_round();
        w.inventory.slots.insert(36, (ItemKind::Cobblestone, 64));
        w.held = 0;
        w
    };
    let hunter = |on: bool| {
        let text = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../config/goals.toml"
        ))
        .unwrap_or_default();
        let goals: make::Goals =
            toml::from_str(&text).unwrap_or_else(|e| panic!("goals.toml: {e}"));
        let mut t = make::Table::new(&goals).unwrap_or_else(|e| panic!("table: {e}"));
        t.pearls.descend = on;
        let mut p = Plan::with_table(Aim::Race, Arc::new(t));
        p.ender.left = true;
        p.ender.phase = plan::endermen::EnderPhase::Hunt;
        p.base.over = true;
        p.pearls.at_hunt_point = true;
        p
    };
    let mut w = world();
    let mut p = hunter(true);
    for t in 100..140 {
        w.ticks = t;
        p.step(&w);
        if p.pearls.descend.is_some() {
            break;
        }
    }
    let said = notes(&p);
    let target = p
        .pearls
        .descend
        .unwrap_or_else(|| panic!("a descent: {said:?}"));
    assert!(target[1] < top[1], "down: {target:?}");
    assert_eq!(p.pearls.descents, (1, 0));
    assert!(
        said.iter()
            .any(|n| n.starts_with("enclosed: no ground route to")),
        "{said:?}"
    );
    assert!(
        said.iter()
            .any(|n| n.starts_with("tunnel") && n.contains("toward the forest floor")),
        "{said:?}"
    );
    assert!(p.pearls.burrow.is_none(), "no site is taken up here");
    // Off: no descent.
    let mut w = world();
    let mut p = hunter(false);
    for t in 100..140 {
        w.ticks = t;
        p.step(&w);
    }
    assert_eq!(p.pearls.descend, None);
    assert_eq!(p.pearls.descents, (0, 0));
    assert!(
        !notes(&p).iter().any(|n| n.starts_with("enclosed:")),
        "{:?}",
        notes(&p)
    );
}

#[test]
fn a_raised_eye_at_o_sees_over_a_ridge() {
    let (mut w, b) = built();
    let o = Burrow::centre(b.o);
    // A ridge 3 high 4 east of O, 5 wide; a calm enderman 12 east of O behind it.
    for dz in -2..=2 {
        for dy in 0..3 {
            set(
                &mut w,
                [b.o[0] + 4, b.o[1] + dy, b.o[2] + dz],
                BlockKind::Netherrack,
            );
        }
    }
    enderman(&mut w, 52, [o[0] + 12.0, o[1], o[2]], false);
    w.ticks = 100;
    w.session.server_ticks = 100;
    assert_eq!(
        pearls::raised_lines(&w, b.o, &PearlRules::default()),
        [0, 0, 1, 1]
    );
    assert_eq!(
        pearls::raised_high(&w, b.o, &PearlRules::default()),
        [1, 1, 1]
    );
}

#[test]
fn a_site_is_scored_by_the_endermen_on_its_own_level() {
    let (w, b) = built();
    let o = Burrow::centre(b.o);
    // Three seen on the burrow's floor, four on a floor 10 up, all within 40 on the plane.
    let mut seen: Vec<[f64; 3]> = (0..3)
        .map(|i| [o[0] + 10.0 + f64::from(i), o[1], o[2]])
        .collect();
    seen.extend((0..4).map(|i| [o[0] - 10.0 - f64::from(i), o[1] + 10.0, o[2]]));
    let plane = pearls::supply_score_at(&w, &seen, b, false);
    let level = pearls::supply_score_at(&w, &seen, b, true);
    assert_eq!(plane - level, 4, "the four on the other floor do not count");
    assert_eq!(pearls::supply_score(&w, &seen, b), plane);
    // The level most of them stand on: the upper floor.
    #[allow(clippy::cast_possible_truncation)]
    let up = (o[1] + 10.0).floor() as i32;
    assert_eq!(pearls::sightings_level(&seen, o), Some(up));
    // Too few to name a level.
    assert_eq!(pearls::sightings_level(&seen[..2], o), None);
    assert!(!PearlRules::default().site_level);
}

#[test]
fn the_level_rule_gives_way_after_its_no_ways() {
    use plan::pearls::{LEVEL_FAILS_MAX, level_asked};
    assert!(level_asked(true, 0));
    assert!(level_asked(true, LEVEL_FAILS_MAX - 1));
    assert!(!level_asked(true, LEVEL_FAILS_MAX));
    assert!(!level_asked(false, 0));
}

#[test]
fn the_level_is_named_by_the_latest_sightings() {
    use plan::pearls::{LEVEL_RECENT, level_sightings, sightings_level};
    // Twelve old sightings on a floor at y 47, four in the last two minutes on one at y 90.
    let mut all: Vec<(u64, [f64; 3])> = (0..12).map(|i| (100, [f64::from(i), 47.0, 0.0])).collect();
    let now = 100 + LEVEL_RECENT + 1_000;
    all.extend((0..4).map(|i| (now - 200, [f64::from(i), 90.0, 0.0])));
    let recent = level_sightings(&all, now);
    assert_eq!(recent.len(), 4);
    assert_eq!(sightings_level(&recent, [0.0, 63.0, 0.0]), Some(90));
    // Too few recent ones: all of them name it.
    let few = level_sightings(&all[..13], now);
    assert_eq!(few.len(), 13);
    assert_eq!(sightings_level(&few, [0.0, 63.0, 0.0]), Some(47));
}

#[test]
fn the_room_for_a_pearl_drops_only_listed_main_stacks() {
    use plan::pearls::room_slot;
    // On: the default names the kinds config/goals.toml does (the_rules_load_from_the_goal_table).
    assert_eq!(PearlRules::default().room_kinds.len(), 5);
    let mut slots = std::collections::BTreeMap::new();
    // A furnace on the hotbar's armour side (slot 5 is no main slot), a sword, dripstone, furnaces.
    slots.insert(5, (ItemKind::Furnace, 1));
    slots.insert(9, (ItemKind::StoneSword, 1));
    slots.insert(12, (ItemKind::DripstoneBlock, 35));
    slots.insert(20, (ItemKind::Furnace, 64));
    slots.insert(21, (ItemKind::Furnace, 25));
    let list = |v: &[&str]| v.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
    assert_eq!(room_slot(&slots, &[]), None, "off");
    assert_eq!(room_slot(&slots, &list(&["ladder"])), None, "none held");
    // The list's order, then the lowest main slot.
    assert_eq!(
        room_slot(&slots, &list(&["furnace", "dripstone_block"])),
        Some((20, ItemKind::Furnace, 64))
    );
    assert_eq!(
        room_slot(&slots, &list(&["ladder", "dripstone_block", "furnace"])),
        Some((12, ItemKind::DripstoneBlock, 35))
    );
    // A kind the list does not name is never dropped.
    assert_eq!(
        room_slot(&slots, &list(&["no_such_item", "stone_axe"])),
        None
    );
}

#[test]
fn the_line_look_out_ships_off_and_its_lines_run_straight_out_of_o() {
    use plan::pearls::{LINE_HEADINGS, PearlRules, line_cell};
    let r = PearlRules::default();
    assert!(!r.look_line);
    assert!(r.look_line_min > r.near_o);
    // Sixteen headings, no two the same.
    for (i, a) in LINE_HEADINGS.iter().enumerate() {
        for b in LINE_HEADINGS.iter().skip(i + 1) {
            assert_ne!(a, b);
        }
    }
    let o = [10, 64, -5];
    // A compass line: a cell a step, on O's floor.
    assert_eq!(line_cell(o, (1, 0), 3), [13, 64, -5]);
    assert_eq!(line_cell(o, (0, -1), 8), [10, 64, -13]);
    // A diagonal and a between line stay within a cell of the true line, k blocks out.
    assert_eq!(line_cell(o, (1, 1), 4), [13, 64, -2]);
    assert_eq!(line_cell(o, (2, 1), 5), [14, 64, -3]);
    // Each step moves at most one cell on each axis (a step goes straight, no gap).
    for h in LINE_HEADINGS {
        for k in 1..8 {
            let (a, b) = (line_cell(o, h, k), line_cell(o, h, k + 1));
            assert!(
                (a[0] - b[0]).abs() <= 1 && (a[2] - b[2]).abs() <= 1,
                "{h:?} {k}"
            );
        }
    }
}
