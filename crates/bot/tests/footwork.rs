//! Footwork (issue 75, docs/problems/footwork.md): the feet against a melee mob and the shield
//! against a blow or an arrow, on a hand-built world: a flat floor, a zombie beside the bot.

use data::{BlockKind, EntityKind, ItemKind};
use plan::defend::{Defend, DefendStatus, Stance};
use plan::footwork::{self, Foe, FootRules, Move, Side};
use plan::make::{Goals, SurvivalRules, Table};
use plan::shield::{self, Duty, Guard, Shield, ThreatKind};
use plan::strike::FoeNext;
use protocol::S2c;
use sim::{Config, Sim, flat_world};
use world::{Act, Event, World};

const CONFIG: Config = Config {
    view_distance: 2,
    simulation_distance: 2,
    peaceful: true,
};

const ZOMBIE: i32 = 7;

fn state(k: BlockKind) -> u32 {
    k.info().unwrap().default_state
}

fn rules() -> SurvivalRules {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let goals: Goals = toml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    Table::new(&goals).unwrap().survival
}

fn foot_rules() -> FootRules {
    FootRules::compiled().unwrap()
}

/// The bot at (0.5, 64, 0.5) on a flat floor at y 63. `shut`: a wall two high at x -1 and along
/// z -1 and z 2 (west, north and south of the bot): no way back from a mob to the east.
fn floor(shut: bool) -> World {
    let mut m = flat_world(2, 63).unwrap();
    if shut {
        for y in 64..=65 {
            for i in -1..=2 {
                m.set_block(-1, y, i, state(BlockKind::Stone)).unwrap();
                m.set_block(i, y, -1, state(BlockKind::Stone)).unwrap();
                m.set_block(i, y, 2, state(BlockKind::Stone)).unwrap();
            }
        }
    }
    bot::lockstep::run(Sim::new(CONFIG, m), "rs-fw", 1, 30, 20, |_, _| {
        physics::Controls::default()
    })
    .world
}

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

fn with_shield(mut w: World) -> World {
    w.inventory
        .slots
        .insert(shield::OFF_HAND, (ItemKind::Shield, 1));
    w
}

fn choose(w: &World, at: [f64; 3], next: FoeNext, shield: bool) -> footwork::Footing {
    let body = w.body.unwrap();
    footwork::choose(
        w,
        &body,
        &Foe {
            pos: at,
            kind: EntityKind::Zombie,
            next,
        },
        Side::Left,
        shield,
        &foot_rules(),
    )
    .unwrap()
}

/// A zombie's reach is its half width, the attack reach and the player's half width.
#[test]
fn a_zombie_reaches_one_and_a_half_blocks() {
    let r = foot_rules().its_reach(EntityKind::Zombie).unwrap();
    assert!((r - (0.3 + 0.8282856 + 0.3)).abs() < 1e-9, "{r}");
    assert_eq!(foot_rules().its_reach(EntityKind::Creeper), None);
    assert_eq!(foot_rules().its_reach(EntityKind::Skeleton), None);
}

/// Inside its reach with its blow due (or not yet seen): out, backward and to the side.
#[test]
fn inside_its_reach_with_its_blow_due_backs_out() {
    let w = floor(false);
    for next in [FoeNext::Unknown, FoeNext::Due(3)] {
        let f = choose(&w, [1.7, 64.0, 0.5], next, false);
        assert_eq!(f.mv, Move::Back(Some(Side::Left)), "{next:?}");
        assert!(f.gap < 0.0);
        let (fw, back, left, right) = f.mv.keys();
        assert!(!fw && back && left && !right);
    }
}

/// Its blow on cooldown: the bot holds where it is and strikes.
#[test]
fn inside_its_reach_with_its_blow_spent_holds() {
    let w = floor(false);
    let f = choose(&w, [1.7, 64.0, 0.5], FoeNext::Due(15), false);
    assert_eq!(f.mv, Move::Hold);
}

/// Outside its reach and inside the bot's: across its approach.
#[test]
fn outside_its_reach_circles() {
    let w = floor(false);
    let f = choose(&w, [3.0, 64.0, 0.5], FoeNext::Unknown, false);
    assert!(f.gap >= foot_rules().margin, "{}", f.gap);
    assert_eq!(f.mv, Move::Circle(Side::Left));
}

/// No way back: the shield up with one in the off hand, else stand and trade.
#[test]
fn no_way_back_guards_with_a_shield_or_stands() {
    let w = floor(true);
    let f = choose(&w, [1.7, 64.0, 0.5], FoeNext::Unknown, true);
    assert_eq!(f.mv, Move::Guard);
    let f = choose(&w, [1.7, 64.0, 0.5], FoeNext::Unknown, false);
    assert_eq!(f.mv, Move::Stand);
}

/// The heading of each move, facing south (yaw 0): left is east of the facing's left hand.
#[test]
fn moves_head_where_their_keys_carry() {
    let near = |got: Option<f64>, want: f64| {
        let d = (got.unwrap() - want).rem_euclid(360.0);
        d.min(360.0 - d) < 1e-9
    };
    assert!(near(Move::Back(None).heading(0.0), 180.0));
    assert!(near(Move::Circle(Side::Left).heading(0.0), 270.0));
    assert!(near(Move::Circle(Side::Right).heading(0.0), 90.0));
    assert!(near(Move::Back(Some(Side::Left)).heading(0.0), 225.0));
    assert_eq!(Move::Hold.heading(0.0), None);
}

fn fight(w: &World) -> Defend {
    let d = Defend::new(w, ZOMBIE, EntityKind::Zombie, &rules(), 0);
    assert_eq!(d.stance, Stance::Fight);
    d
}

/// The fight in reach of a zombie whose swing is read: struck while its blow is spent (no step
/// back), backed out of its reach once its next blow is due. So the blow it would trade lands
/// on air: the zombie is struck without being hit back.
#[test]
fn a_zombie_is_struck_while_its_blow_is_spent_and_left_before_the_next() {
    let r = rules();
    let mut w = floor(false);
    add(&mut w, ZOMBIE, EntityKind::Zombie, [1.7, 64.0, 0.5]);
    let mut d = fight(&w);
    // The first tick: the swing marks are read and the fight faces it (no swing on the tick it
    // faces); no swing of the zombie seen yet, so its blow counts as due and the bot backs out.
    let (c, act, status) = d.step(&w, &r, 1);
    assert_eq!(status, DefendStatus::Running);
    assert!(c.back, "backs out of a blow not yet read: {c:?}");
    assert_eq!(act, None);
    // Its swing is seen now (the animate packet): a blow every 20 ticks.
    let now = w.session.server_ticks;
    w.entities.get_mut(&ZOMBIE).unwrap().swung_at = Some(now);
    let (c, act, _) = d.step(&w, &r, 2);
    assert!(
        !c.back && !c.left && !c.right,
        "holds while its blow is spent: {c:?}"
    );
    // The strike goes now: plain, or a crit jump (its blow is spent long enough for the arc,
    // `strike::when`) whose swing lands on the fall.
    assert!(
        act == Some(Act::Attack { entity: ZOMBIE }) || c.jump,
        "strikes while its blow is spent: {act:?} {c:?}"
    );
    // 13 ticks on, its next blow is due within the window: out again.
    let (c, _, _) = d.step(&w, &r, 15);
    assert!(c.back, "backs out before its next blow: {c:?}");
    assert!(d.foot_counts.backs >= 2, "{:?}", d.foot_counts);
    assert!(
        d.notes
            .iter()
            .any(|n| n.starts_with("footwork: back out on Zombie")),
        "{:?}",
        d.notes
    );
}

/// A fight with no way back and a shield asks the shield up and does not strike.
#[test]
fn a_fight_with_no_way_back_asks_the_shield() {
    let r = rules();
    let mut w = with_shield(floor(true));
    add(&mut w, ZOMBIE, EntityKind::Zombie, [1.7, 64.0, 0.5]);
    let mut d = fight(&w);
    let _ = d.step(&w, &r, 1);
    let (_, act, _) = d.step(&w, &r, 2);
    assert_eq!(act, None, "no strike behind the shield");
    assert!(d.guard_yaw.is_some(), "the shield is asked up");
    assert!(d.notes.iter().any(|n| n.starts_with("footwork: guard")));
}

const FREE: Duty = Duty {
    free: true,
    placing: false,
    striking: None,
    guard: None,
};

/// The shield goes up for a melee guard and comes down when the guard ends.
#[test]
fn a_melee_guard_raises_the_shield_and_its_end_lowers_it() {
    let w = with_shield(floor(false));
    let mut s = Shield::default();
    let guard = Duty {
        guard: Some(Guard {
            yaw: 270.0,
            why: "Zombie 7".to_owned(),
        }),
        ..FREE
    };
    let step = s.step(&w, 10, &guard);
    assert_eq!(step.act, Some(Act::UseOffHand));
    assert_eq!(step.yaw, Some(270.0));
    assert!(step.notes[0].starts_with("shield raised against a melee blow"));
    assert_eq!(s.guards, 1);
    let step = s.step(&w, 11, &guard);
    assert_eq!(step.act, None, "held up");
    let striking = Duty {
        striking: Some("Zombie 7 in reach at 1.4".to_owned()),
        ..FREE
    };
    let step = s.step(&w, 12, &striking);
    assert_eq!(step.act, Some(Act::ReleaseUse), "lowered to strike");
    assert!(s.raised_at.is_none());
}

/// An arrow in flight at the bot raises the shield toward it; one flying wide, or stuck, does
/// not count.
#[test]
fn an_arrow_in_flight_raises_the_shield() {
    let mut w = with_shield(floor(false));
    // From 10 east, at the bot's middle, 2.5 a tick west.
    add(&mut w, 9, EntityKind::Arrow, [10.5, 64.9, 0.5]);
    w.entities.get_mut(&9).unwrap().velocity = Some([-2.5, 0.0, 0.0]);
    let t = shield::threats(&w);
    assert_eq!(t.len(), 1);
    assert_eq!(t[0].kind, ThreatKind::Arrow);
    let mut s = Shield::default();
    let step = s.step(&w, 10, &FREE);
    assert_eq!(step.act, Some(Act::UseOffHand));
    assert!(step.notes[0].contains("arrow"), "{:?}", step.notes);
    // Wide: its line passes 3 off. Stuck: no speed.
    w.entities.get_mut(&9).unwrap().velocity = Some([-2.5, 0.0, 0.75]);
    assert!(shield::threats(&w).is_empty(), "wide");
    w.entities.get_mut(&9).unwrap().velocity = Some([0.0, 0.0, 0.0]);
    assert!(shield::threats(&w).is_empty(), "stuck");
    assert_eq!(
        shield::arrow_in([10.5, 64.9, 0.5], [-2.5, 0.0, 0.0], [0.5, 64.9, 0.5]),
        Some(4.0)
    );
}

/// The shield's slow walk holds the back and side keys to one tick in five, as the forward one.
#[test]
fn a_raised_shield_slows_the_back_and_side_keys() {
    let c = physics::Controls {
        back: true,
        left: true,
        yaw: 0.0,
        ..physics::Controls::default()
    };
    let moving = (0..10)
        .filter(|t| {
            let s = shield::controls(c, 90.0, *t);
            s.back || s.left
        })
        .count();
    assert_eq!(moving, 2);
}
