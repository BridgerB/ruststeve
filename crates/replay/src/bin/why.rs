//! why: fold a recording to a moment and print what the bot knew there and what its planner had
//! decided, with why (the planner's events, recorded as notes; brain/ruststeve/design/replay-and-why.md).
//!
//! ```text
//! cargo run -p why -- <file.rsr> --at <server ticks> [--force]
//! cargo run -p why -- <file.rsr> --event <n> [--force]
//! cargo run -p why -- <file.rsr> --event <n> --blocks <x,y,z> [--force]   # and the blocks round a cell
//! cargo run -p why -- <file.rsr> --at <ticks> --blocks <x,y,z> --radius 15 --ys 29,36 [--force]
//! ```
//!
//! `--blocks` prints the cells round a cell as the bot knew them, 3 each way and from 2 under to
//! 3 over unless `--radius` (cells each way on the plane) and `--ys lo,hi` (heights) say more: a
//! 31 by 31 slice is `--radius 15`. Every block is named in full in the legend under the layers.
//!
//! It starts from the last checkpoint before the moment, so a moment late in a long run is quick.

use std::path::Path;
use std::process::ExitCode;

use data::block_of_state;
use record::{COMMIT, Recording, check_commit};
use replay::At;
use world::{BlockPos, World};

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("why: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let force = args.iter().any(|a| a == "--force");
    let mut file = None;
    let mut at = None;
    let mut blocks: Option<[i32; 3]> = None;
    let mut radius: i32 = 3;
    let mut ys: Option<(i32, i32)> = None;
    let mut seen_kinds: Vec<data::BlockKind> = Vec::new();
    let mut it = args.iter().filter(|a| a.as_str() != "--force");
    while let Some(a) = it.next() {
        match a.as_str() {
            "--blocks" => {
                blocks = Some(replay::parse_cell(
                    it.next().ok_or("--blocks needs x,y,z")?,
                )?);
            }
            "--radius" => {
                radius = it
                    .next()
                    .ok_or("--radius needs a number")?
                    .parse()
                    .map_err(|e| format!("--radius: {e}"))?;
            }
            "--ys" => {
                let v = it.next().ok_or("--ys needs lo,hi")?;
                let (lo, hi) = v.split_once(',').ok_or("--ys needs lo,hi")?;
                let n = |s: &str| s.trim().parse::<i32>().map_err(|e| format!("--ys: {e}"));
                ys = Some((n(lo)?, n(hi)?));
            }
            "--seen" => {
                for name in it.next().ok_or("--seen needs block names")?.split(',') {
                    let k = data::BlockKind::from_name(name.trim())
                        .ok_or_else(|| format!("--seen: no block {name}"))?;
                    seen_kinds.push(k);
                }
            }
            "--at" => {
                at = Some(At::Ticks(
                    it.next()
                        .ok_or("--at needs ticks")?
                        .parse()
                        .map_err(|e| format!("--at: {e}"))?,
                ))
            }
            "--event" => {
                at = Some(At::Event(
                    it.next()
                        .ok_or("--event needs a number")?
                        .parse()
                        .map_err(|e| format!("--event: {e}"))?,
                ))
            }
            other => file = Some(other.to_owned()),
        }
    }
    let file = file.ok_or("usage: why <file> --at <ticks> | --event <n> [--force]")?;
    let at = at.ok_or("say --at <server ticks> or --event <n>")?;
    let (header, records) = Recording::read_all(Path::new(&file))?;
    check_commit(&header, COMMIT, force)?;

    let (folder, notes) = replay::fold_to(&records, at)?;
    print_world(&folder.world, folder.events);
    if let Some(c) = blocks {
        let w = &folder.world;
        let name_at = |[x, y, z]: [i32; 3]| {
            w.block_at(BlockPos::new(x, y, z))
                .and_then(data::BlockKind::name)
                .map(str::to_owned)
        };
        let feet: Vec<[i32; 3]> = w
            .body
            .map(|b| b.pos)
            .or(w.player.pos)
            .map(|[x, y, z]| [x.floor() as i32, y.floor() as i32, z.floor() as i32])
            .into_iter()
            .collect();
        let ys = ys.unwrap_or((c[1] - 2, c[1] + 3));
        print!("{}", replay::slice(&name_at, c, radius, ys, &feet));
        print_fluids(w, c, radius, ys);
    }
    if !seen_kinds.is_empty() {
        print_seen(
            &folder.world,
            &seen_kinds,
            if radius == 3 { 64 } else { radius },
        );
    }
    if notes.is_empty() {
        println!("planner: no decisions recorded (a run with no aim, or none made yet)");
    } else {
        println!(
            "planner, the last {} of {} decisions:",
            notes.len().min(8),
            notes.len()
        );
        for n in notes.iter().rev().take(8).rev() {
            println!("  {n}");
        }
    }
    Ok(())
}

/// `--seen` (issue 76 wall 4c: was a mineshaft's cobweb in sight?): every block of the kinds in
/// the world the bot held, within `radius` on the plane and every height, with its distance,
/// whether the seen rule admits it now (`plan::seen::source`: the trail, the eye's rays, the
/// flood; else "unseen", a block the bot may not act on), and memory's first sighting of the
/// cell for the kinds memory watches (a spawner; cobwebs and rails are not watched: "-").
fn print_seen(w: &World, kinds: &[data::BlockKind], radius: i32) {
    let Some(b) = w.body.map(|b| b.pos).or(w.player.pos) else {
        println!("seen: no body");
        return;
    };
    let (fx, fz) = (b[0].floor() as i32, b[2].floor() as i32);
    let dim = w.dimension.as_ref().map_or("", |d| d.name.as_str());
    let first = |c: (i32, i32, i32)| {
        w.memory
            .log()
            .iter()
            .filter(|s| s.dimension == dim && s.pos == c)
            .map(|s| s.at_tick)
            .min()
    };
    let mut found: Vec<(f64, (i32, i32, i32), data::BlockKind)> = Vec::new();
    for x in (fx - radius)..=(fx + radius) {
        for z in (fz - radius)..=(fz + radius) {
            for y in -64..320 {
                if let Some(k) = w.block_at(BlockPos::new(x, y, z))
                    && kinds.contains(&k)
                {
                    let d = ((f64::from(x) + 0.5 - b[0]).powi(2)
                        + (f64::from(y) + 0.5 - b[1]).powi(2)
                        + (f64::from(z) + 0.5 - b[2]).powi(2))
                    .sqrt();
                    found.push((d, (x, y, z), k));
                }
            }
        }
    }
    found.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let admitted: Vec<bool> = found
        .iter()
        .map(|(_, c, _)| plan::seen::source(w, *c).is_some())
        .collect();
    println!(
        "seen {:?} within {radius}: {} in the world held, {} admitted as seen",
        kinds,
        found.len(),
        admitted.iter().filter(|a| **a).count()
    );
    for ((d, c, k), a) in found.iter().zip(&admitted).take(40) {
        println!(
            "  {k:?} at {c:?}, {d:.1} off, {}, first sighted {}",
            if *a { "seen" } else { "unseen" },
            first(*c).map_or("-".to_owned(), |t| format!("tick {t}"))
        );
    }
}

fn print_world(w: &World, events: u64) {
    println!(
        "after {events} events, {} server ticks",
        w.session.server_ticks
    );
    println!(
        "dimension {}",
        w.dimension.as_ref().map_or("-", |d| d.name.as_str())
    );
    let Some([x, y, z]) = w.player.pos else {
        println!("player: not placed yet");
        return;
    };
    println!(
        "player at ({x:.2}, {y:.2}, {z:.2}), health {:?}, food {:?}, standing on {:?}",
        w.player.health,
        w.player.food,
        w.block_under_player()
    );
    // fx-stall (#195): what holds a hand-swap back (`plan::hold::toward` waits while a window
    // is open or a click is in flight): a place ran 1,200 ticks a time with no note.
    println!(
        "window {:?}; click in flight {:?} ({} sent, {} answered); cursor {:?}; held slot {}",
        w.window, w.click, w.clicks_sent, w.clicks_answered, w.inventory.carried, w.held
    );
    let mut near: Vec<(f64, &world::Entity)> = w
        .entities
        .values()
        .map(|e| {
            let d =
                ((e.pos[0] - x).powi(2) + (e.pos[1] - y).powi(2) + (e.pos[2] - z).powi(2)).sqrt();
            (d, e)
        })
        .collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    println!("{} entities; nearest:", w.entities.len());
    for (d, e) in near.iter().take(10) {
        // The position too (issue 76 wall 4c: a hunt's NoPath is read against the prey's cell).
        println!(
            "  {:?} at {d:.1} blocks, health {:?}, at ({:.1}, {:.1}, {:.1})",
            e.kind,
            e.health(),
            e.pos[0],
            e.pos[1],
            e.pos[2]
        );
    }
    println!("inventory: {} stacks", w.inventory.slots.len());
    for (slot, (item, n)) in &w.inventory.slots {
        match w.inventory.uses_left(*slot) {
            Some(u) => println!("  slot {slot}: {item:?} x{n}, {u} uses left"),
            None => println!("  slot {slot}: {item:?} x{n}"),
        }
    }
    if let Some(dim) = w.dimension.as_ref().map(|d| d.name.as_str()) {
        let at = BlockPos::containing(x, y, z).chunk();
        let mut seen = Vec::new();
        for dx in -1..=1 {
            for dz in -1..=1 {
                seen.extend(w.memory.in_column(dim, at.x + dx, at.z + dz));
            }
        }
        println!(
            "{} sightings in the 3x3 columns around the player:",
            seen.len()
        );
        for s in seen.iter().take(10) {
            println!(
                "  {:?} at {:?} since tick {}",
                block_of_state(s.state),
                s.pos,
                s.at_tick
            );
        }
    }
}

/// The water in the `--blocks` box split into sources and flowing cells, and the water sources
/// memory keeps within 24 blocks of the box's centre (fx-gear, nether-entry-descent.md wall 2:
/// bots beside a hundred water cells said "none within 24" and cut stairs to a far bank).
fn print_fluids(w: &World, c: [i32; 3], radius: i32, (lo, hi): (i32, i32)) {
    let (mut sources, mut flowing) = (Vec::new(), 0u32);
    for y in lo..=hi {
        for x in c[0] - radius..=c[0] + radius {
            for z in c[2] - radius..=c[2] + radius {
                let pos = BlockPos::new(x, y, z);
                if w.block_at(pos) != Some(data::BlockKind::Water) {
                    continue;
                }
                if w.state_at(pos).is_some_and(memory::fluid_source) {
                    sources.push((x, y, z));
                } else {
                    flowing += 1;
                }
            }
        }
    }
    println!(
        "water in the box: {} sources, {flowing} flowing; first sources {:?}",
        sources.len(),
        &sources[..sources.len().min(8)]
    );
    let Some(dim) = w.dimension.as_ref() else {
        return;
    };
    let kept: Vec<(i32, i32, i32)> = w
        .memory
        .sources_near(&dim.name, memory::Fluid::Water, c[0] >> 4, c[2] >> 4, 2)
        .into_iter()
        .filter(|s| {
            let d = |a: i32, b: i32| f64::from(a - b).powi(2);
            (d(s.0, c[0]) + d(s.1, c[1]) + d(s.2, c[2])).sqrt() <= 24.0
        })
        .collect();
    let in_box = sources.iter().filter(|s| kept.contains(s)).count();
    println!(
        "memory keeps {} water sources within 24 of {c:?} ({in_box} of the box's sources); first {:?}",
        kept.len(),
        &kept[..kept.len().min(8)]
    );
}
