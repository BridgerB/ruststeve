//! blows: the ticks before each melee blow on the bot (issue 75, docs/problems/footwork.md). For
//! every `mob_attack` by a kind footwork answers it prints the last ticks: the body, the keys, and
//! each melee mob near with its gap outside its own reach (negative: inside) and the ticks since
//! its swing..
//!
//! ```text
//! cargo run -p replay --bin blows -- <file.rsr>... [--force]
//! ```

use std::collections::VecDeque;
use std::path::Path;
use std::process::ExitCode;

use plan::footwork::{FootRules, melee_near};
use record::{COMMIT, EventRecord, Folder, Record, Recording, check_commit};

/// Ticks kept before a blow.
const BACK: usize = 24;
/// Mobs printed a tick, nearest first, within this many blocks.
const NEAR: f64 = 7.0;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("blows: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let force = args.iter().any(|a| a == "--force");
    let rules = FootRules::compiled()?;
    for f in args.iter().filter(|a| a.as_str() != "--force") {
        if let Err(e) = one(f, force, &rules) {
            println!("== {f}: {e}");
        }
    }
    Ok(())
}

fn keys(c: &physics::Controls) -> String {
    [
        (c.forward, 'F'),
        (c.back, 'B'),
        (c.left, 'L'),
        (c.right, 'R'),
        (c.jump, 'J'),
        (c.sprint, 'S'),
        (c.sneak, 'N'),
    ]
    .into_iter()
    .map(|(on, k)| if on { k } else { '.' })
    .collect()
}

fn one(file: &str, force: bool, rules: &FootRules) -> Result<(), String> {
    let mut r = Recording::open(Path::new(file))?;
    let header = match r.next_record()? {
        Some(Record::Header(h)) => h,
        Some(_) | None => return Err("no header".to_owned()),
    };
    check_commit(&header, COMMIT, force)?;
    println!("== {file} ({})", header.bot_name);
    let mut folder = Folder::new();
    let mut held = physics::Controls::default();
    let mut act = String::new();
    let mut rows: VecDeque<String> = VecDeque::new();
    let mut last_hit: Option<u64> = None;
    let mut n = 0u32;
    while let Some(rec) = r.next_record()? {
        let Record::Event(e) = rec else {
            continue;
        };
        match &e {
            EventRecord::Controls(c) => held = *c,
            EventRecord::Act(a) => act = format!(" {a:?}"),
            EventRecord::Packet { .. } | EventRecord::Tick { .. } => {}
        }
        let tick = matches!(e, EventRecord::Tick { .. });
        folder.step(&e)?;
        if !tick {
            continue;
        }
        let w = &folder.world;
        let now = w.session.server_ticks;
        let Some(body) = w.body else {
            continue;
        };
        let mobs: Vec<String> = melee_near(w, rules, NEAR)
            .into_iter()
            .take(4)
            .filter_map(|(d, id)| {
                let m = w.entities.get(&id)?;
                let axis = (m.pos[0] - body.pos[0])
                    .abs()
                    .max((m.pos[2] - body.pos[2]).abs());
                let gap = axis - rules.its_reach(m.kind)?;
                let swung = m
                    .swung_at
                    .map_or("-".to_owned(), |s| now.saturating_sub(s).to_string());
                Some(format!(
                    "{:?}#{id} d{d:.2} gap{gap:+.2} dy{:+.1} swung {swung}",
                    m.kind,
                    m.pos[1] - body.pos[1]
                ))
            })
            .collect();
        rows.push_back(format!(
            "{now} hp {:?} at {:.2},{:.2},{:.2} v {:.2},{:.2},{:.2} {} {} yaw {:.0}{act} | {}",
            w.player.health,
            body.pos[0],
            body.pos[1],
            body.pos[2],
            body.vel[0],
            body.vel[1],
            body.vel[2],
            if body.on_ground { "ground" } else { "air" },
            keys(&held),
            held.yaw,
            mobs.join("; ")
        ));
        act.clear();
        if rows.len() > BACK {
            rows.pop_front();
        }
        let hit = w.hits.iter().rev().find(|h| {
            h.damage_type == "mob_attack" && h.cause.is_some_and(|k| rules.size(k).is_some())
        });
        if let Some(h) = hit
            && last_hit != Some(h.at_tick)
        {
            last_hit = Some(h.at_tick);
            n += 1;
            println!("-- blow {n} by {:?} at {}", h.cause, h.at_tick);
            for row in rows.drain(..) {
                println!("{row}");
            }
        }
    }
    Ok(())
}
