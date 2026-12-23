//! Leave the deep dark when a warden is called (issue #201, docs/problems/warden.md). The warden
//! is blind and tracks vibrations: steps and digs. A shrieker set off calls it, and a bot that
//! digs on beside it is found (race 47778094173 rs-l06-b04: a shriek at 7 blocks at tick 55,380,
//! "warden nearby close" at 10 by 55,460; it tunnelled on ten more stairs tasks, and a sonic boom
//! killed it at 60,380). What is heard is what a player hears: a sound's place, never X-ray.

use world::World;

use crate::path::Cell;

/// How long a warden sound or a shriek keeps the bot leaving: vanilla's warden digs back down
/// after 60 seconds (1,200 ticks) with nothing detected (the Minecraft wiki's Warden page,
/// "Digging"), so a sound older than that may be a warden already gone.
pub const ALARM_TICKS: u64 = 1200;

/// How near the sound must be: twice a warden's vibration hearing (16 blocks, a sculk sensor's
/// range doubled for the warden's own listener), so a warden that may still reach the bot's
/// steps is left, and one heard far off is not.
pub const ALARM_RANGE: f64 = 32.0;

/// The reason the stairs up carry in the ledger.
pub const WARDEN_WHY: &str = "a warden called: up and out of the deep dark";

/// What raised the alarm: its tick, where, how far from the body, and its name.
#[derive(Clone, Debug, PartialEq)]
pub struct Alarm {
    pub at_tick: u64,
    pub pos: [f64; 3],
    pub distance: f64,
    pub name: String,
}

/// The warden's own sounds and a shrieker's. Not a sculk sensor's: a sensor only wakes a shrieker,
/// and race 47869359016 (#201's snapshot, sensors in the alarm) left 125 times on clicks alone,
/// with no warden or shriek heard in any of its 8 bots, and two bots spent the cap on the climbs.
fn warden_sound(name: &str) -> bool {
    name.starts_with("entity.warden.") || name.starts_with("block.sculk_shrieker.")
}

/// The newest warden sound or shriek heard within `ALARM_RANGE` of `body` and `ALARM_TICKS` of
/// `tick`, if any.
pub fn alarm(w: &World, body: [f64; 3], tick: u64) -> Option<Alarm> {
    let fresh = |at: u64| tick.saturating_sub(at) <= ALARM_TICKS;
    let dist = |p: [f64; 3]| (0..3).map(|i| (p[i] - body[i]).powi(2)).sum::<f64>().sqrt();
    let sounds = w.sounds.iter().filter_map(|h| {
        let pos = h.pos?;
        (fresh(h.at_tick) && warden_sound(&h.name)).then(|| Alarm {
            at_tick: h.at_tick,
            pos,
            distance: dist(pos),
            name: h.name.clone(),
        })
    });
    let events = w.level_events.iter().filter_map(|e| {
        let name = e.name.as_deref()?;
        let pos = [
            f64::from(e.pos.0) + 0.5,
            f64::from(e.pos.1) + 0.5,
            f64::from(e.pos.2) + 0.5,
        ];
        (fresh(e.at_tick) && name.contains("sculk_shriek")).then(|| Alarm {
            at_tick: e.at_tick,
            pos,
            distance: dist(pos),
            name: name.to_owned(),
        })
    });
    sounds
        .chain(events)
        .filter(|a| a.distance <= ALARM_RANGE)
        .max_by(|a, b| a.at_tick.cmp(&b.at_tick))
}

/// The blocks of a deep dark: where they are seen, shriekers are, and a shrieker set off three
/// times calls a warden.
pub const SCULK: [data::BlockKind; 6] = [
    data::BlockKind::Sculk,
    data::BlockKind::SculkVein,
    data::BlockKind::SculkSensor,
    data::BlockKind::CalibratedSculkSensor,
    data::BlockKind::SculkCatalyst,
    data::BlockKind::SculkShrieker,
];

/// Blocks on the plane a seen sculk place is kept off by: three times the 16 a shrieker's
/// sensor and a warden's hearing reach, so the bot's digs are out of earshot of sculk a patch's
/// width past the one seen.
pub const SCULK_AWAY: i32 = 48;

/// Blocks over a seen sculk place the bot climbs before it goes on: a warden hears 16 blocks,
/// and a deep dark's caves stand some 20 high.
pub const SCULK_RISE: i32 = 24;

/// The band over `SCULK_RISE` in which the bot tunnels level, away, before any stairs down: the
/// height six stairs down take back, twice.
pub const SCULK_BAND: i32 = 12;

/// Sculk is looked for only under this height (the deep dark generates under y 0) and at most
/// once in this many ticks (the look scans the blocks round the feet).
pub const SCULK_UNDER: i32 = 0;
pub const SCULK_LOOK_TICKS: u64 = 100;

/// Places kept: a run meets one or two deep darks.
pub const SCULK_PLACES: usize = 16;

/// How a bot near a seen sculk place leaves it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leave {
    /// Under `SCULK_RISE` over the place: stairs up.
    Up(Cell),
    /// In the band over that, still within `SCULK_AWAY` on the plane: a level tunnel on this
    /// heading, away from the place.
    Away(Cell, (i32, i32)),
}

/// What the feet's place asks, given the sculk places seen (docs/problems/warden.md wall 2):
/// the nearest place within `SCULK_AWAY` on the plane decides. `None` past it, or over the band.
pub fn sculk_leave(places: &[Cell], feet: Cell) -> Option<Leave> {
    let flat = |p: &Cell| (p.0 - feet.0).abs().max((p.2 - feet.2).abs());
    let p = places
        .iter()
        .filter(|p| flat(p) <= SCULK_AWAY)
        .min_by_key(|p| (flat(p), **p))?;
    let over = feet.1 - p.1;
    if over < SCULK_RISE {
        return Some(Leave::Up(*p));
    }
    if over >= SCULK_RISE + SCULK_BAND {
        return None;
    }
    let (dx, dz) = (feet.0 - p.0, feet.2 - p.2);
    let dir = if dx.abs() >= dz.abs() {
        (if dx < 0 { -1 } else { 1 }, 0)
    } else {
        (0, if dz < 0 { -1 } else { 1 })
    };
    Some(Leave::Away(*p, dir))
}

/// Whether `c` is a place already kept: within `SCULK_AWAY` of one on the plane.
pub fn sculk_known(places: &[Cell], c: Cell) -> bool {
    places
        .iter()
        .any(|p| (p.0 - c.0).abs().max((p.2 - c.2).abs()) <= SCULK_AWAY)
}

/// The reasons the leave's tasks carry in the ledger.
pub const SCULK_WHY: &str = "sculk seen: up out of the deep dark's level";

impl crate::Plan {
    /// Wall 2: sculk seen with an open face marks a place for the run; under rock near a kept
    /// place the bot climbs `SCULK_RISE` over it, then tunnels level away from it, before any
    /// other choice. The six bots a warden killed in 672 had left on the shriek and come back.
    fn sculk_step(&mut self, w: &World, feet: Cell, tick: u64) -> Option<crate::Task> {
        if feet.1 < SCULK_UNDER && tick >= self.sculk_looked_at + SCULK_LOOK_TICKS {
            self.sculk_looked_at = tick;
            if let Some(c) = crate::exposed_near(w, &SCULK).first().copied()
                && !sculk_known(&self.deep_dark, c)
                && self.deep_dark.len() < SCULK_PLACES
            {
                self.deep_dark.push(c);
                self.note(
                    tick,
                    format!("sculk seen at {c:?}: leaving the level"),
                    format!(
                        "feet {feet:?}; {} places kept; up {SCULK_RISE} over it, then {SCULK_AWAY} away",
                        self.deep_dark.len()
                    ),
                );
            }
        }
        let leave = sculk_leave(&self.deep_dark, feet)?;
        let (place, away) = match leave {
            Leave::Up(p) => (p, false),
            Leave::Away(p, _) => (p, true),
        };
        if self.sculk_noted != Some((place, away)) {
            self.sculk_noted = Some((place, away));
            self.note(
                tick,
                if away {
                    format!("deep dark refused: a level tunnel away from {place:?}")
                } else {
                    format!("deep dark refused: stairs up from {place:?}")
                },
                format!("feet {feet:?}; within {SCULK_AWAY} of sculk seen"),
            );
        }
        match leave {
            Leave::Up(_) => self.stairs_to_surface_for(w, SCULK_WHY, tick),
            Leave::Away(_, dir) => Some(crate::Task::Stairs(Box::new(
                crate::stairs::Stairs::level(dir, tick),
            ))),
        }
    }

    /// At a choice in the overworld under rock, with a warden alarm (`alarm`): stairs up toward
    /// the open sky, noted once an alarm. `None` with no alarm, under the open sky, or with no
    /// way up (noted). With no alarm, the sculk leave (`sculk_step`).
    pub(crate) fn warden_leave(&mut self, w: &World, tick: u64) -> Option<crate::Task> {
        let overworld = w
            .dimension
            .as_ref()
            .is_some_and(|d| d.name == "minecraft:overworld");
        let body = w.body?;
        if !overworld || world::stage::open_sky(w) {
            return None;
        }
        let Some(a) = alarm(w, body.pos, tick) else {
            return self.sculk_step(w, crate::path::feet_cell(body.pos), tick);
        };
        let first = self.warden_noted != a.at_tick;
        if first {
            self.warden_noted = a.at_tick;
            self.note(
                tick,
                "warden: leave the deep dark".to_owned(),
                format!(
                    "{} heard at {:.0} ({} ticks ago); up toward the open sky",
                    a.name,
                    a.distance,
                    tick.saturating_sub(a.at_tick)
                ),
            );
        }
        let t = self.stairs_to_surface_for(w, WARDEN_WHY, tick);
        if t.is_none() && first {
            self.note(
                tick,
                "warden: no way up".to_owned(),
                format!(
                    "{} heard at {:.0}: no stairs up from here",
                    a.name, a.distance
                ),
            );
        }
        t
    }
}
