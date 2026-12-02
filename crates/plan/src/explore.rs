//! The wood explore (G2, docs/problems/seeds.md): with no log in view, a leg along the held
//! compass quarter.
//!
//! The leg used to be `Goal::Afar` from the feet: any cell 44 blocks away, in any direction. On
//! the `shore` seed (race 46906365366, 14 of 14 bots, no log in 4,800 ticks) the cheapest such
//! cell was where the last leg began, so each bot paced between two points about 40 blocks
//! apart inside an 80 by 80 block corner of stony shore and badlands; the heading was never
//! walked, and the legs "toward" it failed `NoProgress` on a target the route did not go to.
//!
//! - **Holds direction**: the leg is `Goal::Ahead` along the heading's quarter (`gain` 44 of
//!   `EXPLORE_DISTANCE` 48, as far again aside at most), so a leg that ends is ground gained
//!   on that axis, and the walk's progress invariant (`walk::PATIENCE_TICKS` without getting
//!   closer to the target) fails a leg that stops gaining.
//! - **Turns, never paces**: a leg with no route turns the heading a quarter (the lane seed's
//!   side), as before. A skip of legs ending near an explored end was tried and fired 0 times
//!   in race 46911032862 (its legs fail `NoPath` first), so it is not kept.
//! - **Counted**: each leg's start note says the farthest the bot has stood from its start
//!   on the plane, so a ledger shows whether the explore is getting anywhere.
//!
//! Strict no X-ray: the legs read only the walker's cells (blocks seen); the log is still found
//! by sight (`nearest_log`) after each leg.
//!
//! **The explore's own progress invariant (G2b, config/explore.toml).** A leg's walk fails when
//! it stops gaining, and the heading turns; nothing watched the explore as a whole. On `shore`
//! (race 46917813380) two bots stood in the badlands' terracotta from tick 2,560 to the cap, 150
//! legs each failing in 0 to 20 ticks, the farthest from the start held at 146 and 150. When the
//! farthest from the start (`Stall::mark`) has not grown by `reach_step` for `ticks`, the
//! explore changes mode, the first that applies ([`Mode`]): across to land seen farther out (a
//! found route, wading and swimming), a swim to it when the feet are beside water and no route
//! is found, stairs up a wall beside the feet, else the next quarter. Each change is a note
//! "explore stalled: …", and the next comes `again` ticks later while the farthest still has
//! not grown.

use serde::Deserialize;
use world::World;

use crate::escape::{Escape, TrapKind};
use crate::path::{self, Cell, Cells, Class, Goal, MoveKind, Status};
use crate::stairs::Stairs;
use crate::walk::{Arrive, Walk};
use crate::{CANDIDATES_PER_TICK, EXPLORE_DISTANCE, Plan, Task};

/// The rules, compiled in (an edit needs a rebuild).
pub const EXPLORE_TOML: &str = include_str!("../../../config/explore.toml");

/// config/explore.toml: each number with its source there.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Rules {
    pub stall: StallRules,
    pub across: AcrossRules,
    pub climb: ClimbRules,
}

/// config/explore.toml [stall].
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct StallRules {
    pub ticks: u64,
    pub again: u64,
    pub reach_step: f64,
    pub gap: u64,
}

/// config/explore.toml [across].
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct AcrossRules {
    pub radius: i32,
    pub min: i32,
    pub ys: i32,
    pub tries: usize,
    pub near: f64,
    pub keep: usize,
}

/// config/explore.toml [climb].
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct ClimbRules {
    pub ahead: i32,
    pub max_ticks: u64,
}

impl Rules {
    pub fn parse(text: &str) -> Result<Self, String> {
        toml::from_str(text).map_err(|e| format!("config/explore.toml: {e}"))
    }

    /// The compiled-in rules.
    pub fn compiled() -> Result<Self, String> {
        Self::parse(EXPLORE_TOML)
    }
}

/// The explore invariant's clock, kept on the planner.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Stall {
    /// The farthest from the start on the plane the clock runs against, and the tick it last
    /// grew by `reach_step` (or the explore began again after `gap`).
    pub mark: f64,
    pub mark_at: u64,
    /// The tick the explore last chose a leg (0: never).
    pub last: u64,
    /// The last change's tick since the mark grew (0: none).
    pub fired_at: u64,
    /// Changes made in the run, every mode.
    pub changes: u32,
    /// Land the across mode tried, the newest last (`across.keep` of them).
    pub tried: Vec<Cell>,
    /// Where and which way the climb mode began its stairs, since the mark last grew.
    #[serde(default)]
    pub climbed: Vec<(Cell, (i32, i32))>,
}

/// What the explore does when the farthest from the start stops growing: a closed set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// A walk to land seen farther from the start than the farthest, with a found route (it
    /// wades and swims where the water lets it, #71).
    Across,
    /// No route to that land, the feet beside water: the swim across to it.
    Swim,
    /// A seen block at the head's height beside the feet: stairs up into it.
    Climb,
    /// None of these: the heading turns a quarter.
    Turn,
}

impl Mode {
    pub fn name(self) -> &'static str {
        match self {
            Mode::Across => "across",
            Mode::Swim => "swim",
            Mode::Climb => "climb",
            Mode::Turn => "turn",
        }
    }
}

/// Distance on the plane between a position and a cell's centre.
fn plane(p: [f64; 3], (x, _, z): Cell) -> f64 {
    ((f64::from(x) + 0.5 - p[0]).powi(2) + (f64::from(z) + 0.5 - p[2]).powi(2)).sqrt()
}

/// Land seen round the feet farther from `origin` than `beyond` on the plane: the highest
/// standable cell of each column within `across.radius` (at least `across.min` off, within
/// `across.ys` up or down of the feet), nearest the feet first, none within `across.near` of a
/// cell in `tried`. Strict no X-ray: a cell is standable only on blocks the bot has seen.
pub fn far_land(
    w: &World,
    feet: Cell,
    origin: [f64; 3],
    beyond: f64,
    tried: &[Cell],
    r: &AcrossRules,
) -> Vec<Cell> {
    let mut cells = Cells::new(w);
    let mut out: Vec<(i32, Cell)> = Vec::new();
    for dx in -r.radius..=r.radius {
        for dz in -r.radius..=r.radius {
            let d2 = dx * dx + dz * dz;
            if d2 > r.radius * r.radius || d2 < r.min * r.min {
                continue;
            }
            let (x, z) = (feet.0 + dx, feet.2 + dz);
            if plane(origin, (x, 0, z)) <= beyond {
                continue;
            }
            let near_tried = tried
                .iter()
                .any(|t| f64::from((t.0 - x).pow(2) + (t.2 - z).pow(2)).sqrt() < r.near);
            if near_tried {
                continue;
            }
            let top = (feet.1 - r.ys..=feet.1 + r.ys)
                .rev()
                .find(|y| cells.standable((x, *y, z)));
            if let Some(y) = top {
                out.push((d2, (x, y, z)));
            }
        }
    }
    out.sort_by_key(|(d2, c)| (*d2, c.0, c.2));
    out.into_iter().map(|(_, c)| c).collect()
}

/// A bank: water beside the cell (the four sides) at its feet's height or one under, so a swim
/// steps out onto it.
pub fn bank(w: &World, (x, y, z): Cell) -> bool {
    let mut cells = Cells::new(w);
    [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(dx, dz)| {
        [y, y - 1]
            .iter()
            .any(|yy| cells.at((x + dx, *yy, z + dz)) == Class::Water)
    })
}

/// A wall beside the feet along `dir` that stairs up cut quickly: the first cell ahead solid at
/// the feet's height (the stair's floor, `stairs::up_step`), a seen solid block at the head's
/// height within `ahead` cells (no jump goes over it), and the first stair's cells broken with
/// what is held within `max_ticks` in all, a cell whose drop the hand does not harvest counted
/// with the dig's wait for it (`dig::COLLECT_TICKS`).
pub fn wall_along(w: &World, feet: Cell, dir: (i32, i32), r: &ClimbRules) -> bool {
    let (x, y, z) = feet;
    let mut cells = Cells::new(w);
    let wall = cells.at((x + dir.0, y, z + dir.1)) == Class::Solid
        && (1..=r.ahead).any(|k| cells.at((x + dir.0 * k, y + 1, z + dir.1 * k)) == Class::Solid);
    if !wall {
        return false;
    }
    let held = crate::dig::held_item(w);
    let (_, cut) = crate::stairs::up_step(feet, dir);
    let mut ticks = 0u64;
    for c in cut {
        match cells.at(c) {
            Class::Clear => {}
            Class::Solid | Class::Awkward => {
                let Some(k) = w.block_at(world::BlockPos::new(c.0, c.1, c.2)) else {
                    return false;
                };
                let Some(t) = crate::dig::break_ticks(k, held, false, true) else {
                    return false;
                };
                let wait = if data::dig::harvests(k, held) {
                    0
                } else {
                    crate::dig::COLLECT_TICKS
                };
                ticks += t + wait;
            }
            Class::Water | Class::Lava | Class::Unknown => return false,
        }
    }
    ticks <= r.max_ticks
}

/// The four quarters, the one leading most directly away from `origin` first.
pub fn outward(feet: Cell, origin: [f64; 3]) -> [(i32, i32); 4] {
    let (ox, oz) = (
        f64::from(feet.0) + 0.5 - origin[0],
        f64::from(feet.2) + 0.5 - origin[2],
    );
    let mut q = [(1, 0), (0, 1), (-1, 0), (0, -1)];
    q.sort_by(|a, b| {
        let da = f64::from(a.0) * ox + f64::from(a.1) * oz;
        let db = f64::from(b.0) * ox + f64::from(b.1) * oz;
        db.total_cmp(&da)
    });
    q
}

/// The compass step of a heading in the planner's degrees (0 is +z, 90 is -x, 180 is -z, 270
/// is +x: `choose`'s `[x - sin d, z + cos d]`). Headings are quarters (`lane_seed::QUARTERS`
/// plus quarter turns); any other angle goes to the nearest quarter.
pub fn quarter(heading: f64) -> (i32, i32) {
    let (s, c) = heading.to_radians().sin_cos();
    if c.abs() >= s.abs() {
        (0, if c >= 0.0 { 1 } else { -1 })
    } else {
        (if s >= 0.0 { -1 } else { 1 }, 0)
    }
}

/// The cell `d` blocks along `dir` from `from`, at its height.
pub fn ahead_of(from: Cell, dir: (i32, i32), d: i32) -> Cell {
    (from.0 + dir.0 * d, from.1, from.2 + dir.1 * d)
}

impl Plan {
    /// The next wood explore leg, or `None` when no quarter tried this tick has a way (the
    /// caller counts a failed choice). Turns the heading on every quarter it passes over.
    pub(crate) fn wood_explore(
        &mut self,
        w: &World,
        pos: [f64; 3],
        min_distance: f64,
        tick: u64,
    ) -> Option<Task> {
        let feet = path::feet_cell(pos);
        if let Some(o) = self.origin {
            let d = ((pos[0] - o[0]).powi(2) + (pos[2] - o[2]).powi(2)).sqrt();
            self.explore_reach = self.explore_reach.max(d);
        }
        // >>> explore invariant (G2b)
        if let Some(t) = self.explore_stalled(w, pos, tick) {
            return Some(t);
        }
        // <<< explore invariant (G2b)
        for _ in 0..CANDIDATES_PER_TICK {
            let dir = quarter(self.heading);
            let target = ahead_of(feet, dir, EXPLORE_DISTANCE);
            let mut walk = Walk::new(
                target,
                Goal::Ahead {
                    from: feet,
                    dir,
                    gain: EXPLORE_DISTANCE - 4,
                },
                Arrive::Goal,
                tick,
            );
            if walk.route_now(w, tick) {
                self.walks += 1;
                self.explore_legs += 1;
                self.note(
                    tick,
                    format!("explore toward {target:?}"),
                    format!(
                        "no log in view at least {min_distance} blocks from the start with a way; heading {}, leg {}, farthest from the start {:.0}",
                        self.heading, self.explore_legs, self.explore_reach
                    ),
                );
                return Some(Task::Explore(walk));
            }
            self.expanded += walk.expanded;
            self.heading = self.turned(); // >>> lane seed (gen): the seed's side
        }
        None
    }

    /// The explore's own progress invariant: runs the clock, and when the farthest from the
    /// start has stopped growing, changes mode (`Mode`, the first that applies), noted. `None`
    /// when the clock has not run out or the change is a turn (the legs go on, turned).
    fn explore_stalled(&mut self, w: &World, pos: [f64; 3], tick: u64) -> Option<Task> {
        let rules = Rules::compiled().ok()?;
        let origin = self.origin?;
        let body = w.body?;
        let d = ((pos[0] - origin[0]).powi(2) + (pos[2] - origin[2]).powi(2)).sqrt();
        let s = &mut self.explore_stall;
        let fresh = s.last == 0 || tick.saturating_sub(s.last) > rules.stall.gap;
        s.last = tick;
        if fresh || d > s.mark + rules.stall.reach_step {
            s.mark = d;
            s.mark_at = tick;
            s.fired_at = 0;
            s.climbed.clear();
            return None;
        }
        let since = tick.saturating_sub(s.mark_at);
        if since < rules.stall.ticks
            || (s.fired_at != 0 && tick.saturating_sub(s.fired_at) < rules.stall.again)
        {
            return None;
        }
        s.fired_at = tick;
        s.changes += 1;
        let (mark, changes) = (s.mark, s.changes);
        let feet = path::feet_cell(pos);
        let why = |what: String| {
            format!(
                "farthest from the start {mark:.0} for {since} ticks (now {d:.0}), change {changes}: {what}"
            )
        };
        let beyond = d + rules.stall.reach_step;
        let land = far_land(
            w,
            feet,
            origin,
            beyond,
            &self.explore_stall.tried,
            &rules.across,
        );
        for c in land.iter().take(rules.across.tries) {
            self.explore_stall.tried.push(*c);
            let mut walk = Walk::new(
                *c,
                Goal::Near {
                    pos: *c,
                    range: 1.5,
                },
                Arrive::Goal,
                tick,
            );
            let found = walk.route_now(w, tick) && walk.route == Some(Status::Found);
            self.expanded += walk.expanded;
            if found {
                let swum = walk
                    .more
                    .kinds
                    .iter()
                    .filter(|k| **k == MoveKind::Swim)
                    .count();
                let cells = walk.waypoints.as_ref().map_or(0, Vec::len);
                self.trim_tried(rules.across.keep);
                self.walks += 1;
                self.note(
                    tick,
                    format!("explore stalled: {} to {c:?}", Mode::Across.name()),
                    why(format!(
                        "land seen {:.0} from the start, a route of {cells} cells, {swum} swum",
                        plane(origin, *c)
                    )),
                );
                return Some(Task::Explore(walk));
            }
        }
        self.trim_tried(rules.across.keep);
        if crate::wet(w, &body)
            && let Some(c) = land.iter().find(|c| bank(w, **c))
        {
            let mut e = Escape::new(TrapKind::Water, w, tick);
            e.target = Some(*c);
            self.note(
                tick,
                format!("explore stalled: {} to {c:?}", Mode::Swim.name()),
                why(format!(
                    "no route to the land seen {:.0} from the start, water beside the feet",
                    plane(origin, *c)
                )),
            );
            return Some(Task::Swim(Box::new(e), tick));
        }
        // A way climbed near here without the mark growing is not climbed again: rs-l00-b09 (race
        // 46943714587) began the same failing stair at (-190, 72, 91) five times.
        if let Some(dir) = outward(feet, origin).into_iter().find(|q| {
            !self.explore_stall.climbed.iter().any(|(c, d)| {
                d == q
                    && f64::from((c.0 - feet.0).abs().max((c.2 - feet.2).abs()))
                        <= rules.across.near
            }) && wall_along(w, feet, *q, &rules.climb)
        }) {
            self.explore_stall.climbed.push((feet, dir));
            // The leg after the climb goes on the same way: with the heading left as it was,
            // rs-l00-b00 (race 46943714587) walked back down from the top of its stairs at
            // (-222, 66, 69) and climbed the same ones again, five climbs that way to dusk.
            self.heading = crate::iron::heading_of(dir);
            self.note(
                tick,
                format!("explore stalled: {} along {dir:?}", Mode::Climb.name()),
                why(format!(
                    "no route to land seen farther out ({} tried); a wall at the head's height, the legs after it on that way",
                    land.len().min(rules.across.tries)
                )),
            );
            return Some(Task::Stairs(Box::new(Stairs::up(dir, tick))));
        }
        self.heading = self.turned(); // >>> lane seed (gen): the seed's side
        self.note(
            tick,
            format!("explore stalled: {} to {}", Mode::Turn.name(), self.heading),
            why(format!(
                "no route to land seen farther out ({} tried), no water beside the feet, no wall",
                land.len().min(rules.across.tries)
            )),
        );
        None
    }

    /// Keep the newest `keep` cells the across mode tried.
    fn trim_tried(&mut self, keep: usize) {
        let t = &mut self.explore_stall.tried;
        if t.len() > keep {
            t.drain(..t.len() - keep);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use data::BlockKind;
    use protocol::S2c;
    use protocol::chunk::{Column, Paletted, Section};
    use world::Event;

    use super::*;
    use crate::Aim;

    fn state(k: BlockKind) -> u32 {
        k.info().map(|i| i.default_state).unwrap_or(0)
    }

    fn section(k: BlockKind) -> Section {
        Section {
            block_count: if k == BlockKind::Air { 0 } else { 4096 },
            fluid_count: 0,
            blocks: Paletted::Single(state(k)),
            biomes: Paletted::Single(0),
        }
    }

    /// Stone to y 63, air over it, chunk columns -1 to 2 each way; the feet at (8.5, 64, 8.5),
    /// where the planner began.
    fn world() -> World {
        let mut sections = vec![section(BlockKind::Stone); 4];
        sections.extend(std::iter::repeat_n(section(BlockKind::Air), 12));
        let col = Arc::new(Column { min_y: 0, sections });
        let mut w = World::new();
        w.step(&Event::Packet(S2c::Login {
            entity_id: 1,
            view_distance: 8,
            simulation_distance: 3,
            dimension_type: 0,
            dimension: "minecraft:overworld".to_owned(),
            game_type: 0,
        }));
        for x in -1..=2 {
            for z in -1..=2 {
                w.step(&Event::Packet(S2c::LevelChunkWithLight {
                    x,
                    z,
                    column: Arc::clone(&col),
                }));
            }
        }
        let pos = FEET;
        w.body = Some(physics::Body {
            pos,
            on_ground: true,
            ..physics::Body::default()
        });
        w.player.pos = Some(pos);
        w.player.health = Some(20.0);
        w.player.food = Some(20);
        w
    }

    const FEET: [f64; 3] = [8.5, 64.0, 8.5];

    fn set(w: &mut World, c: Cell, k: BlockKind) {
        w.step(&Event::Packet(S2c::BlockUpdate {
            pos: c,
            state: state(k),
        }));
    }

    /// The feet boxed in: the eight cells round them filled three high with `k`.
    fn boxed(w: &mut World, k: BlockKind) {
        for dx in -1..=1 {
            for dz in -1..=1 {
                if (dx, dz) == (0, 0) {
                    continue;
                }
                for y in 64..=66 {
                    set(w, (8 + dx, y, 8 + dz), k);
                }
            }
        }
    }

    fn plan() -> Plan {
        let mut p = Plan::new(Aim::ReachLog { min_distance: 0.0 });
        p.origin = Some(FEET);
        p
    }

    fn stalls(p: &Plan) -> Vec<String> {
        p.events
            .iter()
            .filter(|e| e.what.starts_with("explore stalled"))
            .map(|e| e.what.clone())
            .collect()
    }

    fn rules() -> Rules {
        Rules::compiled().unwrap()
    }

    #[test]
    fn the_rules_parse() {
        let r = rules();
        assert!(r.stall.ticks > r.stall.again);
        assert!(r.across.radius > r.across.min);
    }

    #[test]
    fn the_clock_runs_out_only_without_growth() {
        let w = world();
        let r = rules();
        let mut p = plan();
        let t0 = 100;
        assert!(p.explore_stalled(&w, FEET, t0).is_none());
        // Within the clock: nothing changes.
        let mut t = t0;
        while t + 200 < t0 + r.stall.ticks {
            t += 200;
            assert!(p.explore_stalled(&w, FEET, t).is_none());
        }
        assert!(stalls(&p).is_empty(), "{:?}", stalls(&p));
        // Run out on the open flat: land seen farther out has a route.
        let task = p.explore_stalled(&w, FEET, t0 + r.stall.ticks);
        assert!(matches!(task, Some(Task::Explore(_))), "{task:?}");
        let s = stalls(&p);
        assert_eq!(s.len(), 1, "{s:?}");
        assert!(s[0].starts_with("explore stalled: across to"), "{s:?}");
        assert_eq!(p.explore_stall.changes, 1);
        // The next change only `again` later, and to land away from the last tried.
        let t1 = t0 + r.stall.ticks;
        assert!(
            p.explore_stalled(&w, FEET, t1 + r.stall.again - 20)
                .is_none()
        );
        assert!(p.explore_stalled(&w, FEET, t1 + r.stall.again).is_some());
        let s = stalls(&p);
        assert_eq!(s.len(), 2, "{s:?}");
        assert_ne!(s[0], s[1]);
    }

    #[test]
    fn growth_and_a_long_gap_start_the_clock_again() {
        let w = world();
        let r = rules();
        let mut p = plan();
        assert!(p.explore_stalled(&w, FEET, 100).is_none());
        // 10 blocks out by tick 2000: the clock starts again there.
        let out = [FEET[0] + 10.0, FEET[1], FEET[2]];
        assert!(p.explore_stalled(&w, out, 2000).is_none());
        assert!(p.explore_stalled(&w, out, 100 + r.stall.ticks).is_none());
        assert!(stalls(&p).is_empty());
        // No explore for longer than `gap` (a log found): a new clock, no change.
        let later = 2000 + r.stall.gap + r.stall.ticks;
        assert!(p.explore_stalled(&w, out, later).is_none());
        assert!(stalls(&p).is_empty());
        assert_eq!(p.explore_stall.mark_at, later);
    }

    #[test]
    fn boxed_in_stone_it_turns() {
        let mut w = world();
        boxed(&mut w, BlockKind::Stone);
        let r = rules();
        let mut p = plan();
        let h = p.heading;
        assert!(p.explore_stalled(&w, FEET, 100).is_none());
        assert!(p.explore_stalled(&w, FEET, 100 + r.stall.ticks).is_none());
        let s = stalls(&p);
        assert_eq!(s.len(), 1, "{s:?}");
        assert!(s[0].starts_with("explore stalled: turn"), "{s:?}");
        assert_ne!(p.heading, h);
    }

    #[test]
    fn boxed_in_dirt_it_climbs() {
        let mut w = world();
        boxed(&mut w, BlockKind::Dirt);
        let r = rules();
        let mut p = plan();
        assert!(p.explore_stalled(&w, FEET, 100).is_none());
        let task = p.explore_stalled(&w, FEET, 100 + r.stall.ticks);
        assert!(
            matches!(&task, Some(Task::Stairs(st)) if st.up && st.dir == (1, 0)),
            "{task:?}"
        );
        let s = stalls(&p);
        assert_eq!(s, vec!["explore stalled: climb along (1, 0)".to_owned()]);
        // The next leg goes on the way the stairs went, whatever the heading was.
        assert_eq!(quarter(p.heading), (1, 0));
        // Still here at the next change: the same wall is not climbed again, another is.
        let t1 = 100 + r.stall.ticks + r.stall.again;
        let task = p.explore_stalled(&w, FEET, t1);
        assert!(
            matches!(&task, Some(Task::Stairs(st)) if st.up && st.dir != (1, 0)),
            "{task:?}"
        );
    }

    /// The feet on a 3 by 3 stone island in water two deep out to 6 blocks (y 62 and 63), stone
    /// beyond.
    fn island() -> World {
        let mut w = world();
        for dx in -6i32..=6 {
            for dz in -6i32..=6 {
                if dx.abs() <= 1 && dz.abs() <= 1 {
                    continue;
                }
                for y in 62..=63 {
                    set(&mut w, (8 + dx, y, 8 + dz), BlockKind::Water);
                }
            }
        }
        w
    }

    #[test]
    fn on_an_island_it_swims_across_to_land() {
        let w = island();
        let r = rules();
        let mut p = plan();
        assert!(p.explore_stalled(&w, FEET, 100).is_none());
        let task = p.explore_stalled(&w, FEET, 100 + r.stall.ticks);
        assert!(
            matches!(&task, Some(Task::Explore(walk)) if walk.more.kinds.contains(&MoveKind::Swim)),
            "{task:?}"
        );
        let note = p
            .events
            .iter()
            .find(|e| e.what.starts_with("explore stalled: across"))
            .unwrap();
        assert!(!note.why.contains(" 0 swum"), "{}", note.why);
    }

    #[test]
    fn helpers_read_only_the_cells() {
        let w = island();
        // A bank is land with water beside it; the island's edge is one, the far stone is not.
        assert!(bank(&w, (9, 64, 8)));
        assert!(bank(&w, (15, 64, 8)));
        assert!(!bank(&w, (20, 64, 8)));
        // Land seen at least 8 from the feet, beyond the island's water, nearest first.
        let land = far_land(&w, (8, 64, 8), FEET, 8.0, &[], &rules().across);
        assert!(!land.is_empty());
        let first = land[0];
        assert!(
            (first.0 - 8).pow(2) + (first.2 - 8).pow(2) >= 64,
            "{first:?}"
        );
        assert_eq!(first.1, 64);
        // Land near one tried is left out.
        let again = far_land(&w, (8, 64, 8), FEET, 8.0, &[first], &rules().across);
        assert!(!again.contains(&first));
        // The quarter leading away from the start first.
        assert_eq!(outward((20, 64, 8), FEET)[0], (1, 0));
        assert_eq!(outward((8, 64, -20), FEET)[0], (0, -1));
    }

    #[test]
    fn quarters_match_the_heading_convention() {
        // choose's point: [x - sin(h) d, z + cos(h) d].
        assert_eq!(quarter(0.0), (0, 1));
        assert_eq!(quarter(90.0), (-1, 0));
        assert_eq!(quarter(180.0), (0, -1));
        assert_eq!(quarter(270.0), (1, 0));
        assert_eq!(quarter(360.0), (0, 1));
    }

    #[test]
    fn a_leg_ends_along_the_quarter() {
        assert_eq!(ahead_of((62, 68, 17), (1, 0), 48), (110, 68, 17));
        assert_eq!(ahead_of((62, 68, 17), quarter(180.0), 48), (62, 68, -31));
    }
}
