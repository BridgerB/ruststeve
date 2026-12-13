//! Throwaway (not for merge): case 186's cells and drops round the gravel dug at
//! (-176, 23, -479) near tick 24,236, as the bot's world holds them, to find what holds the
//! drop at y 23 on the falling model (probe 797).

use std::path::Path;
use std::sync::Arc;

use bot::case::{self, Case};
use world::BlockPos;

#[test]
fn dbg186() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../cases/186-escape-noprogress");
    let goals = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let table = Arc::new(bot::goals_table(goals).unwrap());
    let text = std::fs::read_to_string(goals).unwrap();
    let g: plan::make::Goals = toml::from_str(&text).unwrap();
    let c = Case::read(&root).unwrap();
    // The window round the dig (24,236) and the real drop's fall (to 24,560).
    let (from, to) = (24_150, 24_330);
    let mut last = String::new();
    let ran = case::run_observed(&c, &table, bot::progress::goal_items(&g), &mut |t, w, _| {
        if !(from..=to).contains(&t) {
            return;
        }
        let mut s = String::new();
        for (dx, dz) in [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)] {
            let (x, z) = (-176 + dx, -479 + dz);
            let col: Vec<String> = (12..=27)
                .map(|y| {
                    let b = w.block_at(BlockPos { x, y, z });
                    format!("{y}:{}", b.map_or("?".to_owned(), |b| format!("{b:?}")))
                })
                .collect();
            s.push_str(&format!("  ({x},{z}) {}\n", col.join(" ")));
        }
        for (id, e) in &w.entities {
            let d = (e.pos[0] + 175.5).abs().max((e.pos[2] + 478.5).abs());
            if d < 6.0 && (e.pos[1] - 20.0).abs() < 12.0 {
                s.push_str(&format!("  entity {id} {:?} {:?}\n", e.kind, e.pos));
            }
        }
        if s != last {
            println!("tick {t}\n{s}");
            last = s;
        }
    });
    println!("outcome {:?} after {}", ran.outcome, ran.ticks);
    for l in &ran.ledger {
        println!("{l}");
    }
}
