//! The pickaxe cache (issue 81, approach 8, plan::cache) on the server model: a second chest put
//! down with a spare pickaxe, and the pickaxe fetched back after a death with none held.

use std::sync::Arc;

use data::ItemKind;
use plan::{Aim, Plan, Task};
use protocol::decode;
use sim::{Config, In, Sim, flat_world};
use world::{Act, DiedAt, Effect, Event, World};

const CONFIG: Config = Config {
    view_distance: 2,
    simulation_distance: 2,
    peaceful: true,
};

struct Pair {
    w: World,
    sim: Sim,
    tick: u64,
}

impl Pair {
    fn new(give: &[(ItemKind, i32)]) -> Self {
        let mut sim = Sim::new(CONFIG, flat_world(3, 63).unwrap()).seeded(13);
        for g in give {
            assert_eq!(sim.survival.give(*g), 0);
        }
        let mut p = Self {
            w: World::new(),
            sim,
            tick: 0,
        };
        let protocol = i32::try_from(data::VERSION.protocol).unwrap();
        let mut first = Vec::new();
        for c in protocol::session::opening(protocol, "model", 0, "rs-cache") {
            first.extend(p.sim.step(&In::Packet(c)).unwrap());
        }
        p.deliver(first);
        for _ in 0..40 {
            p.step_with(physics::Controls::default(), Vec::new());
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

/// The cache gate's tasks run one after another until it gives none; the names begun.
fn run(p: &mut Pair, plan: &mut Plan, ticks: u32) -> Vec<&'static str> {
    let mut begun = Vec::new();
    for _ in 0..ticks {
        if matches!(plan.task, Task::Idle) {
            let t = plan.cache_gate(&p.w, Task::Idle, p.tick);
            if matches!(t, Task::Idle) && plan.recover.cache.placing.is_none() {
                return begun;
            }
            begun.push(t.name());
            plan.task = t;
        }
        let c = plan.step(&p.w);
        let acts = plan.take_acts();
        p.step_with(c, acts);
    }
    begun
}

fn count(p: &Pair, k: ItemKind) -> i32 {
    plan::craft::count(&p.w, k)
}

#[test]
fn a_spare_pickaxe_is_put_down_in_a_second_chest_and_fetched_after_a_death() {
    let mut p = Pair::new(&[
        (ItemKind::Chest, 2),
        (ItemKind::StonePickaxe, 2),
        (ItemKind::Cobblestone, 10),
    ]);
    let mut plan = planner();
    let begun = run(&mut p, &mut plan, 2_000);
    let log = ledger(&plan);
    assert_eq!(begun, vec!["place", "stash"], "{log}");
    assert!(log.contains("cache chest put down"), "{log}");
    assert!(log.contains("cache chest at"), "{log}");
    assert!(log.contains("cache stocked at"), "{log}");
    let at = plan.recover.cache.at.expect("the cache is known");
    assert!(plan.recover.cache.stocked);
    assert_eq!(count(&p, ItemKind::StonePickaxe), 1, "{log}");
    assert_eq!(count(&p, ItemKind::Chest), 1, "the home chest kept: {log}");
    let shown =
        p.w.memory
            .chest(plan::stronghold::OVERWORLD, at)
            .and_then(|s| s.contents.clone())
            .unwrap_or_default();
    assert_eq!(shown.get(&ItemKind::StonePickaxe), Some(&1), "{log}");
    // Stocked once: nothing more is begun while a pickaxe is held.
    assert!(run(&mut p, &mut plan, 50).is_empty(), "{}", ledger(&plan));

    // The death: the held pickaxe is gone (on the model and in the bot's own inventory).
    let slot =
        p.w.inventory
            .slots
            .iter()
            .find(|(_, (k, _))| *k == ItemKind::StonePickaxe)
            .map(|(s, _)| *s)
            .unwrap();
    p.w.inventory.slots.remove(&slot);
    if let Some(s) = p.sim.survival.slots.get_mut(usize::try_from(slot).unwrap()) {
        *s = None;
    }
    assert!(!plan::holds_pickaxe(&p.w));
    p.w.died_at = Some(DiedAt {
        pos: [30.5, 20.0, 0.5],
        dimension: plan::stronghold::OVERWORLD.to_owned(),
        tick: p.w.ticks,
        server_tick: p.w.session.server_ticks,
        held: vec![(ItemKind::Cobblestone, 10)],
        key: Some("death.attack.mob".to_owned()),
        by: Some("zombie".to_owned()),
        open_sky: false,
        day_time: None,
    });
    let begun = run(&mut p, &mut plan, 2_000);
    let log = ledger(&plan);
    assert_eq!(begun, vec!["fetch"], "{log}");
    assert!(log.contains("cache fetch at"), "{log}");
    assert_eq!(count(&p, ItemKind::StonePickaxe), 1, "{log}");
    assert_eq!(plan.recover.cache.fetches, 1);
    // Once a death.
    assert!(run(&mut p, &mut plan, 50).is_empty(), "{}", ledger(&plan));
}

#[test]
fn one_pickaxe_or_no_second_chest_puts_nothing_down() {
    let mut p = Pair::new(&[(ItemKind::Chest, 2), (ItemKind::StonePickaxe, 1)]);
    let mut plan = planner();
    assert!(run(&mut p, &mut plan, 50).is_empty(), "{}", ledger(&plan));
    let mut p = Pair::new(&[(ItemKind::Chest, 1), (ItemKind::StonePickaxe, 2)]);
    let mut plan = planner();
    // One chest, no table at hand: the home chest is never the cache, and no table is put down.
    assert!(run(&mut p, &mut plan, 50).is_empty(), "{}", ledger(&plan));
    assert!(plan.recover.cache.at.is_none());
}

#[test]
fn a_trip_to_an_enclosed_place_with_a_pickaxe_digs_toward_it() {
    let mut p = Pair::new(&[(ItemKind::StonePickaxe, 1), (ItemKind::Cobblestone, 10)]);
    let mut plan = planner();
    // The place 10 blocks east, 4 down in the ground: no walk reaches it.
    p.w.died_at = Some(DiedAt {
        pos: [10.5, 60.0, 0.5],
        dimension: plan::stronghold::OVERWORLD.to_owned(),
        tick: p.w.ticks,
        server_tick: p.w.session.server_ticks,
        held: vec![(ItemKind::IronIngot, 8)],
        key: Some("death.attack.mob".to_owned()),
        by: Some("zombie".to_owned()),
        open_sky: false,
        day_time: None,
    });
    let mut begun = Vec::new();
    for _ in 0..1_500 {
        if matches!(plan.task, Task::Idle) {
            match plan.recover_gate(&p.w, Task::Idle, p.tick) {
                (t, true) => {
                    begun.push(t.name());
                    plan.task = t;
                }
                (_, false) if plan.recover.trip.is_none() => break,
                (_, false) => {}
            }
        }
        let c = plan.step(&p.w);
        let acts = plan.take_acts();
        p.step_with(c, acts);
    }
    let log = ledger(&plan);
    assert!(log.contains("recovery taken, guarded"), "{log}");
    assert!(
        log.contains("recovery dig toward (10, 60, 0)"),
        "{begun:?}\n{log}"
    );
    assert!(plan.recover.digs >= 1, "{log}");
    let feet = p.w.body.unwrap().pos;
    assert!(feet[1] < 63.5, "dug down from the surface: {feet:?}\n{log}");
}

#[test]
fn the_second_chest_is_crafted_at_the_held_table_put_down_and_taken_along() {
    // 7 logs: the Nether leg's 4 kept, 3 (12 planks) past them for the chest's 8.
    let mut p = Pair::new(&[
        (ItemKind::Chest, 1),
        (ItemKind::CraftingTable, 1),
        (ItemKind::OakLog, 7),
        (ItemKind::StonePickaxe, 2),
    ]);
    let mut plan = planner();
    let begun = run(&mut p, &mut plan, 4_000);
    let log = ledger(&plan);
    assert!(log.contains("cache chest: "), "{begun:?}\n{log}");
    assert!(log.contains("the table held, put down"), "{log}");
    assert!(log.contains("cache stocked at"), "{begun:?}\n{log}");
    assert_eq!(count(&p, ItemKind::Chest), 1, "the home chest kept: {log}");
    assert_eq!(count(&p, ItemKind::StonePickaxe), 1, "{log}");
    assert!(
        log.contains("dig the table"),
        "taken along: {begun:?}\n{log}"
    );
    assert!(
        plan::stash::planks_held(&plan::held(&p.w)) >= 16,
        "the Nether leg's wood kept: {log}"
    );
}

#[test]
fn with_one_stone_pickaxe_the_spare_is_crafted_for_the_cache() {
    // 5 logs: the Nether leg's 4 kept, 1 (4 planks) past them for the sticks.
    let mut p = Pair::new(&[
        (ItemKind::Chest, 2),
        (ItemKind::CraftingTable, 1),
        (ItemKind::OakLog, 5),
        (ItemKind::Cobblestone, 3),
        (ItemKind::StonePickaxe, 1),
    ]);
    let mut plan = planner();
    let begun = run(&mut p, &mut plan, 4_000);
    let log = ledger(&plan);
    assert!(
        log.contains("the spare stone_pickaxe made"),
        "{begun:?}\n{log}"
    );
    assert!(log.contains("cache stocked at"), "{begun:?}\n{log}");
    assert_eq!(count(&p, ItemKind::StonePickaxe), 1, "{log}");
    assert_eq!(count(&p, ItemKind::Chest), 1, "{log}");
}

#[test]
fn a_shooters_kill_with_a_pickaxe_is_a_covered_trip_dug_under_rock() {
    let mut p = Pair::new(&[(ItemKind::StonePickaxe, 1), (ItemKind::Cobblestone, 10)]);
    let mut plan = planner();
    p.w.died_at = Some(DiedAt {
        pos: [10.5, 58.0, 0.5],
        dimension: plan::stronghold::OVERWORLD.to_owned(),
        tick: p.w.ticks,
        server_tick: p.w.session.server_ticks,
        held: vec![(ItemKind::IronIngot, 8)],
        key: Some("death.attack.arrow".to_owned()),
        by: Some("skeleton".to_owned()),
        open_sky: false,
        day_time: None,
    });
    for _ in 0..800 {
        if matches!(plan.task, Task::Idle) {
            match plan.recover_gate(&p.w, Task::Idle, p.tick) {
                (t, true) => plan.task = t,
                (_, false) if plan.recover.trip.is_none() => break,
                (_, false) => {}
            }
        }
        let c = plan.step(&p.w);
        let acts = plan.take_acts();
        p.step_with(c, acts);
    }
    let log = ledger(&plan);
    assert!(log.contains("covered: a shooter's kill"), "{log}");
    assert!(
        log.contains("recovery covered dig toward (10, 58, 0)"),
        "{log}"
    );
}
