//! Leave the deep dark when a warden is called (issue #201, docs/problems/warden.md). The warden
//! is blind and tracks vibrations: steps and digs. A shrieker set off calls it, and a bot that
//! digs on beside it is found (race 47778094173 rs-l06-b04: a shriek at 7 blocks at tick 55,380,
//! "warden nearby close" at 10 by 55,460; it tunnelled on ten more stairs tasks, and a sonic boom
//! killed it at 60,380). What is heard is what a player hears: a sound's place, never X-ray.

use world::World;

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

/// The warden's own sounds, a shrieker's, and a sculk sensor's: a sensor clicks at a vibration
/// within its 8 blocks, so the bot hearing one near is digging in the deep dark, before any
/// shriek (rs-l06-b04 heard sensors click at 8 from tick 50,880, 4,500 ticks before the shriek;
/// replan probe 47862473311 at 58,720 had only sensor clicks to hear).
fn warden_sound(name: &str) -> bool {
    name.starts_with("entity.warden.")
        || name.starts_with("block.sculk_shrieker.")
        || name.starts_with("block.sculk_sensor.")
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

impl crate::Plan {
    /// At a choice in the overworld under rock, with a warden alarm (`alarm`): stairs up toward
    /// the open sky, noted once an alarm. `None` with no alarm, under the open sky, or with no
    /// way up (noted).
    pub(crate) fn warden_leave(&mut self, w: &World, tick: u64) -> Option<crate::Task> {
        let overworld = w
            .dimension
            .as_ref()
            .is_some_and(|d| d.name == "minecraft:overworld");
        let body = w.body?;
        if !overworld || world::stage::open_sky(w) {
            return None;
        }
        let a = alarm(w, body.pos, tick)?;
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
