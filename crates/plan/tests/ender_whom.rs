//! Issue 80 (docs/problems/pumpkin.md): endermen angry at whom, in the End, on hand-built worlds.
//! An enderman's target is its latest hurter with an entity or a stare (the jar, probes
//! 46160185304 and 46160754145), so one the dragon hurt is the dragon's: no water poured for it.
//! One the bot struck, or one that comes at the bot, is the bot's: the water goes down.

use data::{EntityKind, ItemKind};
use plan::endermen::{
    BotsWhy, CREEPY_INDEX, WhomRules, WhomSeen, WhomTrack, Whose, came_at, whose,
};
use plan::{Aim, Plan};
use protocol::S2c;
use protocol::metadata::MetaValue;
use protocol::slot::{Slot, Wear};
use world::{Act, Event, Hurt, World};

const FEET: [f64; 3] = [10.5, 60.0, 10.5];
const ENDER: i32 = 41;
const DRAGON: i32 = 68;

fn table() -> std::sync::Arc<plan::make::Table> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let goals: plan::make::Goals = toml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    std::sync::Arc::new(plan::make::Table::new(&goals).unwrap())
}

/// The End, the bot on the ground at `FEET` with a water bucket in hand, and an angry enderman
/// at `at`.
fn the_end(at: [f64; 3]) -> World {
    let mut w = World::new();
    w.player.entity_id = Some(1);
    w.dimension = Some(world::Dimension {
        type_id: 2,
        name: plan::dragon::THE_END.to_owned(),
        min_y: Some(0),
        height: Some(256),
    });
    w.body = Some(physics::Body {
        pos: FEET,
        on_ground: true,
        ..physics::Body::default()
    });
    w.step(&Event::Packet(S2c::SetPlayerInventory {
        slot: 0,
        item: Slot::Item {
            item: ItemKind::WaterBucket.id(),
            count: 1,
            wear: Wear {
                damage: None,
                max_damage: None,
            },
        },
    }));
    w.step(&Event::Packet(S2c::AddEntity {
        id: ENDER,
        uuid: [0; 16],
        kind: EntityKind::Enderman.id(),
        x: at[0],
        y: at[1],
        z: at[2],
        velocity: [0.0; 3],
    }));
    w.entities
        .get_mut(&ENDER)
        .unwrap()
        .metadata
        .insert(CREEPY_INDEX, MetaValue::Bool(true));
    w.session.server_ticks = 1000;
    w
}

/// The config's whom numbers, behaviour on, the danger line 8.
fn rules() -> WhomRules {
    let mut r = WhomRules::of(&plan::end_portal::EndKitRules::default(), 8.0);
    r.behaviour = true;
    r
}

fn hurt(w: &mut World, at: u64, by_bot: bool, cause: Option<i32>, kind: &str) {
    w.entities.get_mut(&ENDER).unwrap().hurts.push(Hurt {
        at_tick: at,
        damage_type: kind.to_owned(),
        by_bot,
        cause,
    });
}

fn poured(p: &mut Plan, w: &World, tick: u64) -> bool {
    let _ = p.ender_water_step(w, tick);
    let acts = p.take_acts();
    acts.contains(&Act::UseItem)
        && p.events
            .iter()
            .any(|e| e.what.starts_with("end: water poured at"))
}

#[test]
fn an_enderman_the_dragon_hurt_gets_no_water() {
    let mut w = the_end([16.5, 60.0, 10.5]);
    hurt(&mut w, 990, false, Some(DRAGON), "minecraft:mob_attack");
    assert!(matches!(
        whose(&w, ENDER, None, &[], None, &rules()),
        Whose::Dragons {
            by: Some(DRAGON),
            ..
        }
    ));
    let mut p = Plan::with_table(Aim::Race, table());
    assert!(!poured(&mut p, &w, 1));
    let ev: Vec<String> = p.events.iter().map(|e| e.what.clone()).collect();
    assert!(
        ev.iter()
            .any(|e| e == "enderman on the dragon: pour skipped"),
        "{ev:#?}"
    );
    assert_eq!(p.ender.dragon_skips.get("pour"), Some(&1));
}

#[test]
fn our_own_water_on_it_after_the_dragon_does_not_make_it_the_bots() {
    let mut w = the_end([16.5, 60.0, 10.5]);
    hurt(&mut w, 980, false, Some(DRAGON), "minecraft:indirect_magic");
    // A drown has no entity: it sets no target.
    hurt(&mut w, 995, false, None, "minecraft:drown");
    assert!(matches!(
        whose(&w, ENDER, None, &[], None, &rules()),
        Whose::Dragons { at: 980, .. }
    ));
}

#[test]
fn an_enderman_the_bot_struck_gets_the_water() {
    let mut w = the_end([16.5, 60.0, 10.5]);
    hurt(&mut w, 980, false, Some(DRAGON), "minecraft:mob_attack");
    hurt(&mut w, 990, true, Some(1), "minecraft:player_attack");
    assert_eq!(
        whose(&w, ENDER, None, &[], None, &rules()),
        Whose::Bots(BotsWhy::StruckByBot)
    );
    let mut p = Plan::with_table(Aim::Race, table());
    assert!(poured(&mut p, &w, 1), "{:#?}", p.events);
}

#[test]
fn an_angry_enderman_with_no_hurt_seen_is_the_bots() {
    let w = the_end([16.5, 60.0, 10.5]);
    assert_eq!(
        whose(&w, ENDER, None, &[], None, &rules()),
        Whose::Bots(BotsWhy::NoHurtSeen)
    );
    let mut p = Plan::with_table(Aim::Race, table());
    assert!(poured(&mut p, &w, 1));
}

#[test]
fn an_enderman_the_dragon_hurt_that_comes_at_the_bot_gets_the_water() {
    let mut w = the_end([24.5, 60.0, 10.5]);
    hurt(&mut w, 990, false, Some(DRAGON), "minecraft:mob_attack");
    // With `[end_kit] whom_behaviour` on (the config has it off).
    let mut t = (*table()).clone();
    t.end_kit.whom_behaviour = true;
    let mut p = Plan::with_table(Aim::Race, std::sync::Arc::new(t));
    // 14 off, then 9 off 20 server ticks later: 5 closer within 40.
    assert!(!poured(&mut p, &w, 1));
    w.session.server_ticks = 1020;
    w.entities.get_mut(&ENDER).unwrap().pos = [19.5, 60.0, 10.5];
    assert!(poured(&mut p, &w, 2), "{:#?}", p.events);
    assert!(
        p.events
            .iter()
            .any(|e| e.what == "enderman 41 taken as the bot's: closing in")
    );
}

/// A sample: the tick, the enderman's feet, the bot's, the dragon's.
fn at(tick: u64, pos: [f64; 3], bot: [f64; 3], dragon: Option<[f64; 3]>) -> WhomSeen {
    let dist = (0..3)
        .map(|i| (pos[i] - bot[i]).powi(2))
        .sum::<f64>()
        .sqrt();
    WhomSeen {
        tick,
        dist,
        pos,
        bot,
        dragon,
    }
}

#[test]
fn closing_and_a_teleport_landing_near_are_the_bots() {
    let r = rules();
    let track = |seen: Vec<WhomSeen>| WhomTrack {
        id: ENDER,
        seen,
        ..WhomTrack::default()
    };
    let o = [0.0, 0.0, 0.0];
    // Drift: its own move 2 toward the bot in 40 ticks.
    let t = track(vec![
        at(0, [20.0, 0.0, 0.0], o, None),
        at(40, [18.0, 0.0, 0.0], o, None),
    ]);
    assert_eq!(came_at(&t, &r), None);
    // Its own move 5 toward the bot in 30.
    let t = track(vec![
        at(0, [20.0, 0.0, 0.0], o, None),
        at(30, [15.0, 0.0, 0.0], o, None),
    ]);
    assert_eq!(came_at(&t, &r), Some(BotsWhy::Closing));
    // The bot walks 5 toward it, it stands: not its move.
    let t = track(vec![
        at(0, [20.0, 0.0, 0.0], o, None),
        at(30, [20.0, 0.0, 0.0], [5.0, 0.0, 0.0], None),
    ]);
    assert_eq!(came_at(&t, &r), None, "the bot's own walk");
    // Walking past the bot to the dragon behind it: as much toward the dragon.
    let d = Some([-30.0, 0.0, 0.0]);
    let t = track(vec![
        at(0, [20.0, 0.0, 0.0], o, d),
        at(30, [15.0, 0.0, 0.0], o, d),
    ]);
    assert_eq!(came_at(&t, &r), None, "toward the dragon");
    // ... and toward the bot with the dragon off to the side.
    let d = Some([20.0, 0.0, 40.0]);
    let t = track(vec![
        at(0, [20.0, 0.0, 0.0], o, d),
        at(30, [15.0, 0.0, 0.0], o, d),
    ]);
    assert_eq!(came_at(&t, &r), Some(BotsWhy::Closing));
    // A teleport round the bot, 6 off before and after (a jump of 4.6 in a tick, 45 degrees
    // round, only 1.8 of it toward the bot).
    let (from, to) = ([6.0, 0.0, 0.0], [4.243, 0.0, 4.243]);
    let t = track(vec![at(0, from, o, None), at(1, to, o, None)]);
    assert_eq!(came_at(&t, &r), Some(BotsWhy::LandedNear));
    // ... landing nearer the dragon than the bot is not.
    let d = Some([4.243, 0.0, 6.0]);
    let t = track(vec![at(0, from, o, d), at(1, to, o, d)]);
    assert_eq!(came_at(&t, &r), None, "it went to the dragon");
}

#[test]
fn at_or_under_danger_an_enderman_on_the_dragon_gets_the_water() {
    let mut w = the_end([16.5, 60.0, 10.5]);
    hurt(&mut w, 990, false, Some(DRAGON), "minecraft:mob_attack");
    w.player.health = Some(6.0);
    assert_eq!(
        whose(&w, ENDER, None, &[], None, &rules()),
        Whose::Bots(BotsWhy::DangerHealth)
    );
    let mut p = Plan::with_table(Aim::Race, table());
    assert!(poured(&mut p, &w, 1), "{:#?}", p.events);
    assert!(
        p.events
            .iter()
            .any(|e| e.what == "enderman 41 treated as at the bot: health 6.0 at or under danger")
    );
    // Over the line again: the dragon's.
    w.player.health = Some(20.0);
    assert!(matches!(
        whose(&w, ENDER, None, &[], None, &rules()),
        Whose::Dragons { .. }
    ));
}

#[test]
fn a_blow_from_it_makes_it_the_bots_at_once() {
    // On the dragon, then it hits the bot: the nearest angry one within the blow's reach.
    let mut w = the_end([12.5, 60.0, 10.5]);
    hurt(&mut w, 990, false, Some(DRAGON), "minecraft:mob_attack");
    w.hits.push(world::Hit {
        at_tick: 1000,
        damage_type: "minecraft:mob_attack".to_owned(),
        cause: Some(EntityKind::Enderman),
        direct: Some(EntityKind::Enderman),
    });
    assert_eq!(
        whose(&w, ENDER, None, &[], Some(ENDER), &rules()),
        Whose::Bots(BotsWhy::HitTheBot)
    );
}

// >>> end (80)
#[test]
fn with_no_whom_rule_an_enderman_the_dragon_hurt_gets_the_water() {
    // The split race's no-whom arm (`[end_kit] whom = false`): every angry enderman is the
    // bot's, as on 9e1cfa0, so the one the dragon hurt gets the water and no skip is noted; with
    // the rule on, the same enderman is skipped.
    let mut w = the_end([16.5, 60.0, 10.5]);
    hurt(&mut w, 990, false, Some(DRAGON), "minecraft:mob_attack");
    let with = |whom: bool| {
        let mut t = (*table()).clone();
        t.end_kit.whom = whom;
        Plan::with_table(Aim::Race, std::sync::Arc::new(t))
    };
    let mut off = with(false);
    assert!(poured(&mut off, &w, 1), "{:#?}", off.events);
    assert!(
        !off.events
            .iter()
            .any(|e| e.what.starts_with("enderman on the dragon")),
        "{:#?}",
        off.events
    );
    let mut on = with(true);
    assert!(!poured(&mut on, &w, 1));
    assert_eq!(on.ender.dragon_skips.get("pour"), Some(&1));
}
// <<< end (80)
