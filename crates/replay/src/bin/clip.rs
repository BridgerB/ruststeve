//! clip: the last minutes of a bot's life, rendered for a person to watch and scrub through on
//! the site's replay page (site/src/routes/replay, `?clip=`): the human in the loop (Bridger,
//! 2026-12-23: one bot, a clip of how it died or got stuck, his word on what went wrong).
//!
//! ```text
//! cargo run -p replay --bin clip -- <file.rsr> --out clip.json [--last 6000] [--end <ticks>]
//!     [--every 4] [--radius 16] [--force]
//! ```
//!
//! The recording is folded twice: once to find where the run ended (or, for a bot that stood
//! still to its end, where it last moved, so the clip shows it getting stuck and not five
//! minutes of standing), then again to draw the window. The output is JSON for the browser (a
//! recording is never JSON; this is a rendering of one):
//!
//! - `track`: the whole run, `[ticks, x, y, z, yaw, health, food, dimension]` every second.
//! - `frames`: the window, every `--every` server ticks: `t`, `p` the feet, `yaw`, `pitch`,
//!   `h` health, `f` food, `fire`, `main` and `off` the items in the hands, `arm` the armour
//!   worn (head, chest, legs, feet), `c` the cube's centre cell, `rle` the cube's cells as
//!   `[index, count, ...]` runs (y up from `c.y - below`, then z, then x; left out when the
//!   cube is the same as the frame before), `e` the entities within 24 blocks as
//!   `[id, kind, x, y, z, vx, vy, vz]`, and `inv` the inventory when it changed.
//! - `events`: the window's planner notes and world facts (hits, sounds, items) as
//!   `[ticks, "note" | "fact", text]`, from 1,200 ticks before the window.
//!   An `"act"` event is something the bot did, read from the packets it sent: a swing at a
//!   mob, a hand's item used (a shield raised, a meal begun) and let go, a block placed, a dig.
//! - `stages`: `[ticks, stage]` each time a stage was first reached.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;
use std::process::ExitCode;

use protocol::{C2s, Reader};
use record::{COMMIT, EffectRecord, EventRecord, Folder, Record, Recording, check_commit};
use world::{BlockPos, World};

/// Server ticks between two rows of the whole run's track: a second.
const TRACK_EVERY: u64 = 20;
/// Layers under and over the feet cell in a frame's cube: ten under, since a skeleton shoots up
/// from a cave floor nine below a ledge (race 51326929363 rs-l03-b10).
const BELOW: i32 = 10;
const ABOVE: i32 = 8;
/// Entities further than this from the bot are left out of a frame: a skeleton shoots from 15,
/// a blaze from 48; 24 shows who is shooting in all but the blaze's longest shots.
const ENTITY_RANGE: f64 = 24.0;
/// Events are kept from this many ticks before the window, so the first caption has a task.
const EVENTS_BEFORE: u64 = 1200;
/// A bot that has not left a ball of this radius for `STILL_TICKS` is taken as stuck there.
const STILL_RADIUS: f64 = 4.0;
const STILL_TICKS: u64 = 6000;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("clip: {e}");
            ExitCode::FAILURE
        }
    }
}

/// A JSON string: quotes, backslashes and control characters escaped.
fn quoted(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if u32::from(c) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn feet(w: &World) -> Option<[f64; 3]> {
    w.body.map(|b| b.pos).or(w.player.pos)
}

/// The palette index of a block name, added on first sight.
fn index(palette: &mut Vec<String>, by_name: &mut BTreeMap<String, usize>, name: &str) -> usize {
    if let Some(i) = by_name.get(name) {
        return *i;
    }
    palette.push(name.to_owned());
    by_name.insert(name.to_owned(), palette.len() - 1);
    palette.len() - 1
}

/// The item in a window-0 slot, as a JSON string, or `null`.
fn slot(w: &World, s: i16) -> String {
    w.inventory.slots.get(&s).map_or_else(
        || "null".to_owned(),
        |(item, _)| quoted(&format!("{item:?}")),
    )
}

/// The planner's note without the tick it was written at.
fn note_text(n: &str) -> &str {
    n.strip_prefix("plan tick ")
        .and_then(|rest| rest.split_once(": "))
        .map_or(n, |(_, text)| text)
}

/// The wire ids of the packets that are the bot's hands at work, from this build's encoder.
struct ActIds {
    attack: u32,
    use_item: u32,
    use_on: u32,
    action: u32,
}

fn act_ids() -> Result<ActIds, String> {
    let id = |p: C2s| p.encode().map(|(id, _)| id).map_err(|e| e.to_string());
    Ok(ActIds {
        attack: id(C2s::Attack { entity: 0 })?,
        use_item: id(C2s::UseItem {
            hand: 0,
            sequence: 0,
            yaw: 0.0,
            pitch: 0.0,
        })?,
        use_on: id(C2s::UseItemOn {
            hand: 0,
            pos: (0, 0, 0),
            face: 0,
            cursor: [0.0; 3],
            inside: false,
            sequence: 0,
        })?,
        action: id(C2s::PlayerAction {
            status: 0,
            pos: (0, 0, 0),
            face: 0,
            sequence: 0,
        })?,
    })
}

/// The name of an item in a window-0 slot, lower case with spaces, or "nothing".
fn held_name(w: &World, s: i16) -> String {
    w.inventory
        .slots
        .get(&s)
        .map_or_else(|| "nothing".to_owned(), |(item, _)| format!("{item:?}"))
}

/// What a sent packet was, in words, when it is one of the hands' acts.
fn act(ids: &ActIds, w: &World, id: u32, body: &[u8]) -> Option<String> {
    let mut r = Reader::new(body);
    let main = 36 + i16::from(w.held);
    if id == ids.attack {
        let entity = r.varint().ok()?;
        let feet = feet(w)?;
        return Some(match w.entities.get(&entity) {
            Some(e) => format!(
                "swing {} at {}#{entity}, {:.1} away",
                held_name(w, main),
                e.kind.name().unwrap_or("unknown"),
                ((e.pos[0] - feet[0]).powi(2)
                    + (e.pos[1] - feet[1]).powi(2)
                    + (e.pos[2] - feet[2]).powi(2))
                .sqrt()
            ),
            None => format!(
                "swing {} at #{entity}, which is not there",
                held_name(w, main)
            ),
        });
    }
    if id == ids.use_item {
        let hand = r.varint().ok()?;
        return Some(if hand == 1 {
            format!("use off hand {}", held_name(w, 45))
        } else {
            format!("use main hand {}", held_name(w, main))
        });
    }
    if id == ids.use_on {
        let hand = r.varint().ok()?;
        let (x, y, z) = r.position().ok()?;
        let slot = if hand == 1 { 45 } else { main };
        return Some(format!("place {} against {x},{y},{z}", held_name(w, slot)));
    }
    if id == ids.action {
        let status = r.varint().ok()?;
        let (x, y, z) = r.position().ok()?;
        let block = w
            .block_at(BlockPos::new(x, y, z))
            .and_then(|k| k.name())
            .unwrap_or("unknown");
        return match status {
            0 => Some(format!("dig {block} at {x},{y},{z}")),
            2 => Some(format!("dug {block} at {x},{y},{z}")),
            // RELEASE_USE_ITEM: the shield lowered, the meal or the bow let go.
            5 => Some("stop using".to_owned()),
            _ => None,
        };
    }
    None
}

/// Where the run ended, and where the clip should end: the run's last server tick, or, for a
/// bot that stood within `STILL_RADIUS` of one place for its last `STILL_TICKS`, half a window
/// after it last moved (the clip then shows how it came to stand there).
fn ends(records: &[Record], last: u64) -> Result<(u64, u64, Option<u64>), String> {
    let mut folder = Folder::new();
    let mut anchor: Option<[f64; 3]> = None;
    let mut moved_at = 0u64;
    for rec in records {
        match rec {
            Record::Event(e) => {
                folder.step(e)?;
            }
            Record::Checkpoint {
                event_index, world, ..
            } => {
                folder.take_start(*event_index, world);
                continue;
            }
            Record::Header(_)
            | Record::Effects(_)
            | Record::Note(_)
            | Record::PlanCheckpoint { .. } => continue,
        }
        let Some(p) = feet(&folder.world) else {
            continue;
        };
        let far = anchor.is_none_or(|a| {
            ((a[0] - p[0]).powi(2) + (a[1] - p[1]).powi(2) + (a[2] - p[2]).powi(2)).sqrt()
                > STILL_RADIUS
        });
        if far {
            anchor = Some(p);
            moved_at = folder.world.session.server_ticks;
        }
    }
    let end = folder.world.session.server_ticks;
    if end.saturating_sub(moved_at) > STILL_TICKS {
        Ok((end, (moved_at + last / 2).min(end), Some(moved_at)))
    } else {
        Ok((end, end, None))
    }
}

struct Args {
    file: String,
    out: String,
    last: u64,
    end: Option<u64>,
    every: u64,
    radius: i32,
    force: bool,
}

fn args() -> Result<Args, String> {
    let raw: Vec<String> = std::env::args().skip(1).collect();
    let mut a = Args {
        file: String::new(),
        out: String::new(),
        last: 6000,
        end: None,
        every: 4,
        radius: 16,
        force: false,
    };
    let mut it = raw.iter();
    let num = |v: Option<&String>, name: &str| -> Result<u64, String> {
        v.ok_or(format!("{name} needs a number"))?
            .parse()
            .map_err(|e| format!("{name}: {e}"))
    };
    while let Some(x) = it.next() {
        match x.as_str() {
            "--force" => a.force = true,
            "--out" => a.out = it.next().ok_or("--out needs a path")?.clone(),
            "--last" => a.last = num(it.next(), "--last")?,
            "--end" => a.end = Some(num(it.next(), "--end")?),
            "--every" => a.every = num(it.next(), "--every")?,
            "--radius" => {
                a.radius = i32::try_from(num(it.next(), "--radius")?)
                    .map_err(|e| format!("--radius: {e}"))?;
            }
            other => other.clone_into(&mut a.file),
        }
    }
    if a.file.is_empty() || a.out.is_empty() {
        return Err(
            "usage: clip <file.rsr> --out <clip.json> [--last 6000] [--end <ticks>] [--every 4] [--radius 16] [--force]"
                .to_owned(),
        );
    }
    if a.every == 0 || a.radius < 1 || a.last == 0 {
        return Err("--every, --radius and --last must be 1 or more".to_owned());
    }
    Ok(a)
}

/// What the frames share: the palette as it grows, and what the frame before said.
struct Drawn {
    palette: Vec<String>,
    by_name: BTreeMap<String, usize>,
    last_rle: String,
    last_inv: String,
}

/// One frame of the window as JSON.
fn frame(w: &World, ticks: u64, [x, y, z]: [f64; 3], radius: i32, d: &mut Drawn) -> String {
    let (cx, cy, cz) = (x.floor() as i32, y.floor() as i32, z.floor() as i32);
    let mut rle = format!("{cx},{cy},{cz}:");
    let mut run: Option<(usize, u32)> = None;
    for by in cy - BELOW..=cy + ABOVE {
        for bz in cz - radius..=cz + radius {
            for bx in cx - radius..=cx + radius {
                let i = match w.block_at(BlockPos::new(bx, by, bz)) {
                    None => 1,
                    Some(k) => index(
                        &mut d.palette,
                        &mut d.by_name,
                        k.name().unwrap_or("unknown"),
                    ),
                };
                run = match run {
                    Some((j, n)) if j == i => Some((j, n + 1)),
                    Some((j, n)) => {
                        let _ = write!(rle, "{j},{n},");
                        Some((i, 1))
                    }
                    None => Some((i, 1)),
                };
            }
        }
    }
    if let Some((j, n)) = run {
        let _ = write!(rle, "{j},{n}");
    }
    let mut ents = String::new();
    for (id, e) in &w.entities {
        let dist =
            ((e.pos[0] - x).powi(2) + (e.pos[1] - y).powi(2) + (e.pos[2] - z).powi(2)).sqrt();
        if dist > ENTITY_RANGE {
            continue;
        }
        if !ents.is_empty() {
            ents.push(',');
        }
        let v = e.velocity.unwrap_or([0.0; 3]);
        let _ = write!(
            ents,
            "[{id},{},{:.2},{:.2},{:.2},{:.2},{:.2},{:.2}]",
            quoted(e.kind.name().unwrap_or("unknown")),
            e.pos[0],
            e.pos[1],
            e.pos[2],
            v[0],
            v[1],
            v[2]
        );
    }
    let mut totals: BTreeMap<String, i64> = BTreeMap::new();
    for (item, n) in w.inventory.slots.values() {
        *totals.entry(format!("{item:?}")).or_default() += i64::from(*n);
    }
    let inv = totals
        .iter()
        .map(|(k, n)| format!("{}:{n}", quoted(k)))
        .collect::<Vec<_>>()
        .join(",");
    // Window 0: 5 to 8 the armour (head, chest, legs, feet), 36 to 44 the hotbar, 45 the off hand.
    let mut out = format!(
        "{{\"t\":{ticks},\"p\":[{x:.2},{y:.2},{z:.2}],\"yaw\":{:.0},\"pitch\":{:.0},\"h\":{:.1},\"f\":{},\"fire\":{},\"main\":{},\"off\":{},\"arm\":[{},{},{},{}],\"c\":[{cx},{cy},{cz}],\"e\":[{ents}]",
        w.player.yaw,
        w.player.pitch,
        w.player.health.unwrap_or(-1.0),
        w.player.food.unwrap_or(-1),
        w.player.on_fire,
        slot(w, 36 + i16::from(w.held)),
        slot(w, 45),
        slot(w, 5),
        slot(w, 6),
        slot(w, 7),
        slot(w, 8),
    );
    if rle != d.last_rle {
        let cells = rle.split_once(':').map_or("", |(_, cells)| cells);
        let _ = write!(out, ",\"rle\":[{cells}]");
        d.last_rle = rle;
    }
    if inv != d.last_inv {
        let _ = write!(out, ",\"inv\":{{{inv}}}");
        d.last_inv = inv;
    }
    out.push('}');
    out
}

fn run() -> Result<(), String> {
    let a = args()?;
    let (header, records) = Recording::read_all(Path::new(&a.file))?;
    check_commit(&header, COMMIT, a.force)?;
    let (run_end, auto_end, still_from) = ends(&records, a.last)?;
    let to = a.end.unwrap_or(auto_end).min(run_end);
    let from = to.saturating_sub(a.last);

    let mut d = Drawn {
        palette: vec!["air".to_owned(), "?".to_owned()],
        by_name: BTreeMap::new(),
        last_rle: String::new(),
        last_inv: String::new(),
    };
    for air in ["air", "cave_air", "void_air"] {
        d.by_name.insert(air.to_owned(), 0);
    }
    let mut dims: Vec<String> = Vec::new();
    let (mut track, mut frames, mut stages, mut events) =
        (String::new(), String::new(), String::new(), String::new());
    let mut last_stage = None;
    let mut next_track = 0u64;
    let mut frame_count = 0u64;
    // The server says its time once a second; the bot ticks twenty times in it. A frame's time
    // is the server's plus the bot's ticks since the server last spoke.
    let mut heard = 0u64;
    let mut since = 0u64;
    let event = |events: &mut String, at: u64, kind: &str, text: &str| {
        if at + EVENTS_BEFORE < from || at > to {
            return;
        }
        if !events.is_empty() {
            events.push(',');
        }
        let _ = write!(events, "[{at},{},{}]", quoted(kind), quoted(text));
    };

    let ids = act_ids()?;
    let mut folder = Folder::new();
    let mut last = observe::snapshot(&folder.world);
    for rec in &records {
        let tick = match rec {
            Record::Effects(sent) => {
                let at = folder.world.session.server_ticks;
                for e in sent {
                    if let EffectRecord::Send { id, body } = e
                        && let Some(text) = act(&ids, &folder.world, *id, body)
                    {
                        event(&mut events, at, "act", &text);
                    }
                }
                continue;
            }
            Record::Event(e) => {
                folder.step(e)?;
                matches!(e, EventRecord::Tick { .. })
            }
            Record::Checkpoint {
                event_index, world, ..
            } => {
                // A resumed run starts from its first checkpoint, as `replay verify` takes it.
                if folder.take_start(*event_index, world) {
                    last = observe::snapshot(&folder.world);
                }
                continue;
            }
            Record::Note(n) => {
                event(
                    &mut events,
                    folder.world.session.server_ticks,
                    "note",
                    note_text(n),
                );
                continue;
            }
            Record::Header(_) | Record::PlanCheckpoint { .. } => continue,
        };
        if tick {
            let mut snap = observe::snapshot(&folder.world);
            for f in observe::diff(&last, &mut snap, &folder.world) {
                event(&mut events, f.at, "fact", &f.fact.line());
            }
            last = snap;
        }
        let w = &folder.world;
        let ticks = w.session.server_ticks;
        let Some(p) = feet(w) else {
            continue;
        };
        if w.stage_reached != last_stage {
            last_stage = w.stage_reached;
            if let Some(s) = last_stage {
                if !stages.is_empty() {
                    stages.push(',');
                }
                let _ = write!(stages, "[{ticks},{}]", quoted(s.name()));
            }
        }
        if ticks >= next_track {
            next_track = ticks - ticks % TRACK_EVERY + TRACK_EVERY;
            let dim_name = w.dimension.as_ref().map_or("", |dim| dim.name.as_str());
            let dim = match dims.iter().position(|n| n == dim_name) {
                Some(i) => i,
                None => {
                    dims.push(dim_name.to_owned());
                    dims.len() - 1
                }
            };
            if !track.is_empty() {
                track.push(',');
            }
            let _ = write!(
                track,
                "[{ticks},{:.1},{:.1},{:.1},{:.0},{:.0},{},{dim}]",
                p[0],
                p[1],
                p[2],
                w.player.yaw,
                w.player.health.unwrap_or(-1.0),
                w.player.food.unwrap_or(-1)
            );
        }
        if ticks != heard {
            heard = ticks;
            since = 0;
        } else if tick {
            since += 1;
        }
        let fine = ticks + since.min(TRACK_EVERY - 1);
        if tick && fine >= from && ticks <= to && since.is_multiple_of(a.every) {
            if frame_count > 0 {
                frames.push(',');
            }
            frame_count += 1;
            frames.push_str(&frame(w, fine, p, a.radius, &mut d));
        }
    }

    let names = d
        .palette
        .iter()
        .map(|n| quoted(n))
        .collect::<Vec<_>>()
        .join(",");
    let dim_names = dims.iter().map(|n| quoted(n)).collect::<Vec<_>>().join(",");
    let still = still_from.map_or_else(|| "null".to_owned(), |t| t.to_string());
    let json = format!(
        "{{\"clip\":1,\"bot\":{},\"commit\":{},\"from\":{from},\"to\":{to},\"run_end\":{run_end},\"still_from\":{still},\"every\":{},\"radius\":{},\"below\":{BELOW},\"above\":{ABOVE},\"palette\":[{names}],\"dims\":[{dim_names}],\"stages\":[{stages}],\"track\":[{track}],\"events\":[{events}],\"frames\":[{frames}]}}\n",
        quoted(&header.bot_name),
        quoted(&header.commit),
        a.every,
        a.radius,
    );
    std::fs::write(&a.out, &json).map_err(|e| format!("write {}: {e}", a.out))?;
    println!(
        "clip: ticks {from} to {to} of a run that ended at {run_end}{}: {frame_count} frames, {} palette names, {} bytes to {}",
        still_from.map_or_else(String::new, |t| format!(" (still from {t})")),
        d.palette.len(),
        json.len(),
        a.out
    );
    Ok(())
}
