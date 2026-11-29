//! Issue 74 diagnostic (scratch branch wip-74-trace, never evidence): the open-bridge fight of
//! `nether_fight::a_fight_on_an_open_bridge_never_ends_in_lava` at 91c8542e, one line a tick:
//! the body's height and ground, the eye to the wither skeleton's middle (defend's melee reach
//! gate, 3.0) and whether the gate fails, the jump pressed, a strike sent, and the health.

use data::{EntityKind, ItemKind};
use plan::{Aim, Plan};
use sim::life::{Brain, Melee};
use sim::nether::walls;
use sim::{Config, Sim};

const CONFIG: Config = Config {
    view_distance: 8,
    simulation_distance: 3,
    peaceful: false,
};

#[test]
fn trace_the_open_bridge_fight() {
    let wall = walls::fortress_bridge(3, false);
    let goals = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let table = std::sync::Arc::new(bot::goals_table(goals).unwrap());
    let mut plan = Plan::with_table(Aim::Hold, table);
    let mut sim: Sim = wall.sim(CONFIG).unwrap().seeded(3);
    sim.health = 20.0;
    sim.survival.life.armor = 13.0;
    sim.survival.give((ItemKind::IronSword, 1));
    sim.survival.give((ItemKind::Cobblestone, 64));
    sim.survival.give((ItemKind::CookedBeef, 16));
    let deck = f64::from(wall.start.1);
    sim.summon_with(
        EntityKind::WitherSkeleton,
        [12.5, deck, 1.5],
        Brain::Melee(Melee::wither_skeleton()),
    );
    let mut lines = Vec::new();
    let (mut swings, mut gate_fails, mut jumps) = (0u32, 0u32, 0u32);
    let run = bot::lockstep::run_acting(sim, "rs-trace", 1, 1200, 20, |w, t| {
        let c = plan.step(w);
        let acts = plan.take_acts();
        let struck = acts.iter().any(|a| matches!(a, world::Act::Attack { .. }));
        if let Some(b) = w.body {
            let eye = [b.pos[0], b.pos[1] + physics::EYE_HEIGHT, b.pos[2]];
            let foe = w
                .entities
                .values()
                .find(|e| !e.dead && e.kind == EntityKind::WitherSkeleton)
                .map(|e| e.pos);
            if let Some(p) = foe {
                let mid = [p[0], p[1] + 0.9, p[2]];
                let d = (0..3)
                    .map(|i| (eye[i] - mid[i]).powi(2))
                    .sum::<f64>()
                    .sqrt();
                if d < 6.0 {
                    gate_fails += u32::from(d > 3.0);
                    jumps += u32::from(c.jump && b.on_ground);
                    swings += u32::from(struck);
                    lines.push(format!(
                        "t {t:>4} y {:.3} ground {} vy {:+.3} eye-mid {d:.2} gate {} jump {} strike {} health {:?}",
                        b.pos[1],
                        b.on_ground,
                        b.vel[1],
                        if d > 3.0 { "FAIL" } else { "ok" },
                        c.jump,
                        struck,
                        w.player.health,
                    ));
                }
            }
        }
        (c, acts)
    });
    println!(
        "swings {swings} (plan sent {}), jumps from the ground {jumps}, gate fails {gate_fails}, died {}, kills {}, landed {}",
        plan.swings_sent, run.died, run.sim.survival.life.kills, plan.swings_landed
    );
    for l in &lines {
        println!("{l}");
    }
}
