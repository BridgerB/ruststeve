//! Throwaway diagnostic (fx-late, Dec 13, scratch branch only): case 213c, why no perch top
//! sees enderman 40149's eye. Prints the cells round it once the bot is within 10.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

fn sym(w: &world::World, c: (i32, i32, i32)) -> char {
    match w
        .block_at(world::BlockPos::new(c.0, c.1, c.2))
        .map(data::generated::shapes::collision)
    {
        None => '?',
        Some(None) => '!',
        Some(Some(data::types::Collision::Empty)) => '.',
        Some(Some(data::types::Collision::Full)) => '#',
        Some(Some(data::types::Collision::Partial { .. })) => '+',
    }
}

fn ray(w: &world::World, from: [f64; 3], to: [f64; 3]) -> String {
    plan::scoop::ray_cells(from, to)
        .into_iter()
        .map(|c| {
            format!(
                "{c:?}={:?}",
                w.block_at(world::BlockPos::new(c.0, c.1, c.2))
            )
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[test]
#[ignore = "diagnostic"]
fn diag_213c_enderman_40149() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../cases/213c-pearls6-wait-l04b05");
    let c = bot::case::Case::read(&root).unwrap();
    let goals = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let table = Arc::new(bot::goals_table(goals).unwrap());
    let text = std::fs::read_to_string(goals).unwrap();
    let g: plan::make::Goals = toml::from_str(&text).unwrap();
    let items: BTreeMap<String, i32> = bot::progress::goal_items(&g);
    let mut printed = 0;
    let mut last = 0u64;
    let _ = bot::case::run_observed(&c, &table, items, &mut |now, w, _p| {
        if printed >= 3 || now < last + 1200 {
            return;
        }
        let (Some(b), Some(e)) = (w.body, w.entities.get(&40149)) else {
            return;
        };
        let d = ((b.pos[0] - e.pos[0]).powi(2) + (b.pos[2] - e.pos[2]).powi(2)).sqrt();
        if d > 10.0 {
            return;
        }
        printed += 1;
        last = now;
        let f = (
            b.pos[0].floor() as i32,
            b.pos[1].floor() as i32,
            b.pos[2].floor() as i32,
        );
        let ef = (
            e.pos[0].floor() as i32,
            e.pos[1].floor() as i32,
            e.pos[2].floor() as i32,
        );
        println!(
            "== tick {now}: bot {:?} feet {f:?}; enderman 40149 {:?} cell {ef:?} kind {:?} dead {}",
            b.pos, e.pos, e.kind, e.dead
        );
        let ee = [e.pos[0], e.pos[1] + plan::look::ENDERMAN_EYE, e.pos[2]];
        let be = [b.pos[0], b.pos[1] + 1.62, b.pos[2]];
        let te = [b.pos[0], b.pos[1] + 3.0 + 1.62, b.pos[2]];
        println!(
            "line bot eye -> its eye: {}",
            plan::pearls::line_open(w, be, ee)
        );
        println!("ray bot eye: {}", ray(w, be, ee));
        println!(
            "line top eye (3 up) -> its eye: {}",
            plan::pearls::line_open(w, te, ee)
        );
        println!("ray top eye: {}", ray(w, te, ee));
        let (cx, cz) = ((f.0 + ef.0) / 2, (f.2 + ef.2) / 2);
        for y in (ef.1 - 2..=ef.1 + 6).rev() {
            println!(
                "-- y {y} (x {}..{}, rows z {}..{})",
                cx - 10,
                cx + 10,
                cz - 10,
                cz + 10
            );
            for z in cz - 10..=cz + 10 {
                let row: String = (cx - 10..=cx + 10)
                    .map(|x| {
                        if (x, y, z) == ef {
                            'E'
                        } else if (x, y, z) == f {
                            'B'
                        } else {
                            sym(w, (x, y, z))
                        }
                    })
                    .collect();
                println!("{row}");
            }
        }
    });
    assert!(printed > 0, "the bot never came within 10 of 40149");
}
