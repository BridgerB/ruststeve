//! Issue 74 (docs/problems/crits.md): `plan::strike::when` on hand-built worlds. A stone floor to
//! y 63, the feet at (0.5, 64, 0.5), a zombie-sized target 2 east. Each test plays the helper's
//! choice tick by tick through the physics (a jump pressed when it says jump, the swing's charge
//! counting down) and reads the first blow it strikes.

use std::sync::Arc;

use data::{BlockKind, EntityKind};
use physics::{Body, Controls};
use plan::strike::{self, Blow, CritRules, FoeNext, Guard, Plain, Strike, Target, Weapon};
use protocol::S2c;
use protocol::chunk::{Column, Paletted, Section};
use world::{Event, World};

const FEET: [f64; 3] = [0.5, 64.0, 0.5];
const ZOMBIE: Target = Target {
    pos: [2.5, 64.0, 0.5],
    half_width: 0.3,
    height: 1.95,
    living: true,
    dragon: false,
    kind: Some(EntityKind::Zombie),
};
const REACH: f64 = 3.0;
const DANGER: f32 = 8.0;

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

/// Stone to y 63, air over it, 3 by 3 chunk columns round the origin; full health.
fn flat() -> World {
    let mut w = World::new();
    w.step(&Event::Packet(S2c::Login {
        entity_id: 1,
        view_distance: 8,
        simulation_distance: 8,
        dimension_type: 0,
        dimension: "minecraft:overworld".to_owned(),
        game_type: 0,
    }));
    let mut sections = vec![section(BlockKind::Stone); 4];
    sections.extend(std::iter::repeat_n(section(BlockKind::Air), 12));
    let col = Arc::new(Column { min_y: 0, sections });
    for x in -1..=1 {
        for z in -1..=1 {
            w.step(&Event::Packet(S2c::LevelChunkWithLight {
                x,
                z,
                column: Arc::clone(&col),
            }));
        }
    }
    w.body = Some(Body {
        pos: FEET,
        on_ground: true,
        ..Body::default()
    });
    w.player.pos = Some(FEET);
    w.player.health = Some(20.0);
    w.player.food = Some(20);
    w
}

fn rules() -> CritRules {
    CritRules::compiled().unwrap()
}

/// What happened over a fight's ticks: the ticks the helper jumped, and the first blow with the
/// body it was struck from.
struct Played {
    jumps: Vec<u64>,
    blow: Option<(u64, Blow, Body)>,
}

/// Plays `when` from a swing due in `due` ticks, at most 40 ticks, until the first blow.
fn play(w: &World, start: Body, due: u64, guard: &Guard) -> Played {
    let rules = rules();
    let solid = |x, y, z| w.solid(x, y, z);
    let fluid = |x, y, z| w.fluid(x, y, z);
    let mut body = start;
    let mut out = Played {
        jumps: Vec::new(),
        blow: None,
    };
    for t in 0..40u64 {
        let weapon = Weapon {
            item: Some(data::ItemKind::IronSword),
            due: due.saturating_sub(t),
        };
        let choice = strike::when(w, &body, &ZOMBIE, &weapon, guard, &rules);
        let jump = match choice {
            Strike::Hit(b) => {
                out.blow = Some((t, b, body));
                return out;
            }
            Strike::Jump => {
                out.jumps.push(t);
                true
            }
            Strike::Wait(_) => false,
        };
        let c = Controls {
            jump,
            ..Controls::default()
        };
        body = physics::step(&solid, &fluid, &body, &c);
    }
    out
}

fn guard() -> Guard<'static> {
    Guard {
        danger_health: DANGER,
        blow: &[],
        reach: REACH,
        foe_next: FoeNext::NotMelee,
    }
}

fn start(w: &World) -> Body {
    w.body.unwrap()
}

#[test]
fn the_rules_parse() {
    let r = rules();
    assert_eq!(r.multiplier, 1.5);
    assert_eq!(r.strength_above, 0.9);
}

/// The issue's first test: the swing due in 13 ticks (an iron sword's 12.5, plus one), the
/// helper jumps so that the swing is charged on a falling tick, and strikes there: a crit, the
/// body off the ground, fallen, its last move down, and no later than the swing is charged plus
/// the jump's lead.
#[test]
fn the_helper_picks_the_falling_tick() {
    let w = flat();
    let p = play(&w, start(&w), 13, &guard());
    let (t, blow, body) = p.blow.expect("a blow is struck");
    assert_eq!(blow, Blow::Crit, "struck at {t}: {body:?}");
    assert_eq!(p.jumps.len(), 1, "one jump: {:?}", p.jumps);
    assert!(!body.on_ground);
    assert!(body.fall_distance > 0.0);
    assert!(body.vel[1] < 0.0);
    assert_eq!(t, 13, "struck the tick the swing is charged, not later");
}

/// A swing charged on the ground: a jump now, and the blow on the arc's first falling tick.
#[test]
fn a_charged_swing_on_the_ground_jumps_then_strikes_falling() {
    let w = flat();
    let p = play(&w, start(&w), 0, &guard());
    let (t, blow, _) = p.blow.expect("a blow is struck");
    assert_eq!(p.jumps, vec![0]);
    assert_eq!(blow, Blow::Crit);
    // A jump's moves rise for six ticks (the sixth by 0.003) and fall from the seventh.
    assert_eq!(t, 7);
}

/// The issue's second test: under a 2-high ceiling (stone at y 66 over the feet's cell and round
/// it) no jump is taken; the charged swing is a plain blow, "ceiling".
#[test]
fn it_refuses_under_a_2_high_ceiling() {
    let mut w = flat();
    for x in -2..=2 {
        for z in -2..=2 {
            set(&mut w, (x, 66, z), BlockKind::Stone);
        }
    }
    let p = play(&w, start(&w), 13, &guard());
    assert!(p.jumps.is_empty(), "no jump: {:?}", p.jumps);
    let (t, blow, _) = p.blow.expect("a blow is struck");
    assert_eq!(blow, Blow::Plain(Plain::Ceiling));
    assert_eq!(t, 13);
}

/// A 3-high space keeps 1.2 of the jump's 1.25: the crit is taken.
#[test]
fn a_3_high_ceiling_still_jumps() {
    let mut w = flat();
    for x in -2..=2 {
        for z in -2..=2 {
            set(&mut w, (x, 67, z), BlockKind::Stone);
        }
    }
    let p = play(&w, start(&w), 13, &guard());
    assert_eq!(p.blow.map(|b| b.1), Some(Blow::Crit));
}

/// A fall beside the feet (a shaft west of them, five deep): no jump.
#[test]
fn it_refuses_at_an_edge() {
    let mut w = flat();
    for y in 58..=63 {
        set(&mut w, (-1, y, 0), BlockKind::Air);
    }
    let p = play(&w, start(&w), 13, &guard());
    assert!(p.jumps.is_empty());
    assert_eq!(p.blow.map(|b| b.1), Some(Blow::Plain(Plain::Edge)));
}

/// A blow box (the dragon's head's) a block over the head: the jump would rise into it.
#[test]
fn it_refuses_to_rise_into_a_blow_box() {
    let w = flat();
    let blow = [[-1.0, 66.2, -1.0, 2.0, 68.0, 2.0]];
    let g = Guard {
        blow: &blow,
        ..guard()
    };
    let p = play(&w, start(&w), 13, &g);
    assert!(p.jumps.is_empty());
    assert_eq!(p.blow.map(|b| b.1), Some(Blow::Plain(Plain::BlowBox)));
}

/// At or under the danger line no jump is taken: a crit is never taken under danger health.
#[test]
fn under_danger_health_the_blow_is_plain() {
    let mut w = flat();
    w.player.health = Some(DANGER);
    let p = play(&w, start(&w), 13, &guard());
    assert!(p.jumps.is_empty());
    assert_eq!(p.blow.map(|b| b.1), Some(Blow::Plain(Plain::Danger)));
}

/// Sprinting: never a crit (`canCriticalAttack`: not sprinting), so no jump for one: the charged
/// swing is struck plain where it stands.
#[test]
fn sprinting_the_blow_is_plain() {
    let w = flat();
    let rules = rules();
    let body = Body {
        sprinting: true,
        ..start(&w)
    };
    let weapon = Weapon { item: None, due: 0 };
    let s = strike::when(&w, &body, &ZOMBIE, &weapon, &guard(), &rules);
    assert_eq!(s, Strike::Hit(Blow::Plain(Plain::Sprinting)));
}

/// An end crystal is no living entity: no blow on it is critical.
#[test]
fn a_crystal_is_struck_plain() {
    let w = flat();
    let rules = rules();
    let crystal = Target {
        living: false,
        ..ZOMBIE
    };
    let weapon = Weapon { item: None, due: 0 };
    let s = strike::when(&w, &start(&w), &crystal, &weapon, &guard(), &rules);
    assert_eq!(s, Strike::Hit(Blow::Plain(Plain::NotLiving)));
    assert_eq!(s.note().as_deref(), Some("strike plain: not living"));
}

/// A target out of every tick of the arc's reach: the charged swing waits on the ground, no jump.
#[test]
fn out_of_reach_it_waits() {
    let w = flat();
    let rules = rules();
    let far = Target {
        pos: [6.5, 64.0, 0.5],
        ..ZOMBIE
    };
    let weapon = Weapon { item: None, due: 0 };
    let s = strike::when(&w, &start(&w), &far, &weapon, &guard(), &rules);
    assert_eq!(s, Strike::Wait(strike::Hold::OutOfReach));
}

/// The ledger line of a crit.
#[test]
fn a_crit_notes_crit() {
    assert_eq!(
        Strike::Hit(Blow::Crit).note().as_deref(),
        Some("strike crit")
    );
    assert_eq!(Strike::Jump.note(), None);
}

/// The server model's crit is these rules' (sim::life's constants, config/crit.toml).
#[test]
fn the_models_crit_is_the_rules() {
    let r = rules();
    assert_eq!(f64::from(sim::life::CRIT_MULTIPLIER), r.multiplier);
    assert_eq!(sim::life::CRIT_STRENGTH, r.strength_above);
}

/// The dragon, part or id (probe 46206137280): never a jump and never a crit, even from a body
/// already falling with the swing charged; a charged swing is a plain blow, "dragon".
#[test]
fn it_never_fires_on_a_dragon_part_or_id() {
    let w = flat();
    let rules = rules();
    let falling = Body {
        pos: [0.5, 65.0, 0.5],
        vel: [0.0, -0.3, 0.0],
        on_ground: false,
        fall_distance: 0.4,
        ..Body::default()
    };
    for part in [false, true] {
        let dragon = Target::of(
            data::EntityKind::EnderDragon,
            part,
            [2.5, 64.0, 0.5],
            0.5,
            1.0,
        );
        assert!(dragon.dragon);
        assert_eq!(dragon.living, !part);
        for body in [start(&w), falling] {
            for due in 0..20 {
                let weapon = Weapon { item: None, due };
                let s = strike::when(&w, &body, &dragon, &weapon, &guard(), &rules);
                assert!(
                    matches!(s, Strike::Hit(Blow::Plain(Plain::Dragon)) | Strike::Wait(_)),
                    "part {part}, due {due}: {s:?}"
                );
            }
        }
    }
    let zombie = Target::of(data::EntityKind::Zombie, false, ZOMBIE.pos, 0.3, 1.95);
    assert!(zombie.living && !zombie.dragon);
    let crystal = Target::of(data::EntityKind::EndCrystal, false, ZOMBIE.pos, 1.0, 2.0);
    assert!(!crystal.living);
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

/// Every swing due from 0 to 19 ticks, from the ground: never a jump, never a crit; a charged
/// swing strikes plain for `why`.
fn never_jumps(w: &World, target: &Target, why: Plain) {
    let rules = rules();
    for due in 0..20 {
        let weapon = Weapon { item: None, due };
        let s = strike::when(w, &start(w), target, &weapon, &guard(), &rules);
        match s {
            Strike::Hit(Blow::Plain(p)) => assert_eq!(p, why, "due {due}"),
            Strike::Wait(_) => assert!(due > 0, "due {due}: {s:?}"),
            Strike::Jump | Strike::Hit(Blow::Crit) => panic!("due {due}: {s:?}"),
        }
    }
}

/// The director's safety rule: under the danger line, never a jump (the same as
/// `under_danger_health_the_blow_is_plain`, read over every charge).
#[test]
fn under_danger_never_a_jump() {
    let mut w = flat();
    w.player.health = Some(DANGER - 0.5);
    never_jumps(&w, &ZOMBIE, Plain::Danger);
}

/// Two foes in reach (the target and a skeleton beside it): never a jump.
#[test]
fn two_foes_in_reach_never_a_jump() {
    let mut w = flat();
    add(&mut w, 30, EntityKind::Zombie, ZOMBIE.pos);
    add(&mut w, 31, EntityKind::Skeleton, [0.5, 64.0, 2.5]);
    never_jumps(&w, &ZOMBIE, Plain::Crowd);
    // One foe alone in reach (a cow beside it is no foe): the jump is taken.
    let mut w = flat();
    add(&mut w, 30, EntityKind::Zombie, ZOMBIE.pos);
    add(&mut w, 32, EntityKind::Cow, [0.5, 64.0, 2.5]);
    let p = play(&w, start(&w), 13, &guard());
    assert_eq!(p.blow.map(|b| b.1), Some(Blow::Crit));
}

/// A creeper is never fought, so never jumped at.
#[test]
fn a_creeper_is_never_jumped_at() {
    let w = flat();
    let creeper = Target::of(EntityKind::Creeper, false, ZOMBIE.pos, 0.3, 1.7);
    never_jumps(&w, &creeper, Plain::NeverFight);
}

/// A foe measured to its middle (defend's melee gate) 2.5 off: its middle is in reach standing
/// (2.6) but not from the top of the jump (3.2), so the jump is not taken: the fight's own gate
/// would end the strike on the rise and walk to close in (CI 46208353755).
#[test]
fn a_jump_that_carries_the_foe_out_of_reach_is_not_taken() {
    let w = flat();
    let middle = Target {
        pos: [3.0, 64.9, 0.5],
        half_width: 0.0,
        height: 0.0,
        ..ZOMBIE
    };
    never_jumps(&w, &middle, Plain::LeavesReach);
}

/// The director's safety rule: a bridge one block wide over lava (the bridge stone at y 63 along
/// z 0, lava in every other cell from y 60 to 63 within 5), a wither skeleton in reach on it. An
/// airborne body takes a blow's knockback whole, so no jump: plain blows only, "strike plain:
/// edge".
#[test]
fn a_bridge_over_lava_is_struck_plain() {
    let mut w = flat();
    for x in -5..=5 {
        for z in -5..=5 {
            if z == 0 {
                continue;
            }
            for y in 60..=63 {
                set(&mut w, (x, y, z), BlockKind::Lava);
            }
        }
    }
    add(&mut w, 40, EntityKind::WitherSkeleton, [2.5, 64.0, 0.5]);
    let skeleton = Target::of(
        EntityKind::WitherSkeleton,
        false,
        [2.5, 64.0, 0.5],
        0.35,
        2.4,
    );
    never_jumps(&w, &skeleton, Plain::Edge);
    let rules = rules();
    let weapon = Weapon { item: None, due: 0 };
    let s = strike::when(&w, &start(&w), &skeleton, &weapon, &guard(), &rules);
    assert_eq!(s.note().as_deref(), Some("strike plain: edge"));
}

/// Lava 3 off on open ground (within the knockback's reach, no fall beside the feet): no jump.
#[test]
fn lava_within_a_knock_refuses_the_jump() {
    let mut w = flat();
    set(&mut w, (3, 63, 0), BlockKind::Lava);
    never_jumps(&w, &ZOMBIE, Plain::Edge);
}

/// The director's rule: a melee foe whose swing comes every `foe_attack_every` ticks (20, the
/// jar's MeleeAttackGoal) is jumped at only right after its swing, so its next blow lands after
/// the body does; with no swing seen, the first blow is plain on the ground.
#[test]
fn the_bot_jumps_only_right_after_the_foes_swing() {
    let w = flat();
    let rules = rules();
    let every = rules.foe_attack_every;
    let weapon = Weapon { item: None, due: 0 };
    let mut jumped_at = Vec::new();
    for since in 0..every {
        let g = Guard {
            foe_next: FoeNext::Due(every - since),
            ..guard()
        };
        match strike::when(&w, &start(&w), &ZOMBIE, &weapon, &g, &rules) {
            Strike::Jump => jumped_at.push(since),
            Strike::Hit(Blow::Plain(Plain::FoeDue)) => {}
            s => panic!("{since} ticks after its swing: {s:?}"),
        }
    }
    // A jump from flat ground lands on its 12th move: the blow 20 after the swing is due after
    // that only within 7 ticks of the swing.
    assert_eq!(jumped_at, (0..8).collect::<Vec<_>>());
    let g = Guard {
        foe_next: FoeNext::Unknown,
        ..guard()
    };
    let s = strike::when(&w, &start(&w), &ZOMBIE, &weapon, &g, &rules);
    assert_eq!(s, Strike::Hit(Blow::Plain(Plain::FoeDue)));
    assert_eq!(s.note().as_deref(), Some("strike plain: foe's attack due"));
}

/// A creeper within `never_jump_within` (8, the never-fight retreat's flee radius) cancels any
/// crit and its wait at once: no jump from the ground, no wait in the air for the fall
/// ("strike plain: creeper near"); one at 9 does not (race 46214395151, rs-l02-b03).
#[test]
fn a_creeper_near_cancels_the_crit_and_its_wait() {
    let mut w = flat();
    add(&mut w, 50, EntityKind::Creeper, [-6.5, 64.0, 0.5]);
    never_jumps(&w, &ZOMBIE, Plain::CreeperNear);
    let rules = rules();
    let rising = Body {
        pos: [0.5, 64.42, 0.5],
        vel: [0.0, 0.3332, 0.0],
        on_ground: false,
        ..Body::default()
    };
    let weapon = Weapon { item: None, due: 0 };
    let s = strike::when(&w, &rising, &ZOMBIE, &weapon, &guard(), &rules);
    assert_eq!(s, Strike::Hit(Blow::Plain(Plain::CreeperNear)));
    assert_eq!(s.note().as_deref(), Some("strike plain: creeper near"));
    let mut far = flat();
    add(&mut far, 50, EntityKind::Creeper, [-8.5, 64.0, 0.5]);
    let p = play(&far, start(&far), 13, &guard());
    assert_eq!(p.blow.map(|b| b.1), Some(Blow::Crit));
}
