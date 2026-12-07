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

/// Blocks or food in the first hotbar slot (window slot 36).
fn give(w: &mut World, item: ItemKind, n: i32, slot: i16) {
    w.inventory.slots.insert(slot, (item, n));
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

/// A zombie a step or two under the bot, or a drop over it, is backed out from as a level one is
/// (blows probe 46975449462: the fight stood still, or walked off the edge, until it struck).
#[test]
fn a_zombie_off_the_level_is_answered() {
    let w = floor(false);
    for y in [61.2, 66.0] {
        let f = choose(&w, [1.7, y, 0.5], FoeNext::Unknown, false);
        assert!(matches!(f.mv, Move::Back(_)), "{y}: {f:?}");
        assert!(f.off_level);
    }
    let body = w.body.unwrap();
    for y in [60.0, 69.0] {
        let foe = Foe {
            pos: [1.7, y, 0.5],
            kind: EntityKind::Zombie,
            next: FoeNext::Unknown,
        };
        let f = footwork::choose(&w, &body, &foe, Side::Left, false, &foot_rules());
        assert_eq!(f, None, "{y}");
    }
}

/// A zombie just out of the bot's reach is let come, not walked at; one that does not come is
/// closed in on.
#[test]
fn a_zombie_coming_is_let_come() {
    let r = rules();
    let mut w = floor(false);
    add(&mut w, ZOMBIE, EntityKind::Zombie, [3.0, 62.5, 1.5]);
    let mut d = fight(&w);
    let (c, _, _) = d.step(&w, &r, 1);
    assert!(!c.forward, "let come: {c:?}");
    assert!(
        d.notes
            .iter()
            .any(|n| n.starts_with("footwork: let Zombie")),
        "{:?}",
        d.notes
    );
    let mut forward = false;
    for t in 2..60 {
        forward |= d.step(&w, &r, t).0.forward;
    }
    assert!(forward, "closed in on after the wait: {:?}", d.notes);
}

/// With a second zombie near, the coming one is not let come: in a crowd the wait let the
/// others strike (paired race 47024662555).
#[test]
fn a_zombie_in_a_crowd_is_not_let_come() {
    let r = rules();
    let mut w = floor(false);
    add(&mut w, ZOMBIE, EntityKind::Zombie, [3.0, 62.5, 1.5]);
    add(&mut w, ZOMBIE + 1, EntityKind::Zombie, [-3.5, 62.5, 4.5]);
    let mut d = fight(&w);
    let _ = d.step(&w, &r, 1);
    assert!(
        !d.notes
            .iter()
            .any(|n| n.starts_with("footwork: let Zombie")),
        "{:?}",
        d.notes
    );
    assert!(
        d.notes
            .iter()
            .any(|n| n.starts_with("footwork: a crowd of 2")),
        "{:?}",
        d.notes
    );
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

// The swarm (race 46855683980, #76's typecraft lane, rs-l00-b00 at tick 13,800): five spiders at
// night round the bot at its crafting table, the defend's foe switched between two of them (each
// switch a fresh fight), health 20 to 0.2 in 900 ticks. Here: five spiders round the bot on a
// flat floor, stone under grass.

/// Five spiders as b00 had them: two in reach, three a few blocks off.
fn spiders(w: &mut World, n: usize) {
    let at = [
        [1.7, 64.0, 0.5],
        [0.5, 64.0, 2.0],
        [-2.5, 64.0, 0.5],
        [3.5, 64.0, 3.5],
        [0.5, 64.0, -4.0],
    ];
    for (i, p) in at.iter().take(n).enumerate() {
        add(w, 20 + i32::try_from(i).unwrap(), EntityKind::Spider, *p);
    }
}

/// Three or more melee foes near: the defend never fights, whatever the health.
#[test]
fn a_swarm_is_never_fought() {
    let r = rules();
    let mut w = floor(false);
    spiders(&mut w, 2);
    assert_eq!(
        Defend::new(&w, 20, EntityKind::Spider, &r, 0).stance,
        Stance::Fight,
        "two spiders are fought"
    );
    let mut w = floor(false);
    spiders(&mut w, 5);
    assert_eq!(footwork::swarm(&w, &foot_rules()), Some(5));
    let d = Defend::new(&w, 20, EntityKind::Spider, &r, 0);
    assert_eq!(d.stance, Stance::Retreat, "five spiders are not");
}

/// b00's case: a fight begun on one spider turns to a retreat when the swarm gathers, with a
/// note, and a spider in its face starts the dig-in under the feet: no fight, no flip back.
#[test]
fn b00s_swarm_digs_in_under_the_feet() {
    let r = rules();
    let mut w = floor(false);
    give(&mut w, ItemKind::Cobblestone, 16, 37);
    spiders(&mut w, 1);
    let mut d = Defend::new(&w, 20, EntityKind::Spider, &r, 0);
    assert_eq!(d.stance, Stance::Fight);
    let _ = d.step(&w, &r, 1);
    // The swarm gathers.
    for (i, p) in [[0.5, 64.0, 2.0], [-2.5, 64.0, 0.5], [3.5, 64.0, 3.5]]
        .iter()
        .enumerate()
    {
        add(
            &mut w,
            30 + i32::try_from(i).unwrap(),
            EntityKind::Spider,
            *p,
        );
    }
    let mut dug = false;
    for t in 2..12 {
        let (c, act, status) = d.step(&w, &r, t);
        assert_eq!(status, DefendStatus::Running);
        assert!(!c.forward, "never closes on a swarm: {c:?}");
        assert!(
            !matches!(act, Some(Act::Attack { .. })),
            "no strike from the swarm's fight"
        );
        if let Some(Act::Dig { pos, .. }) = act {
            assert_eq!(
                (pos.x, pos.y, pos.z),
                (0, 63, 0),
                "the block under the feet"
            );
            dug = true;
        }
    }
    assert_eq!(d.stance, Stance::Retreat);
    assert!(dug, "the dig-in digs: {:?}", d.notes);
    assert!(
        d.notes.iter().any(|n| n.starts_with("swarm: ")),
        "{:?}",
        d.notes
    );
    assert!(
        d.notes.iter().any(|n| n.starts_with("dig in: ")),
        "{:?}",
        d.notes
    );
}

/// Under the danger line one melee foe in the face is enough to dig in.
#[test]
fn under_the_danger_line_a_zombie_in_the_face_digs_in() {
    let r = rules();
    let mut w = floor(false);
    add(&mut w, ZOMBIE, EntityKind::Zombie, [1.7, 64.0, 0.5]);
    give(&mut w, ItemKind::Cobblestone, 16, 37);
    w.player.health = Some(r.danger_health - 1.0);
    let mut d = Defend::new(&w, ZOMBIE, EntityKind::Zombie, &r, 0);
    assert_eq!(d.stance, Stance::Retreat);
    let _ = d.step(&w, &r, 1);
    assert!(
        d.notes
            .iter()
            .any(|n| n.starts_with("dig in: ") && n.contains("under the danger line")),
        "{:?}",
        d.notes
    );
}

/// A bot already in a shaft one wide (an earlier dig-in) holds there: it does not dig deeper.
#[test]
fn in_a_shaft_the_swarm_is_waited_out() {
    let r = rules();
    let mut m = flat_world(2, 63).unwrap();
    for y in 64..=65 {
        for (x, z) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            m.set_block(x, y, z, state(BlockKind::Stone)).unwrap();
        }
    }
    let mut w = bot::lockstep::run(Sim::new(CONFIG, m), "rs-fw", 1, 30, 20, |_, _| {
        physics::Controls::default()
    })
    .world;
    assert!(plan::dig_in::in_shaft(&w));
    // Spiders on the rim, 1.5 up (the shaft's floor stands for b00's two blocks down).
    for (i, p) in [[1.5, 66.0, 0.5], [0.5, 66.0, 1.5], [-0.5, 66.0, 0.5]]
        .iter()
        .enumerate()
    {
        add(
            &mut w,
            40 + i32::try_from(i).unwrap(),
            EntityKind::Spider,
            *p,
        );
    }
    let mut d = Defend::new(&w, 40, EntityKind::Spider, &r, 0);
    assert_eq!(d.stance, Stance::Retreat);
    for t in 1..5 {
        let (c, act, _) = d.step(&w, &r, t);
        assert_eq!(act, None, "no dig, no strike");
        assert!(!c.forward && !c.back && !c.jump);
    }
    assert!(d.notes.iter().any(|n| n.starts_with("held in a shaft")));
    assert!(d.dug_in_ticks >= 4);
}

/// The bot three down in a shaft one wide (cut under (0, 64, 0): cells 63, 62 and 61), as a
/// dig-in leaves it; `seal`: a block over its head at 63.
fn shaft(seal: bool) -> World {
    let mut m = flat_world(2, 63).unwrap();
    for y in 61..=63 {
        m.set_block(0, y, 0, state(BlockKind::Air)).unwrap();
    }
    let mut w = bot::lockstep::run(Sim::new(CONFIG, m), "rs-fw", 1, 30, 20, |_, _| {
        physics::Controls::default()
    })
    .world;
    assert_eq!(plan::path::feet_cell(w.body.unwrap().pos), (0, 61, 0));
    if seal {
        w.step(&Event::Packet(S2c::BlockUpdate {
            pos: (0, 63, 0),
            state: state(BlockKind::Cobblestone),
        }));
    }
    w
}

/// Down, the block goes over the head, placed against a shaft wall (the mouth has nothing to
/// place against).
#[test]
fn down_the_shaft_is_sealed_over_the_head() {
    let mut w = shaft(false);
    give(&mut w, ItemKind::Cobblestone, 16, 36);
    let mut di = plan::dig_in::DigIn::held(&w, 0);
    di.phase = plan::dig_in::Phase::Seal;
    let mut placed = None;
    for t in 1..6 {
        if let plan::dig_in::Status::Running(_, Some(Act::UseOn { pos, face })) =
            di.step(&w, t, 3, 40, None)
        {
            placed = Some(((pos.x, pos.y, pos.z), face));
            break;
        }
    }
    let (on, face) = placed.expect("a click to place the seal");
    assert_eq!(
        on.1, 63,
        "against a shaft wall at the level over the head: {on:?}"
    );
    assert_eq!(
        on.0.abs() + on.2.abs(),
        1,
        "a wall beside the column: {on:?}"
    );
    assert!((2..=5).contains(&face), "a side face: {face}");
    // The block shows: sealed, noted.
    w.step(&Event::Packet(S2c::BlockUpdate {
        pos: (0, 63, 0),
        state: state(BlockKind::Cobblestone),
    }));
    let _ = di.step(&w, 20, 3, 40, None);
    assert_eq!(di.phase, plan::dig_in::Phase::Sealed);
    assert!(
        di.notes.iter().any(|n| n.starts_with("sealed in: ")),
        "{:?}",
        di.notes
    );
}

/// Sealed and hungry, the bot eats: the safest moment to.
#[test]
fn sealed_in_the_bot_eats() {
    let mut w = shaft(true);
    assert!(plan::dig_in::sealed(&w));
    give(&mut w, ItemKind::Bread, 4, 36);
    w.player.food = Some(12);
    let mut di = plan::dig_in::DigIn::held(&w, 0);
    assert_eq!(di.phase, plan::dig_in::Phase::Sealed);
    let mut acts = Vec::new();
    for t in 1..4 {
        if let plan::dig_in::Status::Running(_, Some(a)) =
            di.step(&w, t, 3, 40, Some(ItemKind::Bread))
        {
            acts.push(a);
        }
    }
    assert!(acts.contains(&Act::UseItem), "{acts:?}");
    assert!(
        di.notes.iter().any(|n| n.starts_with("eat Bread dug in")),
        "{:?}",
        di.notes
    );
}

/// A cell under the feet not known safe is never dug into: lava seen beside it, and the dig-in
/// turns to a pillar of held blocks.
#[test]
fn lava_beside_the_floor_turns_the_dig_to_a_pillar() {
    let mut m = flat_world(2, 63).unwrap();
    m.set_block(1, 63, 0, state(BlockKind::Lava)).unwrap();
    let mut w = bot::lockstep::run(Sim::new(CONFIG, m), "rs-fw", 1, 30, 20, |_, _| {
        physics::Controls::default()
    })
    .world;
    give(&mut w, ItemKind::Cobblestone, 16, 36);
    let why = plan::dig_in::refuse(&w, (0, 63, 0), 40).expect("refused");
    assert!(why.contains("Lava"), "{why}");
    let di = plan::dig_in::DigIn::new(&w, 0, 200, 40, 3, -54).unwrap();
    assert_eq!(di.phase, plan::dig_in::Phase::Pillar { placed: 0 });
    assert!(
        di.notes.iter().any(|n| n.contains("a pillar instead")),
        "{:?}",
        di.notes
    );
}

/// A drop seen under the floor is no safe dig either; with too few blocks for a pillar the
/// dig-in is refused, and the retreat goes on.
#[test]
fn a_drop_seen_under_the_floor_is_never_dug_into() {
    let mut m = flat_world(2, 63).unwrap();
    // A cave under the floor, seen through an opening beside the bot.
    for (x, y) in [(0, 62), (1, 62), (1, 63)] {
        m.set_block(x, y, 0, state(BlockKind::Air)).unwrap();
    }
    let mut w = bot::lockstep::run(Sim::new(CONFIG, m), "rs-fw", 1, 30, 20, |_, _| {
        physics::Controls::default()
    })
    .world;
    give(&mut w, ItemKind::Cobblestone, 1, 36);
    if let Some(why) = plan::dig_in::refuse(&w, (0, 63, 0), 40) {
        assert!(why.contains("drop") || why.contains("not seen"), "{why}");
    } else {
        panic!("a dig over a seen drop");
    }
    let err = plan::dig_in::DigIn::new(&w, 0, 200, 40, 3, -54).unwrap_err();
    assert!(err.contains("too few blocks"), "{err}");
}

/// Deep in the overworld (a shaft's floor at or under the lava-lake level, -54) no shaft is dug,
/// however sound the seen cells: a pillar instead. The same floor higher up is dug.
#[test]
fn under_the_lava_lake_level_a_pillar_not_a_shaft() {
    let deep = |ground: i32| {
        let m = flat_world(2, ground).unwrap();
        let mut w = bot::lockstep::run(Sim::new(CONFIG, m), "rs-fw", 1, 30, 20, |_, _| {
            physics::Controls::default()
        })
        .world;
        give(&mut w, ItemKind::Cobblestone, 16, 36);
        w
    };
    // Feet at -51: the floor three down at -54.
    let w = deep(-52);
    assert_eq!(plan::path::feet_cell(w.body.unwrap().pos).1, -51);
    let di = plan::dig_in::DigIn::new(&w, 0, 200, 40, 3, -54).unwrap();
    assert_eq!(di.phase, plan::dig_in::Phase::Pillar { placed: 0 });
    assert!(
        di.notes.iter().any(|n| n.contains("lava-lake level")),
        "{:?}",
        di.notes
    );
    // Feet at -50: the floor at -53, over the line: dug.
    let w = deep(-51);
    let di = plan::dig_in::DigIn::new(&w, 0, 200, 40, 3, -54).unwrap();
    assert_eq!(di.phase, plan::dig_in::Phase::Dig);
}

/// #171 (docs/problems/dig-in.md): a blow knocks the bot a cell over before the first cell is
/// dug: the shaft begins again where the feet landed, noted; the fourth knock fails it (race
/// 47819125662: 14 of 18 dig-ins failed on the first knock).
#[test]
fn a_knock_before_the_first_dig_begins_the_shaft_again() {
    let mut w = floor(false);
    give(&mut w, ItemKind::Cobblestone, 16, 36);
    let mut di = plan::dig_in::DigIn::new(&w, 0, 200, 40, 3, -54).unwrap();
    assert_eq!(di.phase, plan::dig_in::Phase::Dig);
    assert_eq!(di.mouth, (0, 64, 0));
    for knock in 1..=4_u32 {
        let mut body = w.body.unwrap();
        body.pos[0] += 1.0;
        w.body = Some(body);
        let s = di.step(&w, u64::from(knock), 3, 40, None);
        if knock <= 3 {
            assert!(matches!(s, plan::dig_in::Status::Running(..)), "{s:?}");
            assert_eq!(di.mouth, (i32::try_from(knock).unwrap(), 64, 0));
            assert_eq!(di.knocked, knock);
        } else {
            assert!(
                matches!(&s, plan::dig_in::Status::Failed(why) if why.contains("left the shaft")),
                "{s:?}"
            );
        }
    }
    assert_eq!(
        di.notes
            .iter()
            .filter(|n| n.starts_with("dig in knocked to"))
            .count(),
        3,
        "{:?}",
        di.notes
    );
}

/// #171: a shaft that falls into a cave (rs-l01-b05: one cell dug, three down, a zombie
/// dungeon beside it) is walled at its open sides, the feet's level first, before the seal.
#[test]
fn a_shaft_into_a_cave_is_walled_before_the_seal() {
    let mut m = flat_world(2, 63).unwrap();
    for y in 61..=63 {
        m.set_block(0, y, 0, state(BlockKind::Air)).unwrap();
    }
    for y in 61..=62 {
        m.set_block(1, y, 0, state(BlockKind::Air)).unwrap();
    }
    let mut w = bot::lockstep::run(Sim::new(CONFIG, m), "rs-fw", 1, 30, 20, |_, _| {
        physics::Controls::default()
    })
    .world;
    assert_eq!(plan::path::feet_cell(w.body.unwrap().pos), (0, 61, 0));
    give(&mut w, ItemKind::Cobblestone, 16, 36);
    assert_eq!(
        plan::dig_in::open_sides(&w, (0, 61, 0)),
        vec![(1, 61, 0), (1, 62, 0)]
    );
    let mut di = plan::dig_in::DigIn::held(&w, 0);
    di.phase = plan::dig_in::Phase::Dig;
    di.mouth = (0, 64, 0);
    let _ = di.step(&w, 1, 3, 40, None);
    assert_eq!(di.phase, plan::dig_in::Phase::Wall, "{:?}", di.notes);
    assert!(
        di.notes
            .iter()
            .any(|n| n.starts_with("dug in open: 2 sides")),
        "{:?}",
        di.notes
    );
    let click = |di: &mut plan::dig_in::DigIn, w: &World, from: u64| {
        (from..from + 8).find_map(|t| match di.step(w, t, 3, 40, None) {
            plan::dig_in::Status::Running(_, Some(Act::UseOn { pos, face })) => {
                Some(((pos.x, pos.y, pos.z), face))
            }
            _ => None,
        })
    };
    // The feet's side first: clicked on the top of the floor under it.
    assert_eq!(click(&mut di, &w, 2), Some(((1, 60, 0), 1)));
    w.step(&Event::Packet(S2c::BlockUpdate {
        pos: (1, 61, 0),
        state: state(BlockKind::Cobblestone),
    }));
    // Then the head's side, on the top of the block just placed.
    assert_eq!(click(&mut di, &w, 20), Some(((1, 61, 0), 1)));
    assert!(
        di.notes
            .iter()
            .any(|n| n.starts_with("walled a side: 1 open left")),
        "{:?}",
        di.notes
    );
    w.step(&Event::Packet(S2c::BlockUpdate {
        pos: (1, 62, 0),
        state: state(BlockKind::Cobblestone),
    }));
    let _ = di.step(&w, 40, 3, 40, None);
    assert_eq!(di.phase, plan::dig_in::Phase::Seal, "{:?}", di.notes);
}

/// #171: a melee blow on a bot held sealed in ends the hold (rs-l04-b10 sat sealed from 4.4
/// health to death): the defend fights or runs.
#[test]
fn a_hold_struck_by_a_melee_blow_ends() {
    let mut w = shaft(true);
    let mut di = plan::dig_in::DigIn::held(&w, 0);
    assert_eq!(di.phase, plan::dig_in::Phase::Sealed);
    let from = w.session.server_ticks;
    assert!(matches!(
        di.step(&w, 1, 3, 40, None),
        plan::dig_in::Status::Running(..)
    ));
    w.hits.push(world::Hit {
        at_tick: from + 1,
        damage_type: "mob_attack".to_owned(),
        cause: Some(EntityKind::Zombie),
        direct: Some(EntityKind::Zombie),
    });
    let s = di.step(&w, 2, 3, 40, None);
    assert!(
        matches!(&s, plan::dig_in::Status::Failed(why) if why.starts_with("struck while held")),
        "{s:?}"
    );
}

/// A silverfish fits beside the body in a shaft (docs/problems/end-kit-down.md wall 4: race
/// 46943275877 sealed in with them, health 19 to 0): three are fought, never dug in from.
#[test]
fn silverfish_are_fought_not_dug_in_from() {
    let r = rules();
    let mut w = floor(false);
    give(&mut w, ItemKind::Cobblestone, 16, 37);
    for (i, p) in [[1.7, 64.0, 0.5], [0.5, 64.0, 2.0], [-1.5, 64.0, 0.5]]
        .iter()
        .enumerate()
    {
        add(
            &mut w,
            20 + i32::try_from(i).unwrap(),
            EntityKind::Silverfish,
            *p,
        );
    }
    assert_eq!(footwork::swarm(&w, &foot_rules()), None);
    let mut d = Defend::new(&w, 20, EntityKind::Silverfish, &r, 0);
    assert_eq!(d.stance, Stance::Fight);
    for t in 1..4 {
        let _ = d.step(&w, &r, t);
    }
    assert!(
        d.notes.iter().any(|n| n.starts_with("small swarm fought")),
        "{:?}",
        d.notes
    );
    // Under the danger line it is a retreat, and still no shaft.
    w.player.health = Some(r.danger_health - 1.0);
    let mut d = Defend::new(&w, 20, EntityKind::Silverfish, &r, 0);
    for t in 1..4 {
        let _ = d.step(&w, &r, t);
    }
    assert!(d.dig_in.is_none());
    assert!(
        d.notes.iter().any(|n| n.starts_with("dig in refused: ")),
        "{:?}",
        d.notes
    );
}

/// A silverfish that came into the held shaft ends the hold.
#[test]
fn a_silverfish_in_the_shaft_ends_the_hold() {
    let r = rules();
    let mut w = shaft(true);
    for (i, p) in [[1.5, 64.0, 0.5], [0.5, 64.0, 1.5], [-0.5, 64.0, 0.5]]
        .iter()
        .enumerate()
    {
        add(
            &mut w,
            40 + i32::try_from(i).unwrap(),
            EntityKind::Spider,
            *p,
        );
    }
    let mut d = Defend::new(&w, 40, EntityKind::Spider, &r, 0);
    d.dig_in = Some(plan::dig_in::DigIn::held(&w, 0));
    let _ = d.step(&w, &r, 1);
    assert!(d.dig_in.is_some(), "{:?}", d.notes);
    add(&mut w, 50, EntityKind::Silverfish, [0.3, 61.0, 0.3]);
    let _ = d.step(&w, &r, 2);
    assert!(d.dig_in.is_none());
    assert!(
        d.notes.iter().any(|n| n.starts_with("dig in broken: ")),
        "{:?}",
        d.notes
    );
}

/// 75c (race 47107563576 rs-l01-b02, a bot that cut stairs down): the way back is a one-block
/// step up. With the blow due and no level way, the bot backs up the step with a jump instead of
/// standing in reach.
#[test]
fn no_level_way_back_climbs_a_step() {
    let mut m = flat_world(2, 63).unwrap();
    for i in -1..=2 {
        for y in 64..=65 {
            m.set_block(i, y, -1, state(BlockKind::Stone)).unwrap();
            m.set_block(i, y, 2, state(BlockKind::Stone)).unwrap();
        }
        // West: a step, one block high, air over it.
        m.set_block(-1, 64, i, state(BlockKind::Stone)).unwrap();
    }
    let w = bot::lockstep::run(Sim::new(CONFIG, m), "rs-fw", 1, 30, 20, |_, _| {
        physics::Controls::default()
    })
    .world;
    let f = choose(&w, [1.7, 64.0, 0.5], FoeNext::Due(3), false);
    assert!(matches!(f.mv, Move::Back(_)), "{:?}", f.mv);
    assert!(f.climb);
    // A wall two high is no step: the old answer stands.
    let f = choose(&floor(true), [1.7, 64.0, 0.5], FoeNext::Due(3), false);
    assert_eq!(f.mv, Move::Stand);
    assert!(!f.climb);
}

// >>> 75e: the blaze's touch clock and the wither skeleton (docs/problems/footwork.md "Issue 75e").

const BLAZE: i32 = 30;

/// A blaze's charge flag (metadata 16, bit 1).
fn charge(w: &mut World, id: i32, on: bool) {
    w.entities
        .get_mut(&id)
        .unwrap()
        .metadata
        .insert(16, protocol::metadata::MetaValue::Byte(u8::from(on)));
}

/// The clock reads the jar's timer: nothing seen, unknown; the flag turned on, 60 ticks; turned
/// off (the volley's end), 100; a touch, 20; the latest sign wins.
#[test]
fn a_blazes_touch_clock_follows_its_flag_and_touches() {
    let rules = foot_rules().blaze;
    let mut c = plan::footwork::BlazeClock::default();
    c.read(false, false, 10);
    assert_eq!(c.next(&rules, 10), FoeNext::Unknown, "no change seen");
    c.read(true, false, 20);
    assert_eq!(c.next(&rules, 30), FoeNext::Due(50));
    c.read(false, false, 92);
    assert_eq!(c.next(&rules, 92), FoeNext::Due(100));
    assert_eq!(c.next(&rules, 200), FoeNext::Due(0));
    c.read(false, true, 300);
    assert_eq!(c.next(&rules, 305), FoeNext::Due(15));
}

/// A wither skeleton's blow due, inside its reach: backed out of, as a zombie's (its box is 0.7
/// wide: its reach is a little longer); its blow spent: held.
#[test]
fn a_wither_skeletons_blow_due_is_backed_out() {
    let w = floor(false);
    let body = w.body.unwrap();
    let r = foot_rules().its_reach(EntityKind::WitherSkeleton).unwrap();
    assert!((r - (0.35 + 0.8282856 + 0.3)).abs() < 1e-9, "{r}");
    let foe = Foe {
        pos: [1.8, 64.0, 0.5],
        kind: EntityKind::WitherSkeleton,
        next: FoeNext::Due(2),
    };
    let f = footwork::choose(&w, &body, &foe, Side::Left, false, &foot_rules()).unwrap();
    assert_eq!(f.mv, Move::Back(Some(Side::Left)));
    let spent = Foe {
        next: FoeNext::Due(15),
        ..foe
    };
    let f = footwork::choose(&w, &body, &spent, Side::Left, false, &foot_rules()).unwrap();
    assert_eq!(f.mv, Move::Hold);
}

/// The fight on a blaze in touch: stepped off while its touch could land (nothing seen of its
/// timer), stayed in and struck once its volley is seen to begin (no touch for 60 ticks), stepped
/// off again as the 60 run out.
#[test]
fn a_blaze_in_touch_is_stayed_on_while_its_touch_is_spent() {
    let r = rules();
    let mut w = floor(false);
    add(&mut w, BLAZE, EntityKind::Blaze, [2.0, 64.0, 0.5]);
    let mut d = Defend::new(&w, BLAZE, EntityKind::Blaze, &r, 0);
    let (c, _, _) = d.step(&w, &r, 1);
    assert_eq!(
        d.kept_off, 1,
        "stepped off, its timer unknown: {c:?} {:?}",
        d.notes
    );
    charge(&mut w, BLAZE, true);
    let (c, _, _) = d.step(&w, &r, 2);
    assert_eq!(d.kept_off, 1, "stays: {c:?} {:?}", d.notes);
    assert!(!c.forward, "{c:?}");
    assert_eq!(d.touch_stays, 1);
    assert!(
        d.notes
            .iter()
            .any(|n| n.starts_with("footwork: stay in the touch of Blaze 30")),
        "{:?}",
        d.notes
    );
    // 60 from the flag at tick 2: due at 62, within the 8-tick window from 54.
    let _ = d.step(&w, &r, 50);
    assert_eq!(d.kept_off, 1);
    let _ = d.step(&w, &r, 55);
    assert_eq!(d.kept_off, 2, "its touch near: stepped off");
    assert_eq!(d.touch_stay_ticks, 2);
}
// <<< 75e

/// 75i: alight, the health counts the burn off: a blaze not fought at 10 with nothing to heal
/// (its line 8, felt 5), nor a zombie at 12 (felt 7); not alight, both are.
#[test]
fn a_burning_bot_counts_the_burn_off_its_health() {
    let r = rules();
    let mut w = floor(false);
    add(&mut w, BLAZE, EntityKind::Blaze, [2.5, 64.0, 0.5]);
    add(&mut w, ZOMBIE, EntityKind::Zombie, [-1.5, 64.0, 0.5]);
    w.player.food = Some(9);
    w.player.health = Some(10.0);
    assert_eq!(
        Defend::new(&w, BLAZE, EntityKind::Blaze, &r, 0).stance,
        Stance::Fight
    );
    w.player.on_fire = true;
    let d = Defend::new(&w, BLAZE, EntityKind::Blaze, &r, 0);
    assert_eq!(d.stance, Stance::Retreat);
    assert!(
        d.notes
            .iter()
            .any(|n| n.starts_with("footwork: burning at health Some(10.0)")),
        "{:?}",
        d.notes
    );
    w.player.health = Some(12.0);
    assert_eq!(
        Defend::new(&w, ZOMBIE, EntityKind::Zombie, &r, 0).stance,
        Stance::Retreat
    );
    w.player.on_fire = false;
    assert_eq!(
        Defend::new(&w, ZOMBIE, EntityKind::Zombie, &r, 0).stance,
        Stance::Fight
    );
}
