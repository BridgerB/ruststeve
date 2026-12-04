//! Issue 81 (brain/ruststeve/design/death-recovery.md): the judgement of a death's recovery on
//! hand-built deaths (refused in lava, taken after a zombie at night now gone, and each other
//! refusal), and the trip on the server model: the walk back, the drops seen there walked onto,
//! the end noted with what came back; a pack at the place holds it.

use std::collections::BTreeMap;
use std::sync::Arc;

use data::{EntityKind, ItemKind};
use plan::recover::{Judgement, Now, Refusal, judge, rules};
use plan::{Aim, Plan, Task};
use protocol::decode;
use sim::{Config, In, Sim, flat_world};
use world::{Act, DiedAt, Effect, Event, World};

const OVERWORLD: &str = "minecraft:overworld";

fn worth() -> plan::structures::Rules {
    plan::structures::rules().unwrap()
}

fn died(key: &str, by: Option<&str>, pos: [f64; 3], held: &[(ItemKind, i32)]) -> DiedAt {
    DiedAt {
        pos,
        dimension: OVERWORLD.to_owned(),
        tick: 1_000,
        server_tick: 1_000,
        held: held.to_vec(),
        key: Some(key.to_owned()),
        by: by.map(str::to_owned),
        // Under the open sky by day, unless a test says otherwise.
        open_sky: true,
        day_time: Some(6_000),
    }
}

/// Respawned 60 blocks off, 200 ticks after the death, holding nothing.
fn now() -> Now {
    Now {
        dimension: OVERWORLD.to_owned(),
        feet: [60.5, 64.0, 0.5],
        server_tick: 1_200,
        held: BTreeMap::new(),
        reached: Some(world::stage::Stage::StonePickaxe),
        min_y: Some(-64),
        pack: Vec::new(),
        lava_near: false,
        sculk_near: false,
        armour: 0,
        night: false,
    }
}

/// A geared run's pack: its iron, a stone pickaxe, logs and food.
const KIT: [(ItemKind, i32); 5] = [
    (ItemKind::IronIngot, 6),
    (ItemKind::StonePickaxe, 1),
    (ItemKind::OakLog, 4),
    (ItemKind::Bread, 3),
    (ItemKind::Cobblestone, 20),
];

#[test]
fn the_rules_read_and_every_row_names_a_known_item_and_stage() {
    let r = rules().unwrap();
    assert_eq!(r.window.lifetime, 6_000, "ItemEntity.LIFETIME");
    for row in &r.worth {
        let known = match row.item.strip_prefix('#') {
            Some(tag) => data::generated::tags::item_tag(tag).is_some(),
            None => ItemKind::from_name(&row.item).is_some(),
        };
        assert!(known, "{}", row.item);
        assert!(
            world::stage::Stage::from_name(&row.until).is_some(),
            "{}",
            row.until
        );
    }
    for row in &r.counts_as {
        assert!(ItemKind::from_name(&row.item).is_some(), "{}", row.item);
    }
    for (name, _) in r
        .danger
        .refuse_killers
        .iter()
        .chain(&r.danger.refuse_guarded)
    {
        assert!(EntityKind::from_name(name).is_some(), "{name}");
    }
}

#[test]
fn a_death_in_lava_is_refused() {
    let r = rules().unwrap();
    let d = died("death.attack.lava", None, [10.5, 12.0, 0.5], &KIT);
    match judge(&r, &worth(), &d, &now()) {
        Judgement::Refuse(Refusal::Gone(why)) => assert!(why.contains("lava"), "{why}"),
        other => panic!("{other:?}"),
    }
    // An onFire death beside lava memory holds is refused too: the same way in.
    let d = died("death.attack.onFire", None, [10.5, 12.0, 0.5], &KIT);
    let mut n = now();
    n.lava_near = true;
    assert_eq!(
        judge(&r, &worth(), &d, &n),
        Judgement::Refuse(Refusal::Lava)
    );
    // The deep dark: sculk memory holds at the place.
    let d = died("death.attack.mob", Some("zombie"), [10.5, -40.0, 0.5], &KIT);
    let mut n = now();
    n.sculk_near = true;
    assert_eq!(
        judge(&r, &worth(), &d, &n),
        Judgement::Refuse(Refusal::Sculk)
    );
    let d = died("death.attack.onFire", None, [10.5, 12.0, 0.5], &KIT);
    let mut n = now();
    n.lava_near = true;
    assert_eq!(
        judge(&r, &worth(), &d, &n),
        Judgement::Refuse(Refusal::Lava)
    );
}

#[test]
fn a_zombie_at_night_now_gone_is_taken() {
    let r = rules().unwrap();
    // Killed at night under the open sky; the night is over now and the zombie gone.
    let mut d = died("death.attack.mob", Some("zombie"), [10.5, 64.0, 0.5], &KIT);
    d.day_time = Some(18_000);
    match judge(&r, &worth(), &d, &now()) {
        Judgement::Go {
            value,
            cost,
            left,
            parts,
            guard: None,
        } => {
            // 50 blocks at 22 ticks a block.
            assert!((cost - 1_100.0).abs() < 1e-6, "{cost}");
            assert_eq!(left, 5_800);
            assert!(value > cost * 2.4, "{value} {parts:?}");
            let names: Vec<&str> = parts.iter().map(|(n, _)| n.as_str()).collect();
            for want in ["iron_ingot", "food"] {
                assert!(names.contains(&want), "{want} in {names:?}");
            }
            // Wood and stone are remade on the way: worth nothing.
            for not in ["stone_pickaxe", "#logs", "cobblestone"] {
                assert!(!names.contains(&not), "{not} in {names:?}");
            }
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_void_another_dimension_and_fire_are_refused() {
    let r = rules().unwrap();
    let d = died("death.attack.outOfWorld", None, [10.5, -70.0, 0.5], &KIT);
    assert!(matches!(
        judge(&r, &worth(), &d, &now()),
        Judgement::Refuse(Refusal::Gone(_))
    ));
    // A fall below the floor with another key is the void as well.
    let d = died(
        "death.fell.accident.generic",
        None,
        [10.5, -80.0, 0.5],
        &KIT,
    );
    assert_eq!(
        judge(&r, &worth(), &d, &now()),
        Judgement::Refuse(Refusal::Void)
    );
    let mut d = died("death.attack.mob", Some("hoglin"), [10.5, 64.0, 0.5], &KIT);
    d.dimension = "minecraft:the_nether".to_owned();
    assert!(matches!(
        judge(&r, &worth(), &d, &now()),
        Judgement::Refuse(Refusal::Elsewhere(_))
    ));
    let d = died("death.attack.drown", None, [10.5, 13.0, 0.5], &KIT);
    assert!(matches!(
        judge(&r, &worth(), &d, &now()),
        Judgement::Refuse(Refusal::Gone(_))
    ));
    // A warden's place is never gone back to.
    let d = died(
        "death.attack.sonic_boom",
        Some("warden"),
        [10.5, -40.0, 0.5],
        &KIT,
    );
    assert!(matches!(
        judge(&r, &worth(), &d, &now()),
        Judgement::Refuse(Refusal::Killer(_))
    ));
    let d = died("death.attack.inFire", None, [10.5, 64.0, 0.5], &KIT);
    assert!(matches!(
        judge(&r, &worth(), &d, &now()),
        Judgement::Refuse(Refusal::Gone(_))
    ));
}

#[test]
fn junk_a_far_walk_and_a_closing_window_are_refused() {
    let r = rules().unwrap();
    // Dirt is worth nothing to a stage ahead.
    let d = died(
        "death.attack.mob",
        Some("zombie"),
        [10.5, 64.0, 0.5],
        &[(ItemKind::Dirt, 64)],
    );
    assert_eq!(
        judge(&r, &worth(), &d, &now()),
        Judgement::Refuse(Refusal::Nothing)
    );
    // Logs and a stone pickaxe are worth nothing; two iron ingots (2,760 ticks) are not worth
    // a walk of 200 blocks (2,400 ticks) times the risk 2.4.
    let d = died(
        "death.attack.mob",
        Some("zombie"),
        [10.5, 64.0, 0.5],
        &[(ItemKind::OakLog, 20), (ItemKind::StonePickaxe, 2)],
    );
    assert_eq!(
        judge(&r, &worth(), &d, &now()),
        Judgement::Refuse(Refusal::Nothing)
    );
    let d = died(
        "death.attack.mob",
        Some("zombie"),
        [260.5, 64.0, 0.5],
        &[(ItemKind::IronIngot, 2)],
    );
    assert!(matches!(
        judge(&r, &worth(), &d, &now()),
        Judgement::Refuse(Refusal::NotWorth { .. })
    ));
    // 5,500 ticks after the death, a 600-tick walk and its margin are past the window.
    let d = died("death.attack.mob", Some("zombie"), [10.5, 64.0, 0.5], &KIT);
    let mut n = now();
    n.server_tick = 6_500;
    assert!(matches!(
        judge(&r, &worth(), &d, &n),
        Judgement::Refuse(Refusal::Window { left: 500, .. })
    ));
    // What is held again is not worth walking for: the iron, held, counts for nothing.
    let d = died(
        "death.attack.mob",
        Some("zombie"),
        [10.5, 64.0, 0.5],
        &[(ItemKind::IronIngot, 6)],
    );
    let mut n = now();
    n.held.insert(ItemKind::IronIngot, 40);
    assert_eq!(
        judge(&r, &worth(), &d, &n),
        Judgement::Refuse(Refusal::Nothing)
    );
}

const CONFIG: Config = Config {
    view_distance: 2,
    simulation_distance: 2,
    peaceful: true,
};

/// The bot, the model and the planner, joined (plan/tests/stash_planner.rs's pair).
struct Pair {
    w: World,
    sim: Sim,
    tick: u64,
}

impl Pair {
    fn new(items: &[((ItemKind, i32), [f64; 3])], mobs: &[(EntityKind, [f64; 3])]) -> Self {
        let mut sim = Sim::new(CONFIG, flat_world(3, 63).unwrap()).seeded(7);
        for (stack, pos) in items {
            sim.place_item(*stack, *pos);
        }
        for (kind, pos) in mobs {
            sim.summon(*kind, *pos);
        }
        let mut p = Self {
            w: World::new(),
            sim,
            tick: 0,
        };
        let protocol = i32::try_from(data::VERSION.protocol).unwrap();
        let mut first = Vec::new();
        for c in protocol::session::opening(protocol, "model", 0, "rs-recover") {
            first.extend(p.sim.step(&In::Packet(c)).unwrap());
        }
        p.deliver(first);
        for _ in 0..40 {
            p.step(Vec::new());
        }
        assert!(p.w.body.is_some(), "joined and placed");
        p
    }

    fn deliver(&mut self, mut to_bot: Vec<sim::Wire>) {
        for _ in 0..64 {
            if to_bot.is_empty() {
                return;
            }
            let mut to_model = Vec::new();
            for wire in to_bot.drain(..) {
                if let Ok(p) = decode(wire.state, wire.id, &wire.body) {
                    to_model.extend(self.w.step(&Event::Packet(p)));
                }
            }
            for e in to_model {
                if let Effect::Send(c) = e {
                    to_bot.extend(self.sim.step(&In::Packet(c)).unwrap());
                }
            }
        }
    }

    fn step(&mut self, acts: Vec<Act>) {
        self.step_with(physics::Controls::default(), acts);
    }

    /// One tick with the planner's controls applied to the body.
    fn step_with(&mut self, controls: physics::Controls, acts: Vec<Act>) {
        self.w.step(&Event::Controls(controls));
        let mut to_bot = self.sim.step(&In::Tick).unwrap();
        for a in acts {
            for e in self.w.step(&Event::Act(a)) {
                if let Effect::Send(c) = e {
                    to_bot.extend(self.sim.step(&In::Packet(c)).unwrap());
                }
            }
        }
        for e in self.w.step(&Event::Tick {
            now_ms: self.tick * 50,
            seed: self.tick | 1,
        }) {
            if let Effect::Send(c) = e {
                to_bot.extend(self.sim.step(&In::Packet(c)).unwrap());
            }
        }
        self.deliver(to_bot);
        self.tick += 1;
    }
}

fn planner() -> Plan {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let goals: plan::make::Goals = toml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let table = plan::make::Table::new(&goals).unwrap();
    Plan::with_table(Aim::Race, Arc::new(table))
}

fn ledger(plan: &Plan) -> String {
    plan.events
        .iter()
        .map(|e| format!("{}: {} ({})", e.tick, e.what, e.why))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Runs the recovery gate's tasks, one after another, until it gives none (each stepped by the
/// planner, its acts sent to the model). The task names begun.
fn run(p: &mut Pair, plan: &mut Plan, ticks: u32) -> Vec<&'static str> {
    let mut begun = Vec::new();
    for _ in 0..ticks {
        if matches!(plan.task, Task::Idle) {
            match plan.recover_gate(&p.w, Task::Idle, p.tick) {
                (t, true) => {
                    begun.push(t.name());
                    plan.task = t;
                }
                (_, false) if plan.recover.trip.is_none() => return begun,
                (_, false) => {}
            }
        }
        let c = plan.step(&p.w);
        let acts = plan.take_acts();
        p.step_with(c, acts);
    }
    begun
}

/// The death 12 blocks east, where the model lays its drops: a stone pickaxe, iron and logs.
fn death_east(p: &Pair) -> DiedAt {
    DiedAt {
        pos: [12.5, 64.0, 0.5],
        dimension: OVERWORLD.to_owned(),
        tick: p.w.ticks,
        server_tick: p.w.session.server_ticks,
        held: vec![
            (ItemKind::StonePickaxe, 1),
            (ItemKind::IronIngot, 5),
            (ItemKind::OakLog, 3),
        ],
        key: Some("death.attack.mob".to_owned()),
        by: Some("zombie".to_owned()),
        open_sky: true,
        day_time: None,
    }
}

const DROPS: [((ItemKind, i32), [f64; 3]); 3] = [
    ((ItemKind::StonePickaxe, 1), [12.5, 64.0, 0.5]),
    ((ItemKind::IronIngot, 5), [14.0, 64.0, 2.0]),
    ((ItemKind::OakLog, 3), [11.0, 64.0, -2.0]),
];

#[test]
fn after_a_respawn_the_bot_walks_back_and_picks_its_drops_up() {
    let mut p = Pair::new(&DROPS, &[]);
    let mut plan = planner();
    p.w.died_at = Some(death_east(&p));
    let begun = run(&mut p, &mut plan, 3_000);
    let log = ledger(&plan);
    assert!(log.contains("recovery taken: back to (12, 64, 0)"), "{log}");
    assert!(begun.contains(&"explore"), "{begun:?}\n{log}");
    assert!(log.contains("recovery drop:"), "{log}");
    assert!(log.contains("recovery over: 9 of 9 items back"), "{log}");
    assert!(plan.recover.trip.is_none());
    assert_eq!(
        (
            plan.recover.deaths,
            plan.recover.taken,
            plan.recover.recovered
        ),
        (1, 1, 1)
    );
    assert_eq!(plan.recover.items_back, 9);
    assert_eq!(plan::craft::count(&p.w, ItemKind::IronIngot), 5);
    assert_eq!(plan::craft::count(&p.w, ItemKind::StonePickaxe), 1);
    // Each death is judged once.
    assert!(!matches!(
        plan.recover_gate(&p.w, Task::Idle, p.tick),
        (_, true)
    ));
    assert_eq!(plan.recover.deaths, 1);
}

#[test]
fn a_pack_at_the_place_holds_the_trip_and_the_window_ends_it() {
    let zombies = [
        (EntityKind::Zombie, [20.5, 64.0, 6.5]),
        (EntityKind::Zombie, [21.5, 64.0, 6.5]),
        (EntityKind::Zombie, [20.5, 64.0, 8.5]),
    ];
    let mut p = Pair::new(&DROPS, &zombies);
    let mut plan = planner();
    p.w.died_at = Some(death_east(&p));
    let (t, recovering) = plan.recover_gate(&p.w, Task::Idle, p.tick);
    let log = ledger(&plan);
    assert!(log.contains("recovery taken"), "{log}");
    assert!(!recovering, "{t:?}\n{log}");
    assert!(log.contains("recovery waits"), "{log}");
    assert!(
        log.contains("3 hostile mobs seen at the death's place"),
        "{log}"
    );
    // The window: past 6,000 server ticks the trip is over, noted.
    p.w.session.server_ticks += 6_000;
    let _ = plan.recover_gate(&p.w, Task::Idle, p.tick);
    let log = ledger(&plan);
    assert!(log.contains("recovery over: 0 of 9 items back"), "{log}");
    assert!(log.contains("the drops' window closed"), "{log}");
    assert!(plan.recover.trip.is_none());
}

#[test]
fn the_killers_kind_seen_at_the_place_holds_the_trip() {
    let mut p = Pair::new(&DROPS, &[(EntityKind::Zombie, [20.5, 64.0, 6.5])]);
    let mut plan = planner();
    p.w.died_at = Some(death_east(&p));
    assert_eq!(
        plan::recover::killer_kind(p.w.died_at.as_ref().unwrap()),
        Some(EntityKind::Zombie)
    );
    let (_, recovering) = plan.recover_gate(&p.w, Task::Idle, p.tick);
    let log = ledger(&plan);
    assert!(!recovering, "{log}");
    assert!(
        log.contains("the killer's kind (Zombie) seen at the death's place"),
        "{log}"
    );
}

/// The guarded trip: a death in a cave (no open sky) or deep is taken, guarded; a hostile
/// killer under the open sky at night, while it is night still, is refused unless the bot is
/// better armed now.
#[test]
fn a_death_in_a_cave_is_a_guarded_trip_and_the_night_is_refused() {
    let r = rules().unwrap();
    // A zombie in a cave (no open sky), at y 50: taken, guarded.
    let mut d = died("death.attack.mob", Some("zombie"), [10.5, 50.0, 0.5], &KIT);
    d.open_sky = false;
    match judge(&r, &worth(), &d, &now()) {
        Judgement::Go { guard: Some(g), .. } => assert!(g.contains("no open sky"), "{g}"),
        other => panic!("{other:?}"),
    }
    // A skeleton there: a shooter outranges the guard, refused.
    d.by = Some("skeleton".to_owned());
    match judge(&r, &worth(), &d, &now()) {
        Judgement::Refuse(Refusal::Killer(why)) => {
            assert!(why.contains("shoots from beyond the guard"), "{why}");
        }
        other => panic!("{other:?}"),
    }
    // The same skeleton under the open sky by day: taken, unguarded.
    d.open_sky = true;
    d.pos = [10.5, 64.0, 0.5];
    assert!(matches!(
        judge(&r, &worth(), &d, &now()),
        Judgement::Go { guard: None, .. }
    ));
    // A zombie at night under the open sky, and it is night still: refused.
    let mut d = died("death.attack.mob", Some("zombie"), [10.5, 64.0, 0.5], &KIT);
    d.day_time = Some(18_000);
    let mut n = now();
    n.night = true;
    match judge(&r, &worth(), &d, &n) {
        Judgement::Refuse(Refusal::Dark(why)) => assert!(why.contains("night still"), "{why}"),
        other => panic!("{other:?}"),
    }
    // Better armed now: two pieces against none at the death.
    n.armour = 2;
    assert!(matches!(
        judge(&r, &worth(), &d, &n),
        Judgement::Go { guard: None, .. }
    ));
    // A fall deep under sea level: taken, guarded.
    let d = died("death.fell.accident.generic", None, [10.5, 20.0, 0.5], &KIT);
    match judge(&r, &worth(), &d, &now()) {
        Judgement::Go { guard: Some(g), .. } => assert!(g.contains("deep"), "{g}"),
        other => panic!("{other:?}"),
    }
    // The same fall under the open sky at y 60 is taken unguarded.
    let d = died("death.fell.accident.generic", None, [10.5, 60.0, 0.5], &KIT);
    assert!(matches!(
        judge(&r, &worth(), &d, &now()),
        Judgement::Go { guard: None, .. }
    ));
}

/// A guarded trip ends at the first hit by an entity since it began; any trip ends at the
/// health reserve. Both are noted.
#[test]
fn a_guarded_trip_ends_at_its_first_hit_and_any_trip_at_the_reserve() {
    let mut p = Pair::new(&DROPS, &[]);
    let mut plan = planner();
    let mut d = death_east(&p);
    d.open_sky = false;
    d.by = Some("zombie".to_owned());
    p.w.died_at = Some(d);
    p.w.player.health = Some(20.0);
    let (_, recovering) = plan.recover_gate(&p.w, Task::Idle, p.tick);
    let log = ledger(&plan);
    assert!(recovering, "{log}");
    assert!(log.contains("recovery taken, guarded"), "{log}");
    // A hit from before the trip does not count; one after it ends the trip.
    p.w.hits.push(world::Hit {
        at_tick: p.w.session.server_ticks + 1,
        damage_type: "arrow".to_owned(),
        cause: Some(EntityKind::Skeleton),
        direct: Some(EntityKind::Arrow),
    });
    let (_, recovering) = plan.recover_gate(&p.w, Task::Idle, p.tick + 1);
    let log = ledger(&plan);
    assert!(!recovering, "{log}");
    assert!(
        log.contains("hit by a Skeleton (arrow) on a guarded trip"),
        "{log}"
    );
    assert!(plan.recover.trip.is_none());

    // An unguarded trip: a hit does not end it, health at the reserve does.
    let mut p = Pair::new(&DROPS, &[]);
    let mut plan = planner();
    p.w.died_at = Some(death_east(&p));
    p.w.player.health = Some(20.0);
    p.w.hits.push(world::Hit {
        at_tick: p.w.session.server_ticks + 1,
        damage_type: "mob_attack".to_owned(),
        cause: Some(EntityKind::Zombie),
        direct: Some(EntityKind::Zombie),
    });
    let (_, recovering) = plan.recover_gate(&p.w, Task::Idle, p.tick);
    assert!(recovering, "{}", ledger(&plan));
    p.w.player.health = Some(12.0);
    let (_, recovering) = plan.recover_gate(&p.w, Task::Idle, p.tick + 1);
    let log = ledger(&plan);
    assert!(!recovering, "{log}");
    assert!(log.contains("at or under the trip's reserve 12"), "{log}");
}

/// A recovery walk cut by an always-row (a defence's retreat) is not a strike: noted, and the
/// walk is begun again after it.
#[test]
fn a_walk_cut_by_a_defence_is_not_a_strike() {
    let mut p = Pair::new(&DROPS, &[]);
    let mut plan = planner();
    p.w.died_at = Some(death_east(&p));
    let (t, recovering) = plan.recover_gate(&p.w, Task::Idle, p.tick);
    assert!(recovering, "{}", ledger(&plan));
    assert_eq!(t.name(), "explore");
    assert!(plan.recover.trip.as_ref().is_some_and(|t| t.walked));
    // Another task cut is not the walk: nothing changes.
    plan.recover_cut("craft", p.tick);
    assert!(plan.recover.trip.as_ref().is_some_and(|t| t.walked));
    plan.recover_cut("explore", p.tick);
    let log = ledger(&plan);
    assert!(log.contains("recovery walk cut"), "{log}");
    let trip = plan.recover.trip.as_ref().unwrap();
    assert!(!trip.walked);
    assert_eq!(trip.strikes, 0);
}

/// The held path back: a guarded trip over with no pickaxe held and the feet under its start
/// walks back to the start, noted; with a pickaxe held, or unguarded, it does not.
#[test]
fn a_guarded_trip_over_with_no_pickaxe_walks_back_to_its_start() {
    let begin = |pickaxe: bool, guarded: bool| {
        let mut p = Pair::new(&DROPS, &[]);
        let mut plan = planner();
        let mut d = death_east(&p);
        d.open_sky = !guarded;
        p.w.died_at = Some(d);
        if pickaxe {
            p.w.inventory.slots.insert(36, (ItemKind::WoodenPickaxe, 1));
        }
        let (_, recovering) = plan.recover_gate(&p.w, Task::Idle, p.tick);
        assert!(recovering, "{}", ledger(&plan));
        // The trip began 6 blocks over where the feet are now (it walked down into a cave).
        if let Some(t) = plan.recover.trip.as_mut() {
            t.start = Some([-4.5, 70.0, 0.5]);
        }
        // The window closes: the trip is over.
        p.w.session.server_ticks += 6_000;
        let _ = plan.recover_gate(&p.w, Task::Idle, p.tick);
        (p, plan)
    };
    let (p, mut plan) = begin(false, true);
    let log = ledger(&plan);
    assert!(log.contains("the drops' window closed"), "{log}");
    assert!(
        log.contains("recovery way back begun: to (-5, 70, 0)"),
        "{log}"
    );
    assert!(
        log.contains("no pickaxe held, 6 blocks under the trip's start"),
        "{log}"
    );
    assert!(plan.recover.back.is_some());
    // Its next step: a walk there, or over (noted) when none is found.
    let _ = plan.recover_gate(&p.w, Task::Idle, p.tick + 1);
    let log = ledger(&plan);
    assert!(
        log.contains("recovery way back: to (-5, 70, 0)") || log.contains("recovery way back over"),
        "{log}"
    );
    // A pickaxe held, or an unguarded trip: no way back.
    for (pickaxe, guarded) in [(true, true), (false, false)] {
        let (_, plan) = begin(pickaxe, guarded);
        assert!(plan.recover.back.is_none(), "{}", ledger(&plan));
    }
}

/// A death is judged once the respawn's health has come, not at the dead body's 0.
#[test]
fn a_death_is_judged_once_health_is_back() {
    let mut p = Pair::new(&DROPS, &[]);
    let mut plan = planner();
    p.w.died_at = Some(death_east(&p));
    p.w.player.health = Some(0.0);
    let (_, recovering) = plan.recover_gate(&p.w, Task::Idle, p.tick);
    assert!(!recovering);
    assert_eq!(plan.recover.deaths, 0, "{}", ledger(&plan));
    p.w.player.health = Some(20.0);
    let (_, recovering) = plan.recover_gate(&p.w, Task::Idle, p.tick + 1);
    assert!(recovering, "{}", ledger(&plan));
    assert_eq!(plan.recover.deaths, 1);
}

/// Approach 11: a death by an entity in the overworld holds its place as a danger (no mining
/// target within `[danger] death_radius` for `death_hold` ticks); a drowning holds nothing.
#[test]
fn a_death_by_a_mob_holds_its_place_as_a_danger() {
    let r = rules().unwrap();
    let (hold, radius) = (r.danger.death_hold.unwrap(), r.danger.death_radius.unwrap());
    let mut p = Pair::new(&DROPS, &[]);
    let mut plan = planner();
    p.w.died_at = Some(death_east(&p));
    let _ = plan.recover_gate(&p.w, Task::Idle, p.tick);
    let log = ledger(&plan);
    assert!(log.contains("death's place held at (12, 64, 0)"), "{log}");
    assert_eq!(plan.recover.held_places, 1);
    assert!(
        plan.dangers
            .iter()
            .any(|(c, until, r)| *c == (12, 64, 0) && *until == p.tick + hold && *r == radius),
        "{:?}",
        plan.dangers
    );
    // A drowning: no entity, nothing held.
    let mut p = Pair::new(&DROPS, &[]);
    let mut plan = planner();
    let mut d = death_east(&p);
    d.key = Some("death.attack.drown".to_owned());
    d.by = None;
    p.w.died_at = Some(d);
    let _ = plan.recover_gate(&p.w, Task::Idle, p.tick);
    assert_eq!(plan.recover.held_places, 0, "{}", ledger(&plan));
    assert!(plan.dangers.is_empty());
}
