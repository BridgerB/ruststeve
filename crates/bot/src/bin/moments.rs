//! moments: the parity table (brain/ruststeve/design/parity-table.md). The same recorded moments
//! run in real and against the server model, and their outcome classes compared field by field.
//!
//! ```text
//! # on a real server (same seed, peaceful, RCON on), after `capture` wrote the worlds:
//! RUSTSTEVE_RCON_PASSWORD=... cargo run -p bot --bin moments -- real --worlds W --out R
//! # against the model in the same captured worlds:
//! cargo run -p bot --bin moments -- sim --worlds W --out S
//! # the table (exit 1 under the tolerance):
//! cargo run -p bot --bin moments -- compare R S [--tolerance 48] [--report parity.md]
//! ```
//!
//! Shared flags: `--moments config/moments.toml --landings config/landings.toml
//! --config config/race.toml`; real also takes `--host --port --rcon-port --wave 10`.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};

use bot::Script;
use bot::captured::CapturedWorld;
use results::Source;
use results::config::RaceConfig;
use results::parity::{
    EyeOutcome, FramesOutcome, Health, Landings, MobOutcome, Moment, MomentResult, Moments,
    Outcome, compare_within, position_tolerances, render,
};
use world::World;

/// Server ticks a start settles before the script, the same in real and sim (bot::run's).
const SETTLE: u64 = bot::SETTLE_TICKS;
/// The table's stated tolerance: all but 2 of the moments match in every field (48 of issue
/// 08's 50; 78 of 80 with issue 10b's dig and craft rows; 103 of 105 with issue 11a's stone and
/// table rows; 117 of 119 with issue 12a's survival rows; 126 of 128 with 12b's escape rows; 135 of 137 with 13a's smelting rows; 150 of 152 with 14a's bucket rows; 156 of 158 with the sneak rows of client parity; 158 of 160 with its soul sand rows; 162 of 164 with issue 17's enderman rows; 168 of 170 with issue 18's burrow rows; 176 of 178 with issue 19's eye rows; 179 of 181 with its portal room rows, y04 differing until silverfish are modelled; 183 with issue 56's four sprint rows, m00-3 a timing row: docs/problems/sprint.md; 188 with issue 70's five strafe and back rows: docs/problems/strafe.md; 192 with issue 71's four swim rows: docs/problems/swim.md; 196 with issue 72's four climb rows: docs/problems/climb.md; 201 with issue 73's five boat rows: docs/problems/boats.md; 204 with 72b's three scaffolding rows: docs/problems/climb.md; 206 with issue 79's two bed rows: docs/problems/beds.md).
const TOLERANCE: usize = 206;
/// A placed mob that ends farther than this from where it was put moved (it ticked).
const MOB_MOVED: f64 = 0.5;
/// An enderman's creepy flag (`EnderMan.DATA_CREEPY`, entity data 17).
const CREEPY: u8 = 17;
/// Its stared-at flag (`EnderMan.DATA_STARED_AT`, entity data 18).
const STARED: u8 = 18;
/// A living entity's health (`LivingEntity.DATA_HEALTH_ID`, entity data 9).
const HEALTH: u8 = 9;
/// Server ticks between a trace's lines (issue 18: where a placed mob went, over time).
const TRACE_EVERY: u64 = 10;

/// A thrown eye is the bot's when first seen within this of its middle (it spawns there:
/// `EnderEyeItem.use`, the player's `getY(0.5)`; clojurecraft stronghold.clj's seen-within).
const EYE_OWN: f64 = 3.0;
/// The bot's middle over its feet (half the 1.8 box).
const EYE_MIDDLE: f64 = 0.9;
/// A dropped eye's item is first seen within this of the eye's last place (it spawns there with
/// a kick of at most 0.1 sideways and 0.2 up a tick, and the client hears of the eye every 4
/// ticks).
const EYE_DROP_NEAR: f64 = 2.5;
/// An eye's line on the plane passes within this many degrees of the bearing to the stronghold
/// (the plan's 19a.5 bar for y01).
const EYE_LINE_DEG: f64 = 1.0;
/// A dropped eye counts as left behind within this of the bot at the end.
const EYE_LEFT_NEAR: f64 = 32.0;

/// Issue 19's thrown eye, followed through a run by its entity id: every place the bot's world
/// was told of, when it was removed, and how it ended (an item of the eye where it was, or the
/// shatter's level event).
#[derive(Default)]
struct EyeTrack {
    id: Option<i32>,
    samples: Vec<(u64, [f64; 3])>,
    ended: Option<u64>,
    end: Option<&'static str>,
}

fn dist3(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>().sqrt()
}

fn eye_step(w: &World, t: &mut EyeTrack) {
    let Some(body) = w.body else {
        return;
    };
    if t.id.is_none() {
        let mid = [body.pos[0], body.pos[1] + EYE_MIDDLE, body.pos[2]];
        t.id = w
            .entities
            .iter()
            .filter(|(_, e)| e.kind == data::EntityKind::EyeOfEnder && dist3(e.pos, mid) <= EYE_OWN)
            .map(|(id, _)| *id)
            .min();
    }
    let Some(id) = t.id else {
        return;
    };
    match (w.entities.get(&id), t.ended) {
        (Some(e), None) => {
            if t.samples.last().map(|s| s.1) != Some(e.pos) {
                t.samples.push((w.ticks, e.pos));
            }
        }
        (None, None) => t.ended = Some(w.ticks),
        (_, Some(_)) => {}
    }
    let (Some(at), None, Some(&(_, last))) = (t.ended, t.end, t.samples.last()) else {
        return;
    };
    let dropped = w.entities.values().any(|e| {
        e.kind == data::EntityKind::Item
            && e.item().is_some_and(|(k, _)| k == data::ItemKind::EnderEye)
            && dist3(e.pos, last) <= EYE_DROP_NEAR
    });
    let shattered = w.level_events.iter().any(|l| {
        l.id == sim::eye::SHATTER_EVENT
            && l.at_tick + 1 >= at
            && dist3(
                [f64::from(l.pos.0), f64::from(l.pos.1), f64::from(l.pos.2)],
                last,
            ) <= EYE_DROP_NEAR + 1.0
    });
    t.end = match (dropped, shattered) {
        (true, _) => Some("dropped"),
        (false, true) => Some("shattered"),
        (false, false) => None,
    };
}

/// A yaw (0 south, 90 west) from `a` to `b` on the plane, in degrees.
fn yaw_to(a: [f64; 3], b: [f64; 3]) -> f64 {
    (-(b[0] - a[0])).atan2(b[2] - a[2]).to_degrees()
}

/// The signed difference of two yaws, in (-180, 180].
fn yaw_diff(a: f64, b: f64) -> f64 {
    let d = (a - b).rem_euclid(360.0);
    if d > 180.0 { d - 360.0 } else { d }
}

/// A thrown eye's class and its report: the line from where it was first seen (its spawn) to the
/// place on the plane farthest from it (every place an eye takes lies on the one line to its
/// target), against the bearing from the same spawn to the row's stronghold.
fn eye_report(
    w: &World,
    t: &EyeTrack,
    stronghold: (i32, i32),
    fetches: bool,
) -> (EyeOutcome, Vec<String>) {
    let f = |p: [f64; 3]| format!("({:.3} {:.3} {:.3})", p[0], p[1], p[2]);
    let mut lines: Vec<String> = t
        .samples
        .iter()
        .map(|(tick, p)| format!("t {tick} eye {}", f(*p)))
        .collect();
    let first = t.samples.first().copied();
    let far = first.and_then(|(_, a)| {
        t.samples
            .iter()
            .max_by(|x, y| {
                let h = |p: [f64; 3]| (p[0] - a[0]).hypot(p[2] - a[2]);
                h(x.1).total_cmp(&h(y.1))
            })
            .copied()
    });
    let point = [f64::from(stronghold.0), 0.0, f64::from(stronghold.1)];
    let err = match (first, far) {
        (Some((t0, a)), Some((t1, b))) if (b[0] - a[0]).hypot(b[2] - a[2]) > 1.0 => {
            let heading = yaw_to(a, b);
            let bearing = yaw_to(a, point);
            let e = yaw_diff(heading, bearing);
            let flown = (b[0] - a[0]).hypot(b[2] - a[2]);
            let top = t.samples.iter().map(|s| s.1[1]).fold(f64::MIN, f64::max);
            lines.push(format!(
                "eye: spawn {} farthest {} at t {t1} ({} ticks), flew {flown:.3} on the plane, rose {:.3}; heading {heading:.4}, bearing to the stronghold ({}, {}) {bearing:.4}, error {e:.4} degrees, {:.1} blocks off",
                f(a),
                f(b),
                t1 - t0,
                top - a[1],
                stronghold.0,
                stronghold.1,
                (point[0] - a[0]).hypot(point[2] - a[2])
            ));
            Some(e)
        }
        _ => None,
    };
    let left = w.body.is_some_and(|b| {
        w.entities.values().any(|e| {
            !e.dead
                && e.kind == data::EntityKind::Item
                && e.item().is_some_and(|(k, _)| k == data::ItemKind::EnderEye)
                && dist3(e.pos, b.pos) <= EYE_LEFT_NEAR
        })
    });
    lines.push(format!(
        "eye: seen {}, removed at {:?}, end {}, left on the ground at the end {left}, held at the end {}",
        t.id.is_some(),
        t.ended,
        t.end.unwrap_or("unknown"),
        w.inventory
            .slots
            .values()
            .filter(|(k, _)| *k == data::ItemKind::EnderEye)
            .map(|(_, n)| n)
            .sum::<i32>()
    ));
    (
        EyeOutcome {
            seen: t.id.is_some(),
            on_line: err.is_some_and(|e| e.abs() <= EYE_LINE_DEG),
            ended: t.ended.is_some(),
            fetched: fetches.then_some(!left),
        },
        lines,
    )
}

/// A piece of armour's equipment slot, window 0 slot and armour points (vanilla's
/// `ArmorMaterials.IRON`: helmet 2, chestplate 6, leggings 5, boots 2). A carved pumpkin is
/// worn on the head with no armour (issue 80, `brain/game/mc-pumpkin.md`).
fn armor_piece(item: &str) -> Option<(&'static str, usize, f32)> {
    match item {
        "iron_helmet" => Some(("head", 5, 2.0)),
        "carved_pumpkin" => Some(("head", 5, 0.0)),
        "iron_chestplate" => Some(("chest", 6, 6.0)),
        "iron_leggings" => Some(("legs", 7, 5.0)),
        "iron_boots" => Some(("feet", 8, 2.0)),
        // >>> barter (82): vanilla's `ArmorMaterials.GOLD` boots, 1 point; a golden piece worn
        // keeps a piglin neutral (`PiglinAi.isWearingSafeArmor`).
        "golden_boots" => Some(("feet", 8, 1.0)),
        // <<< barter
        _ => None,
    }
}

/// The end portal frames memory holds in the overworld, and their ring's centre (issue 19, y03).
fn frames_outcome(w: &World) -> FramesOutcome {
    let cells: Vec<memory::Cell> = w
        .memory
        .latest_index()
        .iter()
        .filter(|((dim, _), _)| dim == "minecraft:overworld")
        .filter_map(|(_, i)| w.memory.log().get(*i))
        .filter(|s| data::block_of_state(s.state) == Some(data::BlockKind::EndPortalFrame))
        .map(|s| s.pos)
        .collect();
    let span = |f: fn(&memory::Cell) -> i32| {
        let lo = cells.iter().map(f).min()?;
        let hi = cells.iter().map(f).max()?;
        Some((lo + hi).div_euclid(2))
    };
    let centre = match (span(|c| c.0), span(|c| c.1), span(|c| c.2)) {
        (Some(x), Some(y), Some(z)) => Some([x, y, z]),
        _ => None,
    };
    FramesOutcome {
        count: u32::try_from(cells.len()).unwrap_or(u32::MAX),
        centre,
    }
}

/// A block state by name, with properties when the name carries them as a command does
/// (`iron_bars[north=true,south=true]`, issue 20's cage): the kind's default state with each
/// property set.
fn state_named(b: &str) -> Option<u32> {
    let (name, props) = match b.split_once('[') {
        Some((n, rest)) => (n, rest.strip_suffix(']')?),
        None => (b, ""),
    };
    let base = data::BlockKind::from_name(name)?.info()?.default_state;
    props
        .split(',')
        .filter(|p| !p.is_empty())
        .try_fold(base, |st, p| {
            let (k, v) = p.split_once('=')?;
            sim::survival::with_property(st, k.trim(), v.trim())
        })
}

/// A block state as a command names it: `end_portal_frame[eye=true,facing=north]`.
fn state_text(state: u32) -> String {
    let Some(kind) = data::block_of_state(state) else {
        return format!("unknown:{state}");
    };
    let name = kind.name().unwrap_or("unknown");
    let props: Vec<String> = kind
        .info()
        .map(|i| i.properties)
        .unwrap_or_default()
        .iter()
        .filter_map(|p| sim::survival::property(state, p.name).map(|v| format!("{}={v}", p.name)))
        .collect();
    if props.is_empty() {
        name.to_owned()
    } else {
        format!("{name}[{}]", props.join(","))
    }
}

/// Issue 20's End rows (`report`): what the bot's world was told, tick by tick, folded into
/// lines: its health at each change, the hits and blasts on it, its dimension and where it
/// stood after a change, and every crystal, dragon and enderman within 64 (added, its health,
/// an enderman's creepy flag, removed).
#[derive(Default)]
struct Detail {
    lines: Vec<String>,
    health: Option<f32>,
    dimension: Option<String>,
    placed_after_change: bool,
    hits_to: u64,
    hits_seen: usize,
    blasts_seen: usize,
    seen: std::collections::BTreeMap<i32, (data::EntityKind, Option<f32>, bool)>,
    /// The row's watched cells and what each last held (issue 20's e09: when the water came).
    watch: Vec<(i32, i32, i32)>,
    cells: std::collections::BTreeMap<(i32, i32, i32), Option<String>>,
    /// In a fall last tick (e09: the landing's tick).
    falling: bool,
    // >>> barter (82)
    /// Piglins, brutes and item entities within `BARTER_NEAR`, by id, with what was last
    /// printed of them; and every item entity seen there, with its stack.
    barter: std::collections::BTreeMap<i32, String>,
    barter_items: std::collections::BTreeMap<i32, (String, i32)>,
    // <<< barter
}

// >>> barter (82)
/// The barter rows' reach (issue 82, p01 to p03): piglins and the items thrown within 8.
const BARTER_NEAR: f64 = 8.0;

/// A barter row's lines: each piglin and brute within `BARTER_NEAR` when its state changes
/// (aggressive, admiring, baby, its off hand), each item entity there once its stack is known
/// and whenever it enters another cell (named from the bot's feet cell: p04's B, sill, O), and
/// each removed, with who took it (`take_item_entity`'s collector: the bot, a piglin, or none).
fn barter_detail(w: &World, d: &mut Detail) {
    let Some(body) = w.body else {
        return;
    };
    let t = w.ticks;
    let feet = body.pos.map(|v| v.floor() as i32);
    let near = |p: [f64; 3]| {
        (0..3).map(|i| (p[i] - body.pos[i]).powi(2)).sum::<f64>() <= BARTER_NEAR * BARTER_NEAR
    };
    for (id, e) in w.entities.iter().filter(|(_, e)| !e.dead && near(e.pos)) {
        let now = match e.kind {
            data::EntityKind::Piglin | data::EntityKind::PiglinBrute => format!(
                "{:?} aggressive {} admiring {} baby {} off hand {:?} health {:?}",
                e.kind,
                e.aggressive(),
                e.admiring(),
                e.baby(),
                e.equipment.get(&1).and_then(|k| k.name()),
                e.health()
            ),
            data::EntityKind::Item => match e.item() {
                Some((k, n)) => {
                    let name = k.name().unwrap_or("unknown").to_owned();
                    d.barter_items.insert(*id, (name.clone(), n));
                    let c = e.pos.map(|v| v.floor() as i32);
                    format!(
                        "item {name} x{n} in cell from the feet ({} {} {})",
                        c[0] - feet[0],
                        c[1] - feet[1],
                        c[2] - feet[2]
                    )
                }
                None => continue,
            },
            _ => continue,
        };
        if d.barter.get(id) != Some(&now) {
            d.lines.push(format!(
                "t {t} barter {id} {now} at ({:.2} {:.2} {:.2})",
                e.pos[0], e.pos[1], e.pos[2]
            ));
            d.barter.insert(*id, now);
        }
    }
    let gone: Vec<i32> = d
        .barter
        .keys()
        .filter(|id| w.entities.get(id).is_none_or(|e| e.dead))
        .copied()
        .collect();
    for id in gone {
        if let Some(was) = d.barter.remove(&id) {
            let take = w.item_takes.iter().rev().find(|(_, item, _)| *item == id);
            let by = match take {
                _ if !was.starts_with("item ") => String::new(),
                Some((_, _, c)) if Some(*c) == w.player.entity_id => {
                    ", taken by the bot".to_owned()
                }
                Some((_, _, c)) => {
                    format!(", taken by {:?} {c}", w.entities.get(c).map(|e| e.kind))
                }
                None => ", taken by no one".to_owned(),
            };
            d.lines
                .push(format!("t {t} barter {id} removed ({was}){by}"));
        }
    }
}

/// The item entities a barter row saw within `BARTER_NEAR`: how many, and each stack; nothing
/// for a row that saw no piglin and no item there.
fn barter_end(d: &Detail) -> Option<String> {
    if d.barter.is_empty() && d.barter_items.is_empty() {
        return None;
    }
    let stacks: Vec<String> = d
        .barter_items
        .iter()
        .map(|(id, (k, n))| format!("{id} {k} x{n}"))
        .collect();
    Some(format!(
        "end: barter items within {BARTER_NEAR}: {} [{}]",
        stacks.len(),
        stacks.join(", ")
    ))
}
// <<< barter

/// A use sent (issue 20's e09 sweep): from where the body was, which is the position the server
/// last heard (the tick's move goes out after its acts), its fall, the eye over the ground under
/// it against the bucket's 4.5, and where the tick's move then takes it.
fn detail_use(w: &World, d: &mut Detail) {
    let Some(b) = w.body else {
        return;
    };
    let eye = bot::script::ground_under(w, b.pos).map_or_else(
        || "none".to_owned(),
        |g| format!("{:.3}", b.pos[1] + physics::EYE_HEIGHT - g),
    );
    d.lines.push(format!(
        "t {} use_item from y {:.3} vy {:.3} on_ground {} eye over ground {eye} next y {:.3}",
        w.ticks,
        b.pos[1],
        b.vel[1],
        b.on_ground,
        b.pos[1] + b.vel[1]
    ));
}

/// Entities a report follows.
fn reported(k: data::EntityKind) -> bool {
    matches!(
        k,
        data::EntityKind::EndCrystal
            | data::EntityKind::EnderDragon
            | data::EntityKind::Enderman
            | data::EntityKind::Husk
    )
}

fn detail_step(w: &World, d: &mut Detail) {
    barter_detail(w, d); // barter (82)
    let t = w.ticks;
    let f = |p: [f64; 3]| format!("({:.3} {:.3} {:.3})", p[0], p[1], p[2]);
    let dim = w.dimension.as_ref().map(|x| x.name.clone());
    if dim != d.dimension {
        d.lines.push(format!(
            "t {t} dimension {}",
            dim.as_deref().unwrap_or("none")
        ));
        d.placed_after_change = false;
        d.dimension = dim;
    }
    if let (false, Some(b)) = (d.placed_after_change, w.body) {
        d.placed_after_change = true;
        d.lines.push(format!("t {t} body at {}", f(b.pos)));
    }
    if let Some(b) = w.body {
        if !b.on_ground && b.vel[1] < -0.2 {
            d.falling = true;
            d.lines
                .push(format!("t {t} fall y {:.3} vy {:.3}", b.pos[1], b.vel[1]));
        } else if d.falling && b.on_ground {
            d.falling = false;
            d.lines.push(format!(
                "t {t} landed y {:.3} in water {} fall distance {:.2}",
                b.pos[1], b.in_water, b.fall_distance
            ));
        }
    }
    for c in d.watch.clone() {
        let now = w
            .state_at(world::BlockPos::new(c.0, c.1, c.2))
            .map(state_text);
        if d.cells.get(&c) != Some(&now) {
            d.lines.push(format!(
                "t {t} cell ({} {} {}) {}",
                c.0,
                c.1,
                c.2,
                now.as_deref().unwrap_or("unknown")
            ));
            d.cells.insert(c, now);
        }
    }
    if w.player.health != d.health {
        d.lines.push(format!(
            "t {t} health {:?} at {}",
            w.player.health,
            w.body.map_or_else(|| "none".to_owned(), |b| f(b.pos))
        ));
        d.health = w.player.health;
    }
    // Hits are pruned by age: count only those past the last printed tick (several in one
    // tick print together).
    let fresh: Vec<&world::Hit> = w
        .hits
        .iter()
        .filter(|h| h.at_tick > d.hits_to || (h.at_tick == d.hits_to && d.hits_seen == 0))
        .collect();
    for h in &fresh {
        d.lines.push(format!(
            "t {} hit {} cause {:?} direct {:?}",
            h.at_tick, h.damage_type, h.cause, h.direct
        ));
    }
    if let Some(last) = fresh.last() {
        d.hits_to = last.at_tick;
        d.hits_seen = 1;
    }
    for b in w.explosions.iter().skip(d.blasts_seen) {
        d.lines.push(format!(
            "t {} blast at {} knockback {:?}",
            b.at_tick,
            f(b.center),
            b.knockback
        ));
    }
    d.blasts_seen = w.explosions.len();
    let Some(body) = w.body else {
        return;
    };
    let near = |p: [f64; 3]| (0..3).map(|i| (p[i] - body.pos[i]).powi(2)).sum::<f64>() <= 4096.0;
    for (id, e) in w
        .entities
        .iter()
        .filter(|(_, e)| reported(e.kind) && !e.dead && near(e.pos))
    {
        let now = (e.kind, e.health(), flag(e, CREEPY));
        match d.seen.get(id) {
            None => d.lines.push(format!(
                "t {t} added {:?} {id} at {} health {:?} creepy {} yaw {:?}",
                e.kind,
                f(e.pos),
                now.1,
                now.2,
                e.head_yaw
            )),
            Some(was) if *was != now => d.lines.push(format!(
                "t {t} {:?} {id} at {} health {:?} creepy {}",
                e.kind,
                f(e.pos),
                now.1,
                now.2
            )),
            Some(_) => {}
        }
        d.seen.insert(*id, now);
    }
    let gone: Vec<i32> = d
        .seen
        .keys()
        .filter(|id| w.entities.get(id).is_none_or(|e| e.dead))
        .copied()
        .collect();
    for id in gone {
        if let Some((k, _, _)) = d.seen.remove(&id) {
            d.lines.push(format!("t {t} removed {k:?} {id}"));
        }
    }
}

/// A report's last lines: where the bot ended, its health and the watched cells' full states.
fn detail_end(
    w: &World,
    d: &Detail,
    watch: &[(i32, i32, i32)],
    min_health: Option<f32>,
) -> Vec<String> {
    let mut lines = d.lines.clone();
    lines.extend(barter_end(d)); // barter (82)
    lines.push(format!(
        "end: dimension {} at {:?} health {:?} lowest in the script {min_health:?}",
        w.dimension.as_ref().map_or("none", |x| x.name.as_str()),
        w.body.map(|b| b.pos),
        w.player.health
    ));
    lines.extend(watch.iter().map(|&(x, y, z)| {
        format!(
            "end: block ({x} {y} {z}) {}",
            w.state_at(world::BlockPos::new(x, y, z))
                .map_or_else(|| "unknown".to_owned(), state_text)
        )
    }));
    lines
}

/// Whether an entity's boolean data `i` is true.
fn flag(e: &world::Entity, i: u8) -> bool {
    matches!(
        e.metadata.get(&i),
        Some(protocol::metadata::MetaValue::Bool(true))
    )
}

struct Args {
    cmd: String,
    rest: Vec<String>,
    worlds: PathBuf,
    out: PathBuf,
    moments: String,
    landings: String,
    config: String,
    host: String,
    port: u16,
    rcon_port: u16,
    wave: usize,
    tolerance: usize,
    report: Option<PathBuf>,
    /// Run only the rows whose id starts with one of these (issue 20: `--only e01-,e03-`), so a
    /// new row's parity costs minutes, not the table's hour; empty runs every row.
    only: Vec<String>,
}

fn args() -> Result<Args, String> {
    let mut all = std::env::args().skip(1);
    let cmd = all.next().ok_or("usage: moments real|sim|compare ...")?;
    let mut a = Args {
        cmd,
        rest: Vec::new(),
        worlds: PathBuf::from("target/worlds"),
        out: PathBuf::from("target/moments"),
        moments: "config/moments.toml".to_owned(),
        landings: "config/landings.toml".to_owned(),
        config: "config/race.toml".to_owned(),
        host: "127.0.0.1".to_owned(),
        port: 25565,
        rcon_port: 25575,
        wave: 10,
        tolerance: TOLERANCE,
        report: None,
        only: Vec::new(),
    };
    while let Some(flag) = all.next() {
        if !flag.starts_with("--") {
            a.rest.push(flag);
            continue;
        }
        let v = all.next().ok_or_else(|| format!("{flag} needs a value"))?;
        let num = |v: &str| v.parse::<u64>().map_err(|e| format!("{flag}: {e}"));
        match flag.as_str() {
            "--worlds" => a.worlds = PathBuf::from(v),
            "--out" => a.out = PathBuf::from(v),
            "--moments" => a.moments = v,
            "--landings" => a.landings = v,
            "--config" => a.config = v,
            "--host" => a.host = v,
            "--port" => a.port = u16::try_from(num(&v)?).map_err(|e| e.to_string())?,
            "--rcon-port" => a.rcon_port = u16::try_from(num(&v)?).map_err(|e| e.to_string())?,
            "--wave" => a.wave = usize::try_from(num(&v)?).map_err(|e| e.to_string())?,
            "--tolerance" => a.tolerance = usize::try_from(num(&v)?).map_err(|e| e.to_string())?,
            "--report" => a.report = Some(PathBuf::from(v)),
            "--only" => {
                a.only = v
                    .split(',')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned)
                    .collect();
            }
            other => return Err(format!("unknown flag {other}")),
        }
    }
    Ok(a)
}

/// The rows `--only` names (every row when it names none).
fn chosen(a: &Args, mut m: Moments) -> Moments {
    if !a.only.is_empty() {
        m.moment
            .retain(|r| a.only.iter().any(|p| r.id.starts_with(p.as_str())));
    }
    m
}

/// A moment's start: the landing's captured world and the surface position to stand on.
fn start_of(
    a: &Args,
    landings: &Landings,
    m: &Moment,
) -> Result<(CapturedWorld, [f64; 3]), String> {
    let l = landings
        .landing
        .get(m.landing)
        .ok_or_else(|| format!("{}: no landing {}", m.id, m.landing))?;
    let world = CapturedWorld::read(&CapturedWorld::path(&a.worlds, m.landing))?;
    let (x, z) = (l.x + m.dx, l.z + m.dz);
    let model = world.model([0.0; 3])?;
    let y = match m.feet_y {
        Some(y) => f64::from(y),
        None => {
            model
                .surface(x, z)
                .ok_or_else(|| format!("{}: no surface at {x} {z}", m.id))?
                + f64::from(m.lift.unwrap_or(0))
        }
    };
    Ok((world, [f64::from(x) + 0.5, y, f64::from(z) + 0.5]))
}

/// The outcome class of a finished run, from the bot's own world. Health is the lowest the
/// script saw, so when a peaceful heal lands (every 20 ticks) cannot flip it.
fn outcome(
    w: &World,
    teleports_at_script: Option<u64>,
    min_health: Option<f32>,
    watch: &[(i32, i32, i32)],
    mobs: &[(String, [f64; 3])],
) -> Option<Outcome> {
    let at = teleports_at_script?;
    let body = w.body?;
    let health = match (w.death.is_some(), min_health.or(w.player.health)) {
        (true, _) => Health::Dead,
        (false, Some(h)) if h <= 0.0 => Health::Dead,
        (false, Some(h)) if h < 20.0 => Health::Hurt,
        _ => Health::Full,
    };
    let mut inventory: std::collections::BTreeMap<String, i32> = std::collections::BTreeMap::new();
    let name = |k: data::ItemKind| k.name().map_or_else(|| format!("{k:?}"), str::to_owned);
    let held = w
        .inventory
        .slots
        .iter()
        .filter(|(s, _)| **s >= 1)
        .map(|(_, st)| *st)
        .chain(w.inventory.carried);
    // An eye of ender held at the end is the throw's 4 in 5 roll (issue 19): its class is
    // `eye`, not the inventory.
    for (k, n) in held.filter(|(k, _)| !chance_drop(*k) && *k != data::ItemKind::EnderEye) {
        *inventory.entry(name(k)).or_default() += n;
    }
    let grid = w
        .inventory
        .slots
        .iter()
        .filter(|(s, _)| **s <= 4)
        .map(|(_, (_, n))| *n)
        .chain(w.inventory.carried.map(|(_, n)| n))
        .sum();
    Some(Outcome {
        cell: body.pos.map(|v| v.floor() as i32),
        on_ground: body.on_ground,
        in_water: body.in_water,
        corrected: w.session.teleports > at,
        health,
        inventory,
        grid,
        food: w.player.food,
        kills: w.kills,
        blocks: watch
            .iter()
            .map(|&(x, y, z)| {
                w.block_at(world::BlockPos::new(x, y, z))
                    .and_then(data::BlockKind::name)
                    .unwrap_or("unknown")
                    .to_owned()
            })
            .collect(),
        mobs: mobs
            .iter()
            .map(|(kind, at)| mob_outcome(w, kind, *at))
            .collect(),
        eye: None,
        frames: None,
        air: results::parity::air_class(w.player.air),
        arrowed: u32::try_from(
            w.entities
                .values()
                .filter(|e| e.hurts.iter().any(|h| h.by_bot && h.damage_type == "arrow"))
                .count(),
        )
        .unwrap_or(u32::MAX),
        // >>> beds (79)
        asleep: w.player.sleeping.is_some()
            || w.player.pose
                == plan::bed::BedRules::compiled()
                    .ok()
                    .map(|r| r.pose_sleeping),
        bed_said: plan::bed::bed_problem(w, 0),
        // <<< beds (79)
    })
}

/// A placed mob's outcome: the entity of its kind nearest where it was put.
fn mob_outcome(w: &World, kind: &str, at: [f64; 3]) -> MobOutcome {
    let d = |p: [f64; 3]| (0..3).map(|i| (p[i] - at[i]).powi(2)).sum::<f64>().sqrt();
    let found = w
        .entities
        .values()
        .filter(|e| e.kind.name() == Some(kind) && !e.dead)
        .min_by(|a, b| d(a.pos).total_cmp(&d(b.pos)));
    MobOutcome {
        kind: kind.to_owned(),
        seen: found.is_some(),
        moved: found.is_some_and(|e| d(e.pos) > MOB_MOVED),
        creepy: found.is_some_and(|e| flag(e, CREEPY)),
        stared: found.is_some_and(|e| flag(e, STARED)),
        cell: found.map(|e| e.pos.map(|v| v.floor() as i32)),
    }
}

/// One line of a trace: the bot's feet and health, and every enderman and item within 32 (its
/// id, feet, health, creepy and stared flags). Issue 18: a row that fails on the real server
/// says what the enderman did, over time.
fn trace_line(w: &World) -> Option<String> {
    let body = w.body?;
    let near = |p: [f64; 3]| (0..3).map(|i| (p[i] - body.pos[i]).powi(2)).sum::<f64>() <= 1024.0;
    let f = |p: [f64; 3]| format!("({:.2} {:.2} {:.2})", p[0], p[1], p[2]);
    let others: String = w
        .entities
        .iter()
        .filter(|(_, e)| {
            near(e.pos) && matches!(e.kind, data::EntityKind::Enderman | data::EntityKind::Item)
        })
        .map(|(id, e)| {
            let hp = match e.metadata.get(&HEALTH) {
                Some(protocol::metadata::MetaValue::Float(h)) => format!(" hp {h}"),
                _ => String::new(),
            };
            format!(
                " | {:?} {id} {}{hp}{}{}{}",
                e.kind,
                f(e.pos),
                if flag(e, CREEPY) { " creepy" } else { "" },
                if flag(e, STARED) { " stared" } else { "" },
                if e.dead { " dead" } else { "" }
            )
        })
        .collect();
    Some(format!(
        "t {} bot {} hp {:?} look {:.1} {:.1}{others}",
        w.ticks,
        f(body.pos),
        w.player.health,
        w.controls.yaw,
        w.controls.pitch.unwrap_or(w.player.pitch)
    ))
}

/// A placed mob followed through a run by its entity id (issue 18): the first entity of its kind
/// seen within `TRACK_NEAR` of where it was put, and the cells its feet were in at each trace
/// sample. Its class takes the cell it was in most (an enderman at the mouth wanders a step and
/// comes back: the last sample is luck), and never another of its kind (a natural spawn).
struct Track {
    kind: String,
    at: [f64; 3],
    id: Option<i32>,
    cells: std::collections::BTreeMap<[i32; 3], u32>,
}

/// How near where it was put a placed mob is first found.
const TRACK_NEAR: f64 = 32.0;

fn tracks_of(spots: &[(String, [f64; 3])]) -> Vec<Track> {
    spots
        .iter()
        .map(|(kind, at)| Track {
            kind: kind.clone(),
            at: *at,
            id: None,
            cells: std::collections::BTreeMap::new(),
        })
        .collect()
}

fn track_step(w: &World, tracks: &mut [Track]) {
    for t in tracks.iter_mut() {
        let d = |p: [f64; 3]| (0..3).map(|i| (p[i] - t.at[i]).powi(2)).sum::<f64>().sqrt();
        if t.id.is_none() {
            t.id = w
                .entities
                .iter()
                .filter(|(_, e)| {
                    e.kind.name() == Some(t.kind.as_str()) && !e.dead && d(e.pos) <= TRACK_NEAR
                })
                .min_by(|a, b| d(a.1.pos).total_cmp(&d(b.1.pos)))
                .map(|(id, _)| *id);
        }
        if let Some(e) = t.id.and_then(|id| w.entities.get(&id)).filter(|e| !e.dead) {
            *t.cells
                .entry(e.pos.map(|v| (v + 1e-7).floor() as i32))
                .or_default() += 1;
        }
    }
}

/// The placed mobs' outcomes from their tracks, at the run's end.
fn tracked(w: &World, tracks: &[Track]) -> Vec<MobOutcome> {
    tracks
        .iter()
        .map(|t| {
            let d = |p: [f64; 3]| (0..3).map(|i| (p[i] - t.at[i]).powi(2)).sum::<f64>().sqrt();
            let found = t.id.and_then(|id| w.entities.get(&id)).filter(|e| !e.dead);
            let modal = t
                .cells
                .iter()
                .max_by(|a, b| a.1.cmp(b.1).then(b.0.cmp(a.0)))
                .map(|(c, _)| *c);
            MobOutcome {
                kind: t.kind.clone(),
                seen: found.is_some(),
                moved: found.is_some_and(|e| d(e.pos) > MOB_MOVED),
                creepy: found.is_some_and(|e| flag(e, CREEPY)),
                stared: found.is_some_and(|e| flag(e, STARED)),
                cell: found.and(modal),
            }
        })
        .collect()
}

/// A real run's trace, folded from its recording: a line every `TRACE_EVERY` ticks, and the
/// placed mobs' tracks.
fn trace_recording(
    path: &Path,
    tracks: &mut [Track],
    eye: &mut EyeTrack,
    detail: &mut Detail,
) -> Result<Vec<String>, String> {
    let (_, records) = record::Recording::read_all(path)?;
    let mut folder = record::Folder::new();
    let mut lines = Vec::new();
    let mut last = None;
    for rec in &records {
        match rec {
            record::Record::Event(e) => {
                if matches!(e, record::EventRecord::Act(world::Act::UseItem)) {
                    detail_use(&folder.world, detail);
                }
                folder.step(e)?;
            }
            record::Record::Checkpoint {
                event_index, world, ..
            } => {
                folder.take_start(*event_index, world);
            }
            _ => continue,
        }
        eye_step(&folder.world, eye);
        detail_step(&folder.world, detail);
        let t = folder.world.ticks;
        if t.is_multiple_of(TRACE_EVERY) && last != Some(t) {
            last = Some(t);
            lines.extend(trace_line(&folder.world));
            track_step(&folder.world, tracks);
        }
    }
    Ok(lines)
}

/// Where a moment's placed mobs go, absolute: the cell's middle on x and z.
/// The tag a row's walkers carry (issue 76): its id, which a tag allows as it is.
fn walker_tag(id: &str) -> String {
    format!("walk.{id}")
}

/// A walking row's repeating command block (issue 76), two under its feet cell: every tick it
/// moves the row's tagged walkers `step` along +x while any part of them is inside the lane
/// from the first summon's cell to `step × ticks` on (`execute as @e[..., dx=...]`), then they
/// stand. The server runs it only with `--command-blocks true` (the parity workflow's).
/// The block's every run is logged unless the game rule says not (`command_block_output`).
fn walker_block(start: [f64; 3], m: &Moment) -> Vec<String> {
    let Some((step, ticks)) = m.walk else {
        return Vec::new();
    };
    let Some((_, dx, dy, dz)) = m.summon.first() else {
        return Vec::new();
    };
    let (x, y, z) = feet_cell(start);
    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
    let lane = (step * ticks as f64).floor() as i64 - 1;
    let block = format!(
        "setblock {} {} {} minecraft:repeating_command_block{{auto:1b,Command:\"execute as @e[tag={},x={},y={},z={},dx={lane},dy=2,dz=0] at @s run tp @s ~{step} ~ ~\"}}",
        x,
        y - 2,
        z,
        walker_tag(&m.id),
        x + dx,
        y + dy,
        z + dz
    );
    vec!["gamerule command_block_output false".to_owned(), block]
}

fn mob_spots(start: [f64; 3], m: &Moment) -> Vec<(String, [f64; 3])> {
    let (x, y, z) = feet_cell(start);
    m.mobs
        .iter()
        .map(|(e, dx, dy, dz)| {
            (
                e.clone(),
                [
                    f64::from(x + dx) + 0.5,
                    f64::from(y + dy),
                    f64::from(z + dz) + 0.5,
                ],
            )
        })
        .collect()
}

/// Whether some block drops this item only by chance (a sapling from leaves, a seed from grass,
/// flint from gravel): the model's roll is its own seeded one, never vanilla's, and the trees a
/// fresh server grows on the same seed differ from run to run, so such an item is not part of
/// the inventory class. An item a recipe makes (sticks: a dead bush drops them by chance) stays
/// in: the craft rows count it (issue 11a found sticks left out).
fn chance_drop(k: data::ItemKind) -> bool {
    let crafted = data::generated::recipes::RECIPES
        .iter()
        .any(|r| r.result == k);
    !crafted
        && data::generated::loot::BLOCK_DROPS
            .iter()
            .flat_map(|b| b.tries)
            .any(|d| d.item == k && d.chance < 1.0)
}

/// A moment's watched cells, absolute.
fn watched(start: [f64; 3], m: &Moment) -> Vec<(i32, i32, i32)> {
    let (x, y, z) = feet_cell(start);
    m.watch
        .iter()
        .map(|(dx, dy, dz)| (x + dx, y + dy, z + dz))
        .collect()
}

/// The block cell the feet of a start stand in.
fn feet_cell(start: [f64; 3]) -> (i32, i32, i32) {
    (
        start[0].floor() as i32,
        (start[1] + 0.01).floor() as i32,
        start[2].floor() as i32,
    )
}

/// A moment's `give` (`oak_log 1`) as a stack.
fn give_of(g: &str) -> Option<(data::ItemKind, i32)> {
    let (item, count) = g.split_once(' ')?;
    Some((data::ItemKind::from_name(item)?, count.parse().ok()?))
}

/// A fetch row's script walks back to its start once the eye is fetched (issue 19: where the
/// walk to the drop stops is the server's roll).
fn homed(s: Option<Script>, start: [f64; 3]) -> Option<Script> {
    match s {
        Some(Script::Fetch { at, .. }) => {
            let (x, y, z) = feet_cell(start);
            Some(Script::Fetch {
                at,
                home: Some([x, y, z]),
            })
        }
        other => other,
    }
}

/// A row's script, or the planner's aim for a `plan:<aim>` row (issue 12b: the escape rows run
/// the planner with `plan:hold`, the always-rows only).
fn script_or_aim(m: &Moment) -> Result<(Option<Script>, Option<plan::Aim>), String> {
    if let Some(aim) = m.script.strip_prefix("plan:") {
        let a = plan::Aim::parse(aim).ok_or_else(|| format!("{}: no aim {aim}", m.id))?;
        return Ok((None, Some(a)));
    }
    Script::parse(&m.script)
        .map(|s| (Some(s), None))
        .ok_or_else(|| format!("{}: no script {}", m.id, m.script))
}

/// A row's trace beside its result, `<id>.<tag>.trace.txt`.
fn write_trace(out: &Path, id: &str, tag: &str, lines: &[String]) -> Result<(), String> {
    std::fs::write(
        out.join(format!("{id}.{tag}.trace.txt")),
        lines.join("\n") + "\n",
    )
    .map_err(|e| e.to_string())
}

fn save(out: &Path, r: &MomentResult) -> Result<(), String> {
    let tag = match r.source {
        Source::Real => "real",
        Source::Sim => "sim",
    };
    results::write(&out.join(format!("{}.{tag}.rsm", r.moment)), r)
}

fn real(a: &Args) -> Result<(), String> {
    let moments = chosen(a, Moments::read(&a.moments)?);
    let landings = Landings::read(&a.landings)?;
    let password =
        std::env::var("RUSTSTEVE_RCON_PASSWORD").map_err(|_| "set RUSTSTEVE_RCON_PASSWORD")?;
    let nonce = bot::now_ms() & 0xffff;
    std::fs::create_dir_all(&a.out).map_err(|e| e.to_string())?;
    // The peaceful rows first, then those with a difficulty, the server's set for them by RCON
    // and put back after (issue 17: endermen are removed on peaceful).
    // Rows with a time of day (issue 79) run last, each alone: the clock is the level's, so a
    // row at night must not share it, and one sleeper among several players skips no night.
    let (timed, untimed): (Vec<Moment>, Vec<Moment>) = moments
        .moment
        .iter()
        .cloned()
        .partition(|m| m.time.is_some());
    let (plain, hard): (Vec<Moment>, Vec<Moment>) =
        untimed.into_iter().partition(|m| m.difficulty.is_none());
    let rcon_addr = format!("{}:{}", a.host, a.rcon_port);
    let groups = [(None, plain), (Some("normal"), hard)];
    let mut w = 0;
    for (difficulty, rows) in &groups {
        if rows.is_empty() {
            continue;
        }
        if let Some(d) = difficulty {
            let mut r = rcon::Rcon::connect(&rcon_addr, &password)?;
            println!(
                "moments real: difficulty {d}: {}",
                r.command(&format!("difficulty {d}"))?
            );
        }
        real_waves(a, &landings, rows, &password, nonce, &mut w)?;
        if difficulty.is_some() {
            let mut r = rcon::Rcon::connect(&rcon_addr, &password)?;
            r.command("difficulty peaceful")?;
        }
    }
    for m in &timed {
        let mut r = rcon::Rcon::connect(&rcon_addr, &password)?;
        let d = m.difficulty.as_deref().unwrap_or("peaceful");
        println!(
            "moments real: {}: difficulty {d}: {}; time {:?}: {}",
            m.id,
            r.command(&format!("difficulty {d}"))?,
            m.time,
            r.command(&format!("time set {}", m.time.unwrap_or(0)))?
        );
        drop(r);
        real_waves(
            a,
            &landings,
            std::slice::from_ref(m),
            &password,
            nonce,
            &mut w,
        )?;
        let mut r = rcon::Rcon::connect(&rcon_addr, &password)?;
        r.command("difficulty peaceful")?;
    }
    Ok(())
}

/// The real side's waves of `rows`, numbered on from `w`.
fn real_waves(
    a: &Args,
    landings: &Landings,
    rows: &[Moment],
    password: &str,
    nonce: u64,
    w: &mut usize,
) -> Result<(), String> {
    for wave in rows.chunks(a.wave.max(1)) {
        let w = {
            let n = *w;
            *w += 1;
            n
        };
        println!("moments real: wave {w}, {} moments", wave.len());
        let mut handles = Vec::new();
        for (i, m) in wave.iter().enumerate() {
            let (_, start) = start_of(a, landings, m)?;
            let (script, aim) = script_or_aim(m)?;
            let script = homed(script, start);
            // A fresh player per run: the server saves a player's place, health and effects by
            // name, so a reused name would start where the last run left it.
            let name = format!("rs-m{:02}-{:04x}", w * a.wave + i, nonce);
            let rcon_addr = format!("{}:{}", a.host, a.rcon_port);
            let password = password.to_owned();
            // A lifted start (issue 20) is first stood on the ground under it, so the chunk loads
            // for the row's `fill` and the bot does not fall before its pillar is laid; the
            // last command lifts it onto the pillar.
            let ground = start[1] - f64::from(m.lift.unwrap_or(0));
            let tp = format!("tp {name} {} {ground} {}", start[0], start[2]);
            let lifted = m
                .lift
                .map(|_| format!("tp {name} {} {} {}", start[0], start[1], start[2]));
            // The model has no air supply yet (issue 12, survival): a real bot waiting under
            // water for its chunks would drown on a clock the model does not keep, so the real
            // side breathes. Stated in the report; drowning joins the table with issue 12.
            let breathe = format!("effect give {name} minecraft:water_breathing 600 0 true");
            let breathe_on = m.breathe;
            let gives: Vec<String> = m
                .give
                .iter()
                .map(|g| format!("give {name} minecraft:{g}"))
                .chain(m.fill.iter().map(|(b, x1, y1, z1, x2, y2, z2)| {
                    let (x, y, z) = feet_cell(start);
                    format!(
                        "fill {} {} {} {} {} {} minecraft:{b}",
                        x + x1,
                        y + y1,
                        z + z1,
                        x + x2,
                        y + y2,
                        z + z2
                    )
                }))
                .chain(m.set.iter().map(|(b, dx, dy, dz)| {
                    let (x, y, z) = feet_cell(start);
                    format!("setblock {} {} {} minecraft:{b}", x + dx, y + dy, z + dz)
                }))
                .chain(m.armor.iter().filter_map(|item| {
                    armor_piece(item).map(|(slot, _, _)| {
                        format!("item replace entity {name} armor.{slot} with minecraft:{item}")
                    })
                }))
                .chain(m.effects.iter().map(|(e, secs, amp)| {
                    format!("effect give {name} minecraft:{e} {secs} {amp} true")
                }))
                .chain(m.summon.iter().map(|(e, dx, dy, dz)| {
                    let (x, y, z) = feet_cell(start);
                    let mut more = m
                        .summon_nbt
                        .as_deref()
                        .map_or_else(String::new, |n| format!(",{n}"));
                    // A walker is tagged for its command block (issue 76).
                    if m.walk.is_some() {
                        more.push_str(&format!(",Tags:[\"{}\"]", walker_tag(&m.id)));
                    }
                    // A row's own NoAI wins (issue 20: a dragon with no AI never moves its
                    // parts, parity 45864998071).
                    let ai = if more.contains("NoAI") { "" } else { "NoAI:1b," };
                    let (px, py, pz) = (
                        f64::from(x + dx) + 0.5,
                        y + dy,
                        f64::from(z + dz) + 0.5,
                    );
                    let summon = format!(
                        "summon minecraft:{e} {px} {py} {pz} {{{ai}DeathLootTable:\"minecraft:empty\",PersistenceRequired:1b,Silent:1b{more}}}"
                    );
                    // One boat a row (issue 73): parity 46979771364 summoned seven for five.
                    if e.ends_with("_boat") {
                        format!(
                            "execute positioned {px} {py} {pz} unless entity @e[type=minecraft:{e},distance=..4] run {summon}"
                        )
                    } else {
                        summon
                    }
                }))
                .chain(walker_block(start, m))
                .chain(mob_spots(start, m).into_iter().map(|(e, p)| {
                    // With its AI: kept, no loot unless the row keeps it (issue 17; 18's pearls).
                    let loot = if m.loot {
                        ""
                    } else {
                        "DeathLootTable:\"minecraft:empty\","
                    };
                    format!(
                        "summon minecraft:{e} {} {} {} {{{loot}PersistenceRequired:1b}}",
                        p[0], p[1], p[2]
                    )
                }))
                .chain(m.items.iter().map(|(item, dx, dy, dz)| {
                    let (x, y, z) = feet_cell(start);
                    format!(
                        "summon minecraft:item {} {} {} {{Item:{{id:\"minecraft:{item}\",count:1}},PickupDelay:0s}}",
                        f64::from(x + dx) + 0.5,
                        y + dy,
                        f64::from(z + dz) + 0.5
                    )
                }))
                .chain(lifted)
                .collect();
            let opts = bot::Opts {
                host: a.host.clone(),
                port: a.port,
                name: name.clone(),
                record: Some(a.out.join(format!("{}.real.rsr", m.id))),
                script,
                script_ticks: Some(m.ticks),
                aim,
                cap_ticks: None,
                deadline: Some(Instant::now() + Duration::from_secs(300)),
                start: Some(Box::new(move || {
                    let mut r = rcon::Rcon::connect(&rcon_addr, &password)?;
                    if breathe_on {
                        r.command(&breathe)?;
                    }
                    r.command(&tp)?;
                    // A setblock right after the teleport can land before the chunk loads
                    // ("That position is not loaded") and do nothing: try again until it does.
                    gives.iter().try_for_each(|g| {
                        for _ in 0..80 {
                            let reply = r.command(g)?;
                            // A summon into a chunk not loaded yet says "Invalid position". A fill is
                            // done only when the server says it filled ("Successfully filled", "No
                            // blocks were filled"): issue 18's e05 once ran with no arena built.
                            let filled = !g.starts_with("fill ") || reply.contains("filled");
                            if filled
                                && !reply.contains("not loaded")
                                && !reply.contains("Invalid position")
                            {
                                return Ok(());
                            }
                            std::thread::sleep(Duration::from_millis(250));
                        }
                        Err(format!("{g}: never loaded"))
                    })
                })),
                verbose: false,
                relay: None,
                run_id: "parity".to_owned(),
                lane: 0,
                start_name: m.id.clone(),
                case_path: String::new(),
                model: None,
                hold_after_aim: false,
                until: None,
                revive: false,
                memory: None,
                on_stage: None,
                no_progress_ticks: None,
                snapshot_at: None,
                eyes: None,
                seed: None,   // >>> lane seed (gen): the clock, as before
                resume: None, // exact resume (repro-snap): a fresh run
                roll: None,   // prewall (repro-snap): no rolling captures
                progress: None,
            };
            let id = m.id.clone();
            let watch = watched(start, m);
            let mobs = mob_spots(start, m);
            let traced = !m.mobs.is_empty()
                || !m.items.is_empty()
                || m.stronghold.is_some()
                || m.frames
                || m.report;
            let report_row = m.report;
            let eye_row = m.stronghold.map(|s| (s, m.script.starts_with("fetch:")));
            let frames_row = m.frames;
            handles.push((
                id,
                watch,
                mobs,
                traced,
                eye_row,
                frames_row,
                report_row,
                std::thread::spawn(move || bot::run(opts)),
            ));
            std::thread::sleep(Duration::from_millis(500));
        }
        for (id, watch, mobs, traced, eye_row, frames_row, report_row, h) in handles {
            let trace_id = id.clone();
            let r = match h.join() {
                Ok(Ok(o)) => MomentResult {
                    moment: id,
                    source: Source::Real,
                    commit: record::COMMIT.to_owned(),
                    outcome: {
                        let mut class = outcome(
                            &o.world,
                            o.teleports_at_script,
                            o.min_health_in_script,
                            &watch,
                            &mobs,
                        );
                        if traced {
                            let rsr = a.out.join(format!("{trace_id}.real.rsr"));
                            let mut tracks = tracks_of(&mobs);
                            let mut eye = EyeTrack::default();
                            let mut detail = Detail {
                                watch: watch.clone(),
                                ..Detail::default()
                            };
                            let text = trace_recording(&rsr, &mut tracks, &mut eye, &mut detail)
                                .unwrap_or_else(|e| vec![format!("no trace: {e}")]);
                            write_trace(&a.out, &trace_id, "real", &text)?;
                            if report_row {
                                let lines =
                                    detail_end(&o.world, &detail, &watch, o.min_health_in_script);
                                write_trace(&a.out, &trace_id, "real.end", &lines)?;
                            }
                            if let Some(c) = class.as_mut() {
                                c.mobs = tracked(&o.world, &tracks);
                            }
                            if frames_row && let Some(c) = class.as_mut() {
                                c.frames = Some(frames_outcome(&o.world));
                            }
                            if let Some((at, fetches)) = eye_row {
                                let (e, lines) = eye_report(&o.world, &eye, at, fetches);
                                write_trace(&a.out, &trace_id, "real.eye", &lines)?;
                                if let Some(c) = class.as_mut() {
                                    c.eye = Some(e);
                                }
                            }
                        }
                        class
                    },
                    corrections: o
                        .teleports_at_script
                        .map_or(0, |t| o.world.session.teleports.saturating_sub(t)),
                    ending: o.ending.name().to_owned(),
                    notes: ledger_notes(&o.ledger),
                    final_pos: o.world.body.map(|b| b.pos),
                },
                Ok(Err(e)) => MomentResult {
                    moment: id,
                    source: Source::Real,
                    commit: record::COMMIT.to_owned(),
                    outcome: None,
                    corrections: 0,
                    ending: format!("never connected: {e}"),
                    notes: Vec::new(),
                    final_pos: None,
                },
                Err(_) => return Err("a bot thread panicked".to_owned()),
            };
            save(&a.out, &r)?;
        }
    }
    Ok(())
}

fn sim(a: &Args) -> Result<(), String> {
    let moments = chosen(a, Moments::read(&a.moments)?);
    let landings = Landings::read(&a.landings)?;
    let (race, _) = RaceConfig::read(&a.config)?;
    let config = sim::Config {
        view_distance: i32::try_from(race.server.view_distance).map_err(|e| e.to_string())?,
        simulation_distance: i32::try_from(race.server.simulation_distance)
            .map_err(|e| e.to_string())?,
        // The parity server runs peaceful (parity.yml): mobs join the table with issue 12.
        peaceful: true,
    };
    std::fs::create_dir_all(&a.out).map_err(|e| e.to_string())?;
    let table = std::sync::Arc::new(bot::goals_table("config/goals.toml")?);
    for (i, m) in moments.moment.iter().enumerate() {
        let (captured, start) = start_of(a, &landings, m)?;
        let (script, aim) = script_or_aim(m)?;
        let script = homed(script, start);
        let mut world = captured.model(start)?;
        let state_of = |b: &str| state_named(b).ok_or_else(|| format!("{}: no block {b}", m.id));
        for (b, x1, y1, z1, x2, y2, z2) in &m.fill {
            let (x, y, z) = feet_cell(start);
            let state = state_of(b)?;
            for (cx, cy, cz) in (*x1.min(x2)..=*x1.max(x2)).flat_map(|cx| {
                (*y1.min(y2)..=*y1.max(y2))
                    .flat_map(move |cy| (*z1.min(z2)..=*z1.max(z2)).map(move |cz| (cx, cy, cz)))
            }) {
                world
                    .set_block(x + cx, y + cy, z + cz, state)
                    .map_err(|e| e.to_string())?;
            }
        }
        for (b, dx, dy, dz) in &m.set {
            let (x, y, z) = feet_cell(start);
            let state = state_of(b)?;
            world
                .set_block(x + dx, y + dy, z + dz, state)
                .map_err(|e| e.to_string())?;
        }
        // A row with a difficulty runs off peaceful (issue 17).
        let config = sim::Config {
            peaceful: m.difficulty.is_none(),
            ..config
        };
        let mut model = sim::Sim::new(config, world).seeded(i as u64 + 1);
        // The row's time of day (issue 79): the model's clock from the join.
        if let Some(t) = m.time {
            model.day_time = t;
        }
        if let Some((x, z)) = m.stronghold {
            // A chunk's lower corner, as `locate` names it (issue 19): y 0.
            model = model.with_stronghold([f64::from(x), 0.0, f64::from(z)]);
        }
        for g in &m.give {
            model
                .survival
                .give(give_of(g).ok_or_else(|| format!("{}: give {g}", m.id))?);
        }
        model.survival.life.water_breathing = m.breathe;
        for item in &m.armor {
            let (_, slot, points) =
                armor_piece(item).ok_or_else(|| format!("{}: no armour {item}", m.id))?;
            let kind = data::ItemKind::from_name(item)
                .ok_or_else(|| format!("{}: no item {item}", m.id))?;
            if let Some(s) = model.survival.slots.get_mut(slot) {
                *s = Some((kind, 1));
            }
            model.survival.life.armor += points;
        }
        for (e, secs, amp) in &m.effects {
            match e.as_str() {
                "hunger" => model.survival.life.hunger = Some((secs * 20, *amp)),
                "fire_resistance" => model.survival.life.fire_resistance = true,
                other => return Err(format!("{}: the model has no effect {other}", m.id)),
            }
        }
        for (e, dx, dy, dz) in &m.summon {
            let (x, y, z) = feet_cell(start);
            let kind = data::generated::entities::ENTITY_NAMES
                .iter()
                .position(|n| n == e)
                .and_then(|i| u32::try_from(i).ok())
                .map(data::EntityKind::from_id)
                .ok_or_else(|| format!("{}: no entity {e}", m.id))?;
            // Boats are the model's own (issue 73).
            if world::is_boat(kind) {
                let at = [
                    f64::from(x + dx) + 0.5,
                    f64::from(y + dy),
                    f64::from(z + dz) + 0.5,
                ];
                model.summon_boat(kind, at, 0.0);
                continue;
            }
            let id = model.summon(
                kind,
                [
                    f64::from(x + dx) + 0.5,
                    f64::from(y + dy),
                    f64::from(z + dz) + 0.5,
                ],
            );
            // Summoned with no loot, as the real side's `DeathLootTable:"minecraft:empty"`.
            if let Some(m) = model.survival.life.mobs.get_mut(&id) {
                m.loot = false;
            }
            // The real side's command block, a step a tick (issue 76).
            if let Some((step, ticks)) = m.walk {
                model.walk(id, [step, 0.0, 0.0], ticks);
            }
        }
        for (e, p) in mob_spots(start, m) {
            match e.as_str() {
                "enderman" => {
                    let id = model.summon_enderman(p);
                    if let Some(mob) = model.survival.life.mobs.get_mut(&id) {
                        mob.loot = m.loot;
                    }
                }
                other => return Err(format!("{}: the model places no {other} with its AI", m.id)),
            }
        }
        for (item, dx, dy, dz) in &m.items {
            let (x, y, z) = feet_cell(start);
            let kind = data::ItemKind::from_name(item)
                .ok_or_else(|| format!("{}: no item {item}", m.id))?;
            model.place_item(
                (kind, 1),
                [
                    f64::from(x + dx) + 0.5,
                    f64::from(y + dy),
                    f64::from(z + dz) + 0.5,
                ],
            );
        }
        let traced = !m.mobs.is_empty() || !m.items.is_empty() || m.stronghold.is_some();
        let mut eye = EyeTrack::default();
        let mut detail = Detail {
            watch: watched(start, m),
            ..Detail::default()
        };
        let mut trace = Vec::new();
        let mut tracks = tracks_of(&mob_spots(start, m));
        let mut planner = aim.map(|a| plan::Plan::with_table(a, table.clone()));
        // Every planner note, for the row's `notes` (issue 77): the plan keeps only its last 64.
        let (mut notes, mut notes_seen) = (Vec::new(), 0);
        let run = bot::lockstep::run_acting(
            model,
            &format!("rs-m{i:02}"),
            i as u64 + 1,
            SETTLE + m.ticks,
            SETTLE,
            |w, t| {
                if m.stronghold.is_some() {
                    eye_step(w, &mut eye);
                }
                if m.report {
                    detail_step(w, &mut detail);
                }
                if traced && w.ticks.is_multiple_of(TRACE_EVERY) {
                    trace.extend(trace_line(w));
                    track_step(w, &mut tracks);
                }
                let (c, acts) = match (&mut planner, script) {
                    (Some(p), _) => {
                        let c = p.step(w);
                        notes.extend(p.events_since(notes_seen).iter().map(|e| e.what.clone()));
                        notes_seen = p.event_count;
                        (c, p.take_acts())
                    }
                    (None, Some(s)) => (s.steer(t, w), s.acts(t, w)),
                    (None, None) => (physics::Controls::default(), Vec::new()),
                };
                if m.report && acts.contains(&world::Act::UseItem) {
                    detail_use(w, &mut detail);
                }
                (c, acts)
            },
        );
        if traced {
            write_trace(&a.out, &m.id, "sim", &trace)?;
        }
        if m.report {
            let lines = detail_end(
                &run.world,
                &detail,
                &watched(start, m),
                run.min_health_in_script,
            );
            write_trace(&a.out, &m.id, "sim.end", &lines)?;
        }
        let eye_class = match m.stronghold {
            Some(at) => {
                let (e, lines) = eye_report(&run.world, &eye, at, m.script.starts_with("fetch:"));
                write_trace(&a.out, &m.id, "sim.eye", &lines)?;
                Some(e)
            }
            None => None,
        };
        let r = MomentResult {
            moment: m.id.clone(),
            source: Source::Sim,
            commit: record::COMMIT.to_owned(),
            outcome: outcome(
                &run.world,
                run.teleports_at_script,
                run.min_health_in_script,
                &watched(start, m),
                &mob_spots(start, m),
            )
            .map(|mut c| {
                if traced {
                    c.mobs = tracked(&run.world, &tracks);
                }
                c.eye = eye_class;
                if m.frames {
                    c.frames = Some(frames_outcome(&run.world));
                }
                c
            }),
            corrections: run
                .teleports_at_script
                .map_or(0, |t| run.world.session.teleports.saturating_sub(t)),
            ending: if run.died { "death" } else { "cap" }.to_owned(),
            notes,
            final_pos: run.world.body.map(|b| b.pos),
        };
        save(&a.out, &r)?;
    }
    println!("moments sim: {} moments", moments.moment.len());
    Ok(())
}

/// The planner's notes of a run's ledger, in order (`what` only).
fn ledger_notes(ledger: &[plan::TaskRecord]) -> Vec<String> {
    ledger
        .iter()
        .filter_map(|r| {
            if let plan::TaskRecord::Note { what, .. } = r {
                Some(what.clone())
            } else {
                None
            }
        })
        .collect()
}

fn read_dir(dir: &Path) -> Result<Vec<MomentResult>, String> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .flatten()
    {
        let p = e.path();
        if p.extension().is_some_and(|x| x == "rsm") {
            out.push(results::read::<MomentResult>(&p)?);
        }
    }
    Ok(out)
}

fn compare_cmd(a: &Args) -> Result<bool, String> {
    let [real_dir, sim_dir] = a.rest.as_slice() else {
        return Err("compare <real dir> <sim dir>".to_owned());
    };
    // The rows with a position tolerance compare where the bodies ended too (issue 56).
    let within = position_tolerances(&Moments::read(&a.moments)?);
    let rows = compare_within(
        &read_dir(Path::new(real_dir))?,
        &read_dir(Path::new(sim_dir))?,
        &within,
    );
    let (mut text, pass) = render(&rows, a.tolerance);
    // A row's `notes` (issue 77): each ledger line fired as often as asked, on both sides.
    let asked = Moments::read(&a.moments)?.moment;
    let all: Vec<MomentResult> = [real_dir, sim_dir]
        .iter()
        .map(|d| read_dir(Path::new(d)))
        .collect::<Result<Vec<_>, _>>()?
        .concat();
    // barter (82): a filtered run (`--only`) checks only the rows it ran; unfiltered, every row
    let asked: Vec<_> = asked
        .into_iter()
        .filter(|m| a.only.is_empty() || all.iter().any(|r| r.moment == m.id))
        .collect();
    let misses = results::parity_notes::check(&asked, &all);
    let with = asked
        .iter()
        .filter(|m| !m.notes.is_empty() && all.iter().any(|r| r.moment == m.id))
        .count();
    text.push_str(&results::parity_notes::render(&misses, with));
    let pass = pass && misses.is_empty();
    print!("{text}");
    if let Some(p) = &a.report {
        std::fs::write(p, &text).map_err(|e| e.to_string())?;
    }
    Ok(pass)
}

fn main() -> ExitCode {
    let a = match args() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("moments: {e}");
            return ExitCode::FAILURE;
        }
    };
    let r = match a.cmd.as_str() {
        "real" => real(&a).map(|()| true),
        "sim" => sim(&a).map(|()| true),
        "compare" => compare_cmd(&a),
        other => Err(format!("no command {other}: real, sim, compare")),
    };
    match r {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("moments: {e}");
            ExitCode::FAILURE
        }
    }
}

// >>> barter (82): the compare's notes check on a filtered run.
#[cfg(test)]
mod compare_tests {
    use super::*;

    /// A fresh directory under the system's temp, named for the test.
    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("moments-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        for sub in ["real", "sim"] {
            let _ = std::fs::create_dir_all(d.join(sub));
        }
        d
    }

    /// Two rows that each want one "trip done" note.
    const TABLE: &str = r#"
[[moment]]
id = "a-row"
landing = 0
dx = 0
dz = 0
script = "still"
ticks = 1
notes = [["trip done", 1]]

[[moment]]
id = "b-row"
landing = 0
dx = 0
dz = 6
script = "still"
ticks = 1
notes = [["trip done", 1]]
"#;

    fn result(moment: &str, source: Source, notes: &[&str]) -> MomentResult {
        MomentResult {
            moment: moment.to_owned(),
            source,
            commit: "test".to_owned(),
            outcome: None,
            corrections: 0,
            ending: "script done".to_owned(),
            notes: notes.iter().map(|n| (*n).to_owned()).collect(),
            final_pos: None,
        }
    }

    /// The compare over `d`, with `a-row`'s results on both sides holding `notes`.
    fn compare_a(d: &Path, notes: &[&str], only: &[&str]) -> Result<bool, String> {
        let table = d.join("moments.toml");
        std::fs::write(&table, TABLE).map_err(|e| e.to_string())?;
        for (sub, side) in [("real", Source::Real), ("sim", Source::Sim)] {
            results::write(
                &d.join(sub).join(format!("a-row.{sub}.rsm")),
                &result("a-row", side, notes),
            )?;
        }
        let a = Args {
            cmd: "compare".to_owned(),
            rest: vec![
                d.join("real").display().to_string(),
                d.join("sim").display().to_string(),
            ],
            worlds: PathBuf::new(),
            out: PathBuf::new(),
            moments: table.display().to_string(),
            landings: String::new(),
            config: String::new(),
            host: String::new(),
            port: 0,
            rcon_port: 0,
            wave: 1,
            tolerance: 0,
            report: None,
            only: only.iter().map(|o| (*o).to_owned()).collect(),
        };
        compare_cmd(&a)
    }

    /// A run of `a-row` alone (`--only a-`) does not fail on `b-row`, which never ran.
    #[test]
    fn a_filtered_compare_skips_the_rows_it_did_not_run() {
        let d = dir("filtered");
        assert_eq!(compare_a(&d, &["trip done: 3 stacks"], &["a-"]), Ok(true));
        let _ = std::fs::remove_dir_all(&d);
    }

    /// A row that ran and whose notes are missing still fails the compare.
    #[test]
    fn a_row_that_ran_without_its_notes_still_fails() {
        let d = dir("missing");
        assert_eq!(compare_a(&d, &[], &[]), Ok(false));
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Unfiltered, a row with no result at all (a crashed row: `b-row` here) stays red.
    #[test]
    fn an_unfiltered_compare_fails_a_row_with_no_result() {
        let d = dir("unrun");
        assert_eq!(compare_a(&d, &["trip done: 3 stacks"], &[]), Ok(false));
        let _ = std::fs::remove_dir_all(&d);
    }
}
// <<< barter
