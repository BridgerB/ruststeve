//! Eyes of ender (issue 19c, `docs/problems/eyes-throw.md`): the eyes crafted in the 2x2 grid, a
//! throw, the eye's flight read into a line on the plane, the dropped eye picked up again, and the
//! lines crossed into a fix (`fix`, pure). The throw policy (`due`, `way`) spends as few eyes as it
//! can: every throw spends issue 20's margin (an eye breaks one throw in five).
//!
//! The eye's rules, read from the 26.1.2 jar (Q5, probe 45685968956): it spawns at the thrower's
//! (x, y + 0.9, z) with no velocity and is aimed once, at the located stronghold point (a chunk
//! corner) when that is within 12 blocks on the plane (it then flies to it and descends), else at a
//! point 12 blocks along the exact bearing and 8 up. It flies straight, through terrain, and after
//! 81 ticks drops as an item (four in five) or shatters (level event 2003). A use while the look's
//! block hit is an end portal frame throws nothing, so the throw looks up. Its moves reach the
//! client every few ticks; the line is fitted to every distinct position after the first few, and
//! its spread is set only by the positions' quantization: tiny.
//! A line's `from` is the throw's feet projected onto it; `dir` is a unit vector on the plane
//! ([x, z]); `spread` is its angular standard deviation in radians. A line with a zero `dir` is a
//! point: the near rule (the eye went down within 12 blocks), its `spread` an error in blocks.

use data::{BlockKind, EntityKind, ItemKind};
use physics::Controls;
use world::{Act, World};

use crate::hold::{self, Hold};
use crate::make::{self, Choice};
use crate::path::{self, Goal};
use crate::walk::{Arrive, TaskStatus, Walk};
use crate::{Plan, Task, craft};

/// `[eyes]` in `config/goals.toml`: every number with its source there.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct EyeRules {
    pub eyes_max: i32,
    pub throw_pitch: f32,
    pub hostile_clear: f64,
    pub night_throws: bool,
    pub settle_ticks: u64,
    pub seen_within: f64,
    pub answer_ticks: u64,
    pub flight_max: u64,
    pub fit_skip: usize,
    pub min_flight: f64,
    pub spread_floor_deg: f64,
    pub drop_radius: f64,
    pub drop_grace: u64,
    pub near_radius: f64,
    pub near_sink: f64,
    pub near_err: f64,
    pub pickup_radius: f64,
    pub pickup_rise: i32,
    pub pickup_ticks: u64,
    pub pickup_walks: u32,
    pub rest_rise: f64,
    pub rest_ticks: u64,
    pub apex_out: f64,
    pub apex_up: f64,
    pub climb_rise_max: f64,
    pub climb_step_ticks: u64,
    pub climb_beside: f64,
    pub climb_within: f64,
    pub climb_ticks: u64,
    pub climb_every: u64,
    pub climb_cut_max: u32,
    pub first_clear: i32,
    pub ring_from: i32,
    pub ring_to: i32,
    pub ring_up: f64,
    pub open_walk: f64,
    pub open_walks_max: u32,
    pub max_throws: u32,
    pub drop_behind: bool,
    pub baseline: f64,
    pub baseline_across: f64,
    pub baseline_turn_deg: f64,
    pub refine_from: f64,
    pub refine_offset: f64,
    pub final_within: f64,
    pub respot: f64,
    pub frame_chunks: i32,
    pub note_every: u64,
    /// Blocks dug from over the head in a run for a throw that waits on the open sky by day (0:
    /// none).
    pub roof_digs: u32,
    pub roof_min_y: i32,
    /// A throw whose walks to open ground have begun stays a surface throw under `roof_min_y`
    /// (`on_surface`): a pit met on a walk is no cave. Off: the height alone decides, as before.
    pub walks_hold: bool,
    /// The open-side walk takes a dry point over a wet one (water at the point's feet or the two
    /// cells under them).
    #[serde(default)]
    pub open_dry: bool,
    /// `max_throws` ends the throws only once a fix is held; with none, twice as many may go.
    #[serde(default)]
    pub cap_needs_fix: bool,
    /// Ticks a throw waits by day for open sky once its walks are spent; then it is made under
    /// the cover (`sky_waived`). 0: off, it waits on.
    #[serde(default)]
    pub sky_wait_max: u64,
}

impl Default for EyeRules {
    fn default() -> Self {
        Self {
            eyes_max: 14,
            throw_pitch: -10.0,
            hostile_clear: 16.0,
            night_throws: false,
            settle_ticks: 2,
            seen_within: 3.0,
            answer_ticks: 60,
            flight_max: 120,
            fit_skip: 2,
            min_flight: 1.0,
            spread_floor_deg: 0.2,
            drop_radius: 3.0,
            drop_grace: 20,
            near_radius: 12.0,
            near_sink: 1.0,
            near_err: 2.0,
            pickup_radius: 24.0,
            pickup_rise: 2,
            pickup_ticks: 600,
            pickup_walks: 3,
            rest_rise: 2.0,
            rest_ticks: 8,
            apex_out: 12.0,
            apex_up: 9.1,
            climb_rise_max: 12.0,
            climb_step_ticks: 60,
            climb_beside: 1.2,
            climb_within: 1.5,
            climb_ticks: 600,
            climb_every: 4,
            climb_cut_max: 16,
            first_clear: 6,
            ring_from: 10,
            ring_to: 14,
            ring_up: 10.0,
            open_walk: 16.0,
            open_walks_max: 4,
            max_throws: 4,
            drop_behind: false,
            baseline: 200.0,
            baseline_across: 140.0,
            baseline_turn_deg: 45.0,
            refine_from: 64.0,
            refine_offset: 0.0,
            final_within: 64.0,
            respot: 150.0,
            frame_chunks: 8,
            note_every: 600,
            roof_digs: 0,
            roof_min_y: 60,
            walks_hold: false,
            open_dry: false,
            cap_needs_fix: false,
            sky_wait_max: 0,
        }
    }
}

/// One eye's line on the plane (see the module's doc).
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Line {
    pub from: [f64; 2],
    pub dir: [f64; 2],
    pub spread: f64,
}

impl Line {
    /// A point sighting (the near rule): the eye went down here.
    pub fn is_point(&self) -> bool {
        unit(self.dir).is_none()
    }
}

/// Where the lines cross, with its one-sigma errors along the mean bearing and across it.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Fix {
    pub point: [f64; 2],
    pub err_along: f64,
    pub err_across: f64,
}

/// Why lines make no fix.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Refusal {
    /// Fewer than two lines with a direction, and no point.
    TooFew,
    /// No two lines differ by `PARALLEL_DEG` or more: they say nothing of the distance.
    Parallel,
    /// The crossing lies behind a throw: an eye never flies away from its stronghold.
    Behind,
}

impl Refusal {
    pub fn name(self) -> &'static str {
        match self {
            Refusal::TooFew => "too few lines",
            Refusal::Parallel => "lines within 3 degrees of parallel",
            Refusal::Behind => "the crossing is behind a throw",
        }
    }
}

/// The oldest lines dropped while the crossing lies behind a throw: the eye flies to the nearest
/// stronghold, and a bot that walked far from its first throw can stand nearer another one (race
/// 50524120722 lanes 0 and 3: throw 1 pointed south, throws 2 and 3, 250 to 650 blocks north after
/// a shore was followed, pointed north-east and agreed; no fix from 3 lines). Returns how many
/// were dropped; the newest line always stays.
pub fn drop_behind(lines: &mut Vec<Line>) -> usize {
    let mut n = 0;
    while lines.len() > 1 && fix_why(lines) == Err(Refusal::Behind) {
        lines.remove(0);
        n += 1;
    }
    n
}

/// Lines closer than this to parallel are refused (clojurecraft refused 2; the plan, 19c.5: 3).
pub const PARALLEL_DEG: f64 = 3.0;
/// The least a line's spread is taken as: a perfect fit is never infinitely sure.
const MIN_SPREAD: f64 = 1e-4;
/// The least range a line's weight is computed at, in blocks.
const MIN_RANGE: f64 = 1.0;
/// Reweighting passes: each takes the ranges from the last crossing.
const PASSES: usize = 4;

fn dot(a: [f64; 2], b: [f64; 2]) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

fn cross(a: [f64; 2], b: [f64; 2]) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}

fn sub(a: [f64; 2], b: [f64; 2]) -> [f64; 2] {
    [a[0] - b[0], a[1] - b[1]]
}

fn norm(a: [f64; 2]) -> f64 {
    a[0].hypot(a[1])
}

/// `a` scaled to length 1, or `None` for a zero (or not finite) vector.
pub fn unit(a: [f64; 2]) -> Option<[f64; 2]> {
    let n = norm(a);
    (n.is_finite() && n > 1e-9).then(|| [a[0] / n, a[1] / n])
}

/// `a` turned by `deg` degrees, counter-clockwise in (x, z).
pub fn turn(a: [f64; 2], deg: f64) -> [f64; 2] {
    let (s, c) = deg.to_radians().sin_cos();
    [a[0] * c - a[1] * s, a[0] * s + a[1] * c]
}

/// The Notchian yaw (south 0, west +90) facing a direction on the plane.
pub fn yaw_of(dir: [f64; 2]) -> f64 {
    (-dir[0]).atan2(dir[1]).to_degrees()
}

/// The crossing of the lines (`fix_why`), or `None`.
pub fn fix(lines: &[Line]) -> Option<Fix> {
    fix_why(lines).ok()
}

/// The lines crossed by weighted least squares, or why not.
///
/// A point line (the near rule) is the fix itself, the surest first. Otherwise each line weighs
/// `1 / (range * spread)^2`, its range the distance along it to the last crossing (reweighted a few
/// passes): the perpendicular miss of a line at range `r` is about `r * spread`. Refused when no
/// two lines differ by `PARALLEL_DEG` and when the crossing lies behind any throw. The errors are
/// the solution's covariance read along the mean bearing and across it: for two lines `b` apart at
/// distance `d` they come to about `d * spread / sqrt 2` across and `sqrt 2 * d^2 * spread / b`
/// along.
pub fn fix_why(lines: &[Line]) -> Result<Fix, Refusal> {
    if let Some(p) = lines
        .iter()
        .filter(|l| l.is_point())
        .min_by(|a, b| a.spread.total_cmp(&b.spread))
    {
        return Ok(Fix {
            point: p.from,
            err_along: p.spread,
            err_across: p.spread,
        });
    }
    let rays: Vec<([f64; 2], [f64; 2], f64)> = lines
        .iter()
        .filter_map(|l| unit(l.dir).map(|d| (l.from, d, l.spread.abs().max(MIN_SPREAD))))
        .collect();
    if rays.len() < 2 {
        return Err(Refusal::TooFew);
    }
    let min_sin = PARALLEL_DEG.to_radians().sin();
    let wide = rays.iter().enumerate().any(|(i, a)| {
        rays.iter()
            .skip(i + 1)
            .any(|b| cross(a.1, b.1).abs() >= min_sin)
    });
    if !wide {
        return Err(Refusal::Parallel);
    }
    let mut ranges = vec![MIN_RANGE; rays.len()];
    let mut point = [0.0; 2];
    let mut normal = [0.0; 3];
    for _ in 0..PASSES {
        // The normal equations: sum of w n n^T times x = sum of w n (n . p).
        let (mut a, mut b, mut c, mut r0, mut r1) = (0.0, 0.0, 0.0, 0.0, 0.0);
        for ((from, d, s), range) in rays.iter().zip(&ranges) {
            let n = [-d[1], d[0]];
            let w = 1.0 / (range * s).powi(2);
            let np = dot(n, *from);
            a += w * n[0] * n[0];
            b += w * n[0] * n[1];
            c += w * n[1] * n[1];
            r0 += w * n[0] * np;
            r1 += w * n[1] * np;
        }
        let det = a * c - b * b;
        if !(det.is_finite() && det > 1e-12 * (a + c).powi(2)) {
            return Err(Refusal::Parallel);
        }
        point = [(c * r0 - b * r1) / det, (a * r1 - b * r0) / det];
        normal = [a, b, c];
        ranges = rays
            .iter()
            .map(|(from, d, _)| dot(sub(point, *from), *d).max(MIN_RANGE))
            .collect();
    }
    if rays
        .iter()
        .any(|(from, d, _)| dot(sub(point, *from), *d) <= 0.0)
    {
        return Err(Refusal::Behind);
    }
    let [a, b, c] = normal;
    let det = a * c - b * b;
    // The covariance, the normal matrix's inverse.
    let cov = [c / det, -b / det, a / det];
    let var = |u: [f64; 2]| {
        (u[0] * u[0] * cov[0] + 2.0 * u[0] * u[1] * cov[1] + u[1] * u[1] * cov[2]).max(0.0)
    };
    let sum = rays
        .iter()
        .fold([0.0, 0.0], |s, (_, d, _)| [s[0] + d[0], s[1] + d[1]]);
    let along = unit(sum).unwrap_or(rays[0].1);
    let across = [-along[1], along[0]];
    Ok(Fix {
        point,
        err_along: var(along).sqrt(),
        err_across: var(across).sqrt(),
    })
}

/// An eye's flight: where it was thrown from and its distinct positions, as the server told them.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Flight {
    pub id: i32,
    /// The thrower's feet at the throw.
    pub from: [f64; 3],
    pub samples: Vec<[f64; 3]>,
}

impl Flight {
    /// Keep a position unless it is the last one again (moves come every few ticks).
    pub fn push(&mut self, p: [f64; 3]) {
        if self.samples.last() != Some(&p) {
            self.samples.push(p);
        }
    }

    /// The near rule: the eye stayed within `near_radius` of the throw on the plane and sank
    /// `near_sink` or more under where it was first seen: the stronghold point is under it.
    pub fn near_point(&self, rules: &EyeRules) -> Option<Line> {
        let first = self.samples.first()?;
        let last = self.samples.last()?;
        let far = self
            .samples
            .iter()
            .map(|p| (p[0] - self.from[0]).hypot(p[2] - self.from[2]))
            .fold(0.0_f64, f64::max);
        (far <= rules.near_radius && last[1] <= first[1] - rules.near_sink).then_some(Line {
            from: [last[0], last[2]],
            dir: [0.0, 0.0],
            spread: rules.near_err,
        })
    }

    /// The flight's line on the plane: the principal axis of the positions after the first
    /// `fit_skip`, pointed from the first toward the last, through their centroid; `from` the
    /// throw's feet projected onto it. Its spread is the fit's: the residuals' spread over the
    /// length flown, never under `spread_floor_deg`. `None` when it flew under `min_flight`.
    pub fn line(&self, rules: &EyeRules) -> Option<Line> {
        let pts: Vec<[f64; 2]> = self
            .samples
            .iter()
            .skip(rules.fit_skip)
            .map(|p| [p[0], p[2]])
            .collect();
        let (first, last) = (*pts.first()?, *pts.last()?);
        let length = norm(sub(last, first));
        if pts.len() < 2 || length < rules.min_flight {
            return None;
        }
        let n = pts.len() as f64;
        let mean = pts
            .iter()
            .fold([0.0, 0.0], |s, p| [s[0] + p[0] / n, s[1] + p[1] / n]);
        let (mut sxx, mut sxz, mut szz) = (0.0, 0.0, 0.0);
        for p in &pts {
            let d = sub(*p, mean);
            sxx += d[0] * d[0];
            sxz += d[0] * d[1];
            szz += d[1] * d[1];
        }
        // The principal axis of the 2x2 scatter.
        let angle = 0.5 * (2.0 * sxz).atan2(sxx - szz);
        let mut dir = [angle.cos(), angle.sin()];
        if dot(dir, sub(last, first)) < 0.0 {
            dir = [-dir[0], -dir[1]];
        }
        let normal = [-dir[1], dir[0]];
        let rms = (pts
            .iter()
            .map(|p| dot(sub(*p, mean), normal).powi(2))
            .sum::<f64>()
            / n)
            .sqrt();
        let spread = (rms / length)
            .atan()
            .max(rules.spread_floor_deg.to_radians());
        let thrower = [self.from[0], self.from[2]];
        let t = dot(sub(thrower, mean), dir);
        Some(Line {
            from: [mean[0] + dir[0] * t, mean[1] + dir[1] * t],
            dir,
            spread,
        })
    }

    /// The flight's reading: the near rule's point, else its line.
    pub fn reading(&self, rules: &EyeRules) -> Option<Line> {
        self.near_point(rules).or_else(|| self.line(rules))
    }
}

/// Why a throw is made: the policy's step.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Why {
    /// On arrival on the surface: a bearing.
    First,
    /// After a baseline off the first line: a crossing.
    Baseline,
    /// Within `refine_from` of the fix with no frame seen.
    Refine,
    /// At the fix with no frame seen: the near rule or a last crossing.
    Final,
}

impl Why {
    pub fn name(self) -> &'static str {
        match self {
            Why::First => "first",
            Why::Baseline => "baseline",
            Why::Refine => "refine",
            Why::Final => "final",
        }
    }
}

/// What the policy knows: the lines, the fix, the spots thrown from, the eyes thrown.
#[derive(Clone, Copy, Debug)]
pub struct Known<'a> {
    pub lines: &'a [Line],
    pub fix: Option<&'a Fix>,
    pub spots: &'a [[f64; 2]],
    pub thrown: u32,
    pub frames_seen: bool,
}

/// The throw due where the feet stand, if any (the plan, 19c.6): never past `max_throws` or once a
/// frame is seen. The first on the surface; with a line and no fix, once `baseline` from the last
/// line's throw and `baseline_across` off it; with a fix, within `refine_from` of it from a spot
/// `respot` from every earlier one, once out there and once more within `final_within`.
pub fn due(rules: &EyeRules, k: &Known<'_>, feet: [f64; 2]) -> Option<Why> {
    if throws_capped(rules, k.thrown, k.fix.is_some()) || k.frames_seen {
        return None;
    }
    let Some(fix) = k.fix else {
        let Some(last) = k.lines.iter().rev().find(|l| !l.is_point()) else {
            return Some(Why::First);
        };
        let d = sub(feet, last.from);
        let across = cross(last.dir, d).abs();
        return (norm(d) >= rules.baseline && across >= rules.baseline_across)
            .then_some(Why::Baseline);
    };
    let to_fix = norm(sub(fix.point, feet));
    let fresh = k.spots.iter().all(|s| norm(sub(*s, feet)) >= rules.respot);
    if !fresh || to_fix > rules.refine_from {
        return None;
    }
    let refined = k
        .spots
        .iter()
        .any(|s| norm(sub(*s, fix.point)) <= rules.refine_from);
    match (refined, to_fix <= rules.final_within) {
        (false, _) => Some(Why::Refine),
        (true, true) => Some(Why::Final),
        (true, false) => None,
    }
}

/// Whether the throws are over: `max_throws` used; with `cap_needs_fix`, only once a fix is
/// held, and with none at twice the cap. Race 50560223331 lanes 1 and 3: four throws begun afloat
/// were cut with no reading, the cap was reached with 0 lines and 13 eyes held, and nothing was
/// chosen again to no-progress.
#[must_use]
pub fn throws_capped(rules: &EyeRules, thrown: u32, fix: bool) -> bool {
    if rules.cap_needs_fix && !fix {
        thrown >= rules.max_throws.saturating_mul(2)
    } else {
        thrown >= rules.max_throws
    }
}

/// Where the bot should walk for the next reading (for the overland leg): nothing before the
/// first line; with a line and no fix, the baseline spot `baseline` + 32 out from the last line's
/// throw along the bearing turned `baseline_turn_deg` to `side` (+1 counter-clockwise, -1
/// clockwise); with a fix not yet refined, the refine spot `refine_offset` from the fix square to
/// the mean bearing, on the side nearer the feet (the refine line then crosses the others near a
/// right angle); after, the fix.
pub fn way(rules: &EyeRules, k: &Known<'_>, feet: [f64; 2], side: f64) -> Option<[f64; 2]> {
    let Some(fix) = k.fix else {
        let last = k.lines.iter().rev().find(|l| !l.is_point())?;
        let d = turn(last.dir, side.signum() * rules.baseline_turn_deg);
        let reach = rules.baseline + 32.0;
        return Some([last.from[0] + d[0] * reach, last.from[1] + d[1] * reach]);
    };
    let refined = k
        .spots
        .iter()
        .any(|s| norm(sub(*s, fix.point)) <= rules.refine_from);
    if refined || k.frames_seen || k.thrown >= rules.max_throws {
        return Some(fix.point);
    }
    let sum = k
        .lines
        .iter()
        .filter_map(|l| unit(l.dir))
        .fold([0.0, 0.0], |s, d| [s[0] + d[0], s[1] + d[1]]);
    let Some(bearing) = unit(sum) else {
        return Some(fix.point);
    };
    let perp = [-bearing[1], bearing[0]];
    let spot = |s: f64| {
        [
            fix.point[0] + perp[0] * s * rules.refine_offset,
            fix.point[1] + perp[1] * s * rules.refine_offset,
        ]
    };
    let (a, b) = (spot(1.0), spot(-1.0));
    Some(if norm(sub(a, feet)) <= norm(sub(b, feet)) {
        a
    } else {
        b
    })
}

/// The eyes the held pearls, powder and rods make, up to `eyes_max`, with the eyes held; `None`
/// when no more can be made. A rod makes two powder (the generated `blaze_powder` recipe).
pub fn eyes_target(rules: &EyeRules, counts: &make::Counts) -> Option<i32> {
    let held = |k| counts.get(&k).copied().unwrap_or(0);
    let eyes = held(ItemKind::EnderEye);
    let pearls = held(ItemKind::EnderPearl);
    let powder = held(ItemKind::BlazePowder) + 2 * held(ItemKind::BlazeRod);
    let target = (eyes + pearls.min(powder)).min(rules.eyes_max);
    (target > eyes).then_some(target)
}

/// The `eyes` goal row with its count set to `eyes_target`: the needs planner then chains powder
/// from rods, a rod at a time, so a rod not needed is kept.
pub fn eyes_row(table: &make::Table, counts: &make::Counts) -> Option<make::Row> {
    let target = eyes_target(&table.eyes, counts)?;
    let mut row = table.until(ROW)?.clone();
    let first = row.provides.first_mut()?;
    first.1 = target;
    Some(row)
}

/// The goal row's `until` name.
pub const ROW: &str = "eyes";

/// Whether the dimension is the overworld (eyes fly only there: `EnderEyeItem.use` finds no
/// stronghold elsewhere).
pub fn in_overworld(w: &World) -> bool {
    w.dimension
        .as_ref()
        .is_some_and(|d| d.name == "minecraft:overworld")
}

/// Cells over the head a standing bot digs: the head is at the feet + 1, so the feet + 2 to + 4.
pub const ROOF_REACH: i32 = 3;

/// The lowest block over the head within `ROOF_REACH` that is not air or a tree (what
/// `world::stage::open_sky` counts as closed): a roof the bot can open from where it stands.
/// `None` with those cells open (the sky is closed higher up, or not at all).
pub fn roof_over(w: &World, feet: (i32, i32, i32)) -> Option<(i32, i32, i32)> {
    let tree = |k: data::BlockKind| {
        ["leaves", "logs"]
            .iter()
            .filter_map(|t| data::generated::tags::block_tag(t))
            .any(|ks| ks.contains(&k))
    };
    (feet.1 + 2..feet.1 + 2 + ROOF_REACH)
        .map(|y| (feet.0, y, feet.2))
        .find(|c| {
            w.block_at(world::BlockPos::new(c.0, c.1, c.2))
                .is_some_and(|k| {
                    !matches!(
                        k,
                        data::BlockKind::Air | data::BlockKind::CaveAir | data::BlockKind::Vine
                    ) && !tree(k)
                })
        })
}

/// Why a throw due cannot be made here and now, or `None` when it can.
pub fn blocked(w: &World, rules: &EyeRules) -> Option<String> {
    blocked_except(w, rules, &[])
}

/// `blocked` with the foes in `passed` no reason to wait (`FOE_WAIT_TICKS`).
pub fn blocked_except(w: &World, rules: &EyeRules, passed: &[i32]) -> Option<String> {
    if !in_overworld(w) {
        return Some("not in the overworld".to_owned());
    }
    if craft::count(w, ItemKind::EnderEye) == 0 {
        return Some("no eye held".to_owned());
    }
    if !world::stage::open_sky(w) {
        return Some(NO_SKY.to_owned());
    }
    if let Some((id, kind, _)) = crate::defend::nearest_foe_except(w, rules.hostile_clear, passed) {
        return Some(format!("a {kind:?} ({id}) within {}", rules.hostile_clear));
    }
    if !rules.night_throws && w.is_night() == Some(true) {
        return Some("night".to_owned());
    }
    None
}

/// Whether an end portal frame is on record within `frame_chunks` (the eyes' work is over).
pub fn frames_seen(w: &World, rules: &EyeRules) -> bool {
    !world::stage::kind_near(w, BlockKind::EndPortalFrame, rules.frame_chunks).is_empty()
}

/// The first solid block seen (loaded, with a collision box, a face showing) in the column `out`
/// along `dir` from the feet, from the feet's level up `up` over them.
fn column_blocked(
    w: &World,
    feet: [f64; 3],
    dir: [f64; 2],
    out: f64,
    up: f64,
) -> Option<path::Cell> {
    let x = (feet[0] + dir[0] * out).floor() as i32;
    let z = (feet[2] + dir[1] * out).floor() as i32;
    let (low, high) = (feet[1].floor() as i32, (feet[1] + up).floor() as i32);
    (low..=high).map(|y| (x, y, z)).find(|&(x, y, z)| {
        w.state_at(world::BlockPos::new(x, y, z)).is_some()
            && w.solid(x, y, z).is_some()
            && crate::escape::exposed(w, (x, y, z))
    })
}

/// The first solid block seen in the column the eye drops through: `apex_out` along `bearing`
/// from the feet, from the feet's level up to `apex_up` over them. A canopy or a cliff there holds
/// the dropped eye out of reach (Q5's parity 45688030470); `None` when the column is clear.
pub fn apex_blocked(
    w: &World,
    feet: [f64; 3],
    bearing: [f64; 2],
    rules: &EyeRules,
) -> Option<path::Cell> {
    column_blocked(w, feet, unit(bearing)?, rules.apex_out, rules.apex_up)
}

/// The eight sides, east first, turning counter-clockwise.
fn sides() -> impl Iterator<Item = [f64; 2]> {
    (0..8).map(|i| {
        let a = f64::from(i) * std::f64::consts::FRAC_PI_4;
        [a.cos(), a.sin()]
    })
}

/// The blocked columns of the ring the first throw's eye could come down in (no bearing yet):
/// each of the eight sides, `ring_from` to `ring_to` out, the feet's level up `ring_up`; one cell
/// for each side blocked, the nearest out. Q4's race 45698008920: a canopy 12 out caught throw 1.
pub fn ring_blocked(w: &World, feet: [f64; 3], rules: &EyeRules) -> Vec<path::Cell> {
    sides()
        .filter_map(|d| {
            (rules.ring_from..=rules.ring_to)
                .find_map(|r| column_blocked(w, feet, d, f64::from(r), rules.ring_up))
        })
        .collect()
}

fn tree_block(k: BlockKind) -> bool {
    ["leaves", "logs"]
        .iter()
        .filter_map(|t| data::generated::tags::block_tag(t))
        .any(|ks| ks.contains(&k))
}

/// The log and leaf blocks seen (a face showing) within `r` on the plane of `(x, z)`, from one
/// over `y` up `apex_up`: what could catch an eye coming down near there.
fn trees_around(w: &World, (x, y, z): path::Cell, r: i32, rules: &EyeRules) -> Vec<path::Cell> {
    let top = y + rules.apex_up.ceil() as i32;
    (x - r..=x + r)
        .flat_map(|cx| (z - r..=z + r).map(move |cz| (cx, cz)))
        .flat_map(|(cx, cz)| (y + 1..=top).map(move |cy| (cx, cy, cz)))
        .filter(|&(cx, cy, cz)| {
            w.block_at(world::BlockPos::new(cx, cy, cz))
                .is_some_and(tree_block)
                && crate::escape::exposed(w, (cx, cy, cz))
        })
        .collect()
}

/// Before the first throw (no bearing to check its drop): a log or leaf within `first_clear` of
/// the feet over their level, the nearest first, or `None` when the spot is open.
pub fn trees_near(w: &World, feet: [f64; 3], rules: &EyeRules) -> Option<path::Cell> {
    let c = path::feet_cell(feet);
    trees_around(w, c, rules.first_clear, rules)
        .into_iter()
        .min_by_key(|t| ((t.0 - c.0).pow(2) + (t.2 - c.2).pow(2), *t))
}

/// What keeps the first throw from here: a blocked column of the ring, else a tree near the feet.
pub fn first_blocked(w: &World, feet: [f64; 3], rules: &EyeRules) -> Option<path::Cell> {
    ring_blocked(w, feet, rules)
        .into_iter()
        .next()
        .or_else(|| trees_near(w, feet, rules))
}

/// The most open of the eight points `open_walk` out: the fewest sides of its ring blocked, then
/// the fewest logs and leaves within `first_clear` (the first of a tie, east first).
pub fn open_side(w: &World, feet: [f64; 3], rules: &EyeRules) -> path::Cell {
    open_side_untried(w, feet, rules, &[])
}

/// Wall blocks dug a throw to get out from under a roof with no way out: a hut's wall is two
/// (head and feet), leaves behind it two more.
pub const DIG_OUTS: u32 = 8;

/// Whether a walk to open sky is a way out: the route check passed and the search did not run
/// out of ground (`Status::None`: every cell it can stand on from here was tried, so the route
/// is the inside of an enclosure; `route_now` says yes to it for an explore).
#[must_use]
pub fn walk_out(routed: bool, status: Option<path::Status>) -> bool {
    routed && status != Some(path::Status::None)
}

/// What `blocked` says under a roof or a canopy.
pub const NO_SKY: &str = "no open sky over the feet";

/// Is a throw made with no open sky over the feet: asked for (`max` over 0), by day, its walks
/// to open ground spent, and `waited` ticks or more since the sky was first missed. An eye
/// flies through leaves (it has no collision); the wait had no end: race 50660661931 lane 0
/// (jungle) spent its 12 walks by 21,440 and waited under the trees at (-158, 63, -222) to
/// no-progress at 44,980, and race 50664773303 lane 1 did the same at (-170, 63, -227).
#[must_use]
pub fn sky_waived(max: u64, waited: u64, walks_left: bool, day: bool) -> bool {
    max > 0 && day && !walks_left && waited >= max
}

/// Whether a due throw under cover is a surface throw: the feet at `roof_min_y` or over it, or,
/// with `hold`, any of this throw's walks to open ground made. Race 50751516723 lane 0 (jungle):
/// its second walk ended in a pit at (-177, 56, -163), 4 under the line, and with the roof rule,
/// the walks and the wait's end all off there it waited 23,900 ticks to no-progress.
#[must_use]
pub fn on_surface(feet_y: i32, roof_min_y: i32, hold: bool, walks: u32) -> bool {
    feet_y >= roof_min_y || (hold && walks > 0)
}

/// Whether a throw just made gives the next one its walks and roof digs back: any were spent.
#[must_use]
pub fn throw_resets(walks: u32, digs: u32) -> bool {
    walks > 0 || digs > 0
}

/// `open_side` over the sides whose point is not in `tried`: a walk that found no way is not
/// asked for again. Race 50594419531 lane 0: four walks to one point 16 east of the portal in 60
/// ticks, each NoPath, then the throw waited 20,620 ticks under the jungle's canopy. Every side
/// tried: the feet's cell (no walk).
pub fn open_side_untried(
    w: &World,
    feet: [f64; 3],
    rules: &EyeRules,
    tried: &[path::Cell],
) -> path::Cell {
    let c = path::feet_cell(feet);
    sides()
        .enumerate()
        .filter(|(_, d)| {
            let p = path::feet_cell([
                feet[0] + d[0] * rules.open_walk,
                feet[1],
                feet[2] + d[1] * rules.open_walk,
            ]);
            !tried.contains(&p)
        })
        .map(|(i, d)| {
            let at = [
                feet[0] + d[0] * rules.open_walk,
                feet[1],
                feet[2] + d[1] * rules.open_walk,
            ];
            let p = path::feet_cell(at);
            (
                rules.open_dry && open_wet(w, p),
                ring_blocked(w, at, rules).len(),
                trees_around(w, p, rules.first_clear, rules).len(),
                i,
                p,
            )
        })
        .min()
        .map_or(c, |(_, _, _, _, p)| p)
}

/// Whether a walk's point stands in or on water: its feet cell or one of the two under it is
/// water. Race 50560223331 lanes 1 and 3: the most open point 16 out was a pool, every throw was
/// begun afloat and cut by the swim out, twelve walks over.
pub fn open_wet(w: &World, p: path::Cell) -> bool {
    (0..=2).any(|d| {
        w.block_at(world::BlockPos::new(p.0, p.1 - d, p.2)) == Some(data::BlockKind::Water)
    })
}

/// Where a throw stands.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Phase {
    /// The eye being put in hand and the look settled.
    Aim { since: u64 },
    /// `use_item` sent: waiting for the eye entity.
    Sent { at: u64 },
    /// Following the eye.
    Flying { since: u64 },
    /// The eye gone at `pos`: waiting for its dropped item.
    Ended { at: u64, pos: [f64; 3] },
    /// Walking to the dropped eye.
    Pickup {
        item: i32,
        since: u64,
        walks: u32,
        walk: Box<Walk>,
        /// The drop's height and the tick it last changed: at rest once unchanged `rest_ticks`.
        #[serde(default)]
        rest: Option<(f64, u64)>,
    },
    /// A drop at rest out of reach, fetched with a pillar.
    Climb(Box<Climb>),
}

/// Whether a drop at `y` has come to rest more than `rest_rise` over the feet, out of reach.
/// `rest` is updated with the height and the tick it last changed.
fn rests_high(
    rest: &mut Option<(f64, u64)>,
    y: f64,
    feet_y: f64,
    rules: &EyeRules,
    tick: u64,
) -> bool {
    match rest {
        Some((h, _)) if (*h - y).abs() < 1e-3 => {}
        _ => *rest = Some((y, tick)),
    }
    rest.is_some_and(|(h, since)| {
        tick.saturating_sub(since) >= rules.rest_ticks && h - feet_y > rules.rest_rise
    })
}

/// Why a throw failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ThrowFailure {
    /// No eye held.
    NoEye,
    /// No eye entity came within `answer_ticks` of the use.
    NotSeen,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThrowStatus {
    Running,
    Done,
    Failed(ThrowFailure),
}

/// How a throw's eye ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum End {
    /// Dropped and picked up again.
    Kept,
    /// Dropped and not picked up (out of reach, no way, or the time ran out).
    Lost,
    /// Broken in the air.
    Shattered,
}

/// A throw: aim, use, follow, read, pick up (`Task::Throw`).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Throw {
    pub why: Why,
    pub yaw: f64,
    pub pitch: f32,
    pub started: u64,
    pub phase: Phase,
    /// Eyes held when the use went.
    pub eyes_before: i32,
    /// Eye entities and dropped eyes there before the throw: never the throw's own.
    pub old_eyes: Vec<i32>,
    pub old_items: Vec<i32>,
    pub flight: Flight,
    /// The flight's reading, once taken.
    pub read: bool,
    pub end: Option<End>,
}

/// One tick of a throw: the controls, the act, how it stands, a reading when the flight ended,
/// and the notes to write.
#[derive(Clone, Debug)]
pub struct ThrowOut {
    pub controls: Controls,
    pub acts: Vec<Act>,
    pub status: ThrowStatus,
    pub reading: Option<Line>,
    pub said: Vec<(String, String)>,
}

fn ids_of(w: &World, f: impl Fn(&world::Entity) -> bool) -> Vec<i32> {
    w.entities
        .iter()
        .filter(|(_, e)| f(e))
        .map(|(id, _)| *id)
        .collect()
}

fn dropped_eye(e: &world::Entity) -> bool {
    e.kind == EntityKind::Item && e.item().is_some_and(|(k, _)| k == ItemKind::EnderEye)
}

fn flat(a: [f64; 3], b: [f64; 3]) -> f64 {
    (a[0] - b[0]).hypot(a[2] - b[2])
}

/// Where a climb to a high drop stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ClimbStage {
    /// Walking on the ground to the drop's column (or beside it).
    Approach,
    /// No walk near enough: a level cut toward the drop's column, a block at a time.
    Cut,
    /// The pillar going up: jump, and a block into the cell the feet left.
    Up,
    /// At the drop's height: waiting for the pickup.
    Wait,
    /// The pillar's own blocks dug back, top first.
    Down,
}

/// A dropped eye at rest out of reach on a canopy or a ledge (Q4's overland races: both throws
/// a bot made rested 9 up), fetched with a pillar of held filler and the pillar dug back down.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Climb {
    pub item: i32,
    pub since: u64,
    pub stage: ClimbStage,
    /// The cells the pillar laid, lowest first.
    pub placed: Vec<path::Cell>,
    /// The feet cell the jump left from.
    pub base: Option<path::Cell>,
    pub clicked_at: Option<u64>,
    pub walk: Option<Walk>,
    pub dig: Option<crate::dig::Dig>,
    pub picked: bool,
    pub down_since: Option<u64>,
    /// Steps the cut has made toward the drop, and the cell it is stepping into.
    #[serde(default)]
    pub cuts: u32,
    #[serde(default)]
    pub step: Option<path::Cell>,
    /// When the step began, and the floors laid under steps.
    #[serde(default)]
    pub step_since: Option<u64>,
    #[serde(default)]
    pub floors: u32,
}

/// What a climb's tick gives the throw.
pub struct ClimbOut {
    pub controls: Controls,
    pub acts: Vec<Act>,
    pub said: Vec<(String, String)>,
    /// `Some(picked)` once the climb is over.
    pub over: Option<bool>,
}

fn filler(w: &World) -> Option<ItemKind> {
    crate::pearls::BURROW_BLOCKS
        .iter()
        .copied()
        .find(|k| craft::count(w, *k) > 0)
}

fn open_cell(w: &World, (x, y, z): path::Cell) -> bool {
    w.state_at(world::BlockPos::new(x, y, z)).is_some() && w.solid(x, y, z).is_none()
}

/// The next cell of a level cut from `feet` toward the column under `p`: a step on the axis
/// it is furthest off on.
fn cut_step(feet: path::Cell, p: [f64; 3]) -> path::Cell {
    let dx = p[0].floor() as i32 - feet.0;
    let dz = p[2].floor() as i32 - feet.2;
    if dx.abs() >= dz.abs() {
        (feet.0 + dx.signum(), feet.1, feet.2)
    } else {
        (feet.0, feet.1, feet.2 + dz.signum())
    }
}

/// A cut's step is done this near its cell's middle, on the plane.
const CUT_STEP_DONE: f64 = 0.3;
/// Looking well down to lay a floor against the side of the block under the feet.
const CUT_FLOOR_PITCH: f32 = 75.0;

/// The face of the block under `feet` that looks toward `next` (0 down, 1 up, 2 north, 3 south,
/// 4 west, 5 east): a block placed on it fills the cell under `next`.
fn side_face(feet: path::Cell, next: path::Cell) -> i8 {
    match (next.0 - feet.0, next.2 - feet.2) {
        (1, _) => 5,
        (-1, _) => 4,
        (_, 1) => 3,
        _ => 2,
    }
}

/// Lava or water seen in a cell next to `c` (or in it): a cut there would let it in.
fn near_fluid(w: &World, (x, y, z): path::Cell) -> bool {
    [
        (0, 0, 0),
        (1, 0, 0),
        (-1, 0, 0),
        (0, 1, 0),
        (0, -1, 0),
        (0, 0, 1),
        (0, 0, -1),
    ]
    .iter()
    .any(|(dx, dy, dz)| {
        matches!(
            w.block_at(world::BlockPos::new(x + dx, y + dy, z + dz)),
            Some(BlockKind::Lava | BlockKind::Water)
        )
    })
}

impl Climb {
    pub fn new(item: i32, tick: u64) -> Self {
        Self {
            item,
            since: tick,
            stage: ClimbStage::Approach,
            placed: Vec::new(),
            base: None,
            clicked_at: None,
            walk: None,
            dig: None,
            picked: false,
            down_since: None,
            cuts: 0,
            step: None,
            step_since: None,
            floors: 0,
        }
    }

    fn down(&mut self, tick: u64) {
        self.stage = ClimbStage::Down;
        self.down_since = Some(tick);
        self.walk = None;
        self.dig = None;
    }

    /// One tick. `eyes_before` tells a pickup the packets missed (the eye back in hand).
    pub fn step(&mut self, w: &World, rules: &EyeRules, eyes_before: i32, tick: u64) -> ClimbOut {
        let mut out = ClimbOut {
            controls: Controls {
                yaw: w.controls.yaw,
                ..Controls::default()
            },
            acts: Vec::new(),
            said: Vec::new(),
            over: None,
        };
        let Some(body) = w.body else {
            out.over = Some(self.picked);
            return out;
        };
        let feet = path::feet_cell(body.pos);
        let lying = w.entities.get(&self.item).map(|e| e.pos);
        if !self.picked && self.stage != ClimbStage::Down {
            let picked = w.pickups.iter().any(|p| p.item_entity == self.item)
                || (lying.is_none() && craft::count(w, ItemKind::EnderEye) >= eyes_before);
            if picked {
                self.picked = true;
                out.said.push((
                    "eye fetched from a canopy".to_owned(),
                    format!(
                        "picked up {} ticks into the climb, {} blocks up; eyes held {}",
                        tick.saturating_sub(self.since),
                        self.placed.len(),
                        craft::count(w, ItemKind::EnderEye)
                    ),
                ));
                self.down(tick);
            } else if lying.is_none() {
                out.said.push((
                    "eye fetch given up".to_owned(),
                    "the drop is gone and no eye came back".to_owned(),
                ));
                self.down(tick);
            } else if tick.saturating_sub(self.since) > rules.climb_ticks {
                out.said.push((
                    "eye fetch given up".to_owned(),
                    format!(
                        "not picked up in {} ticks, {} blocks up",
                        rules.climb_ticks,
                        self.placed.len()
                    ),
                ));
                self.down(tick);
            }
        }
        match self.stage {
            ClimbStage::Approach => {
                let Some(p) = lying else {
                    self.down(tick);
                    return out;
                };
                let off = flat(p, body.pos);
                let column = (p[0].floor() as i32, p[2].floor() as i32);
                if (feet.0, feet.2) == column {
                    self.stage = ClimbStage::Up;
                    out.said.push((
                        "eye fetch: pillar up".to_owned(),
                        format!(
                            "from {feet:?}, the drop {:.1} over the feet; {off:.2} off",
                            p[1] - body.pos[1]
                        ),
                    ));
                    return out;
                }
                let target = path::feet_cell([p[0], body.pos[1], p[2]]);
                let walk = self.walk.get_or_insert_with(|| {
                    Walk::new(
                        target,
                        Goal::Near {
                            pos: target,
                            range: 1.0,
                        },
                        Arrive::Goal,
                        tick,
                    )
                });
                let (c, status) = walk.step(w, tick);
                let (acts, said) = walk.take_out();
                out.acts.extend(acts);
                out.said.extend(said);
                out.controls = c;
                match status {
                    TaskStatus::Running => {}
                    TaskStatus::Done | TaskStatus::Failed(_) => {
                        // Not beside the column (Q4's race 45732530352 lane 0: NoPath, 12 off;
                        // 45740169100 lane 0: a pillar begun 3.2 off never reached the pickup): a
                        // cut the rest of the way. A pillar is never begun further off.
                        self.walk = None;
                        self.stage = ClimbStage::Cut;
                        out.said.push((
                            "eye fetch: cut toward the drop".to_owned(),
                            format!(
                                "the walk ended {off:.1} off ({status:?}), over the {} a pillar starts from: a level cut from {feet:?}, {} blocks at most",
                                rules.climb_beside, rules.climb_cut_max
                            ),
                        ));
                    }
                }
            }
            ClimbStage::Cut => {
                let Some(p) = lying else {
                    self.down(tick);
                    return out;
                };
                // On to the drop's own column (race CI 45741807583: a pillar beside it, 1.18 off on
                // the diagonal, rose 6 and never took the eye): its perch is dug from under and the
                // eye falls onto the head.
                if (feet.0, feet.2) == (p[0].floor() as i32, p[2].floor() as i32) {
                    self.stage = ClimbStage::Up;
                    self.walk = None;
                    self.dig = None;
                    out.said.push((
                        "eye fetch: pillar up".to_owned(),
                        format!(
                            "from {feet:?} after a cut of {} ({} floors laid), the drop {:.1} over the feet; {:.2} off",
                            self.cuts,
                            self.floors,
                            p[1] - body.pos[1],
                            flat(p, body.pos)
                        ),
                    ));
                    return out;
                }
                let next = match self.step {
                    Some(s) => s,
                    None => {
                        if self.cuts >= rules.climb_cut_max {
                            out.said.push((
                                "eye fetch given up".to_owned(),
                                format!(
                                    "the cut made {} steps and is {:.1} off the drop",
                                    self.cuts,
                                    flat(p, body.pos)
                                ),
                            ));
                            self.down(tick);
                            return out;
                        }
                        let s = cut_step(feet, p);
                        self.step = Some(s);
                        s
                    }
                };
                // The feet and head cells of the step, dug while solid; never into lava or water.
                let head = (next.0, next.1 + 1, next.2);
                if let Some(c) = [next, head].into_iter().find(|c| !open_cell(w, *c)) {
                    if near_fluid(w, c) {
                        out.said.push((
                            "eye fetch given up".to_owned(),
                            format!("the cut at {c:?} would open lava or water"),
                        ));
                        self.down(tick);
                        return out;
                    }
                    let dig = self
                        .dig
                        .get_or_insert_with(|| crate::dig::Dig::new(w, c, tick));
                    if dig.target != c {
                        *dig = crate::dig::Dig::new(w, c, tick);
                    }
                    let (ctl, act, status) = dig.step(w, tick);
                    out.controls = Controls {
                        forward: false,
                        jump: false,
                        ..ctl
                    };
                    out.acts.extend(act);
                    if !matches!(status, crate::dig::DigStatus::Running) {
                        self.dig = None;
                    }
                    return out;
                }
                self.dig = None;
                let centre = [f64::from(next.0) + 0.5, f64::from(next.2) + 0.5];
                let to = [centre[0] - body.pos[0], centre[1] - body.pos[2]];
                if feet == next && norm(to) <= CUT_STEP_DONE {
                    self.cuts += 1;
                    self.step = None;
                    self.step_since = None;
                    return out;
                }
                let since = *self.step_since.get_or_insert(tick);
                if tick.saturating_sub(since) > rules.climb_step_ticks {
                    out.said.push((
                        "eye fetch given up".to_owned(),
                        format!(
                            "the step of the cut into {next:?} took over {} ticks",
                            rules.climb_step_ticks
                        ),
                    ));
                    self.down(tick);
                    return out;
                }
                // No floor under the step (45740169100 lane 0: the step's walk had no path): one
                // laid from held filler against the side of the floor under the feet.
                let floor = (next.0, next.1 - 1, next.2);
                let yaw = yaw_of(to);
                if feet != next && open_cell(w, floor) {
                    let Some(block) = filler(w) else {
                        out.said.push((
                            "eye fetch given up".to_owned(),
                            format!("no floor under the cut's step {next:?} and no filler held"),
                        ));
                        self.down(tick);
                        return out;
                    };
                    if let Hold::Act(a) = hold::toward(w, block) {
                        out.acts.push(a);
                        return out;
                    }
                    out.controls = Controls {
                        yaw,
                        sneak: true,
                        pitch: Some(CUT_FLOOR_PITCH),
                        ..Controls::default()
                    };
                    if body.on_ground
                        && w.click.is_none()
                        && self
                            .clicked_at
                            .is_none_or(|t| tick.saturating_sub(t) >= rules.climb_every)
                    {
                        out.acts.push(Act::UseOn {
                            pos: world::BlockPos::new(feet.0, feet.1 - 1, feet.2),
                            face: side_face(feet, next),
                        });
                        self.clicked_at = Some(tick);
                        self.floors += 1;
                    }
                    return out;
                }
                // A direct step into the cell, no route: the cut is the way.
                out.controls = Controls {
                    forward: true,
                    yaw,
                    ..Controls::default()
                };
            }
            ClimbStage::Up => {
                let Some(p) = lying else {
                    self.down(tick);
                    return out;
                };
                if self.placed.is_empty()
                    && body.on_ground
                    && flat(p, body.pos) > rules.climb_beside
                {
                    // Never a pillar further off than the pickup reaches: a cut nearer first.
                    self.stage = ClimbStage::Cut;
                    out.said.push((
                        "eye fetch: cut toward the drop".to_owned(),
                        format!(
                            "{:.1} off, over the {} a pillar starts from: a level cut from {feet:?}",
                            flat(p, body.pos),
                            rules.climb_beside
                        ),
                    ));
                    return out;
                }
                if body.on_ground {
                    // A click that laid nothing: the jump came down where it left.
                    if let Some(b) = self.base
                        && feet.1 == b.1
                        && self.placed.last() == Some(&b)
                        && open_cell(w, b)
                    {
                        self.placed.pop();
                    }
                    self.base = Some(feet);
                    if body.pos[1] >= p[1] - rules.climb_within {
                        self.stage = ClimbStage::Wait;
                        return out;
                    }
                }
                let head = (feet.0, feet.1 + 2, feet.2);
                if body.on_ground
                    && !open_cell(w, head)
                    && w.state_at(world::BlockPos::new(head.0, head.1, head.2))
                        .is_some()
                {
                    // Leaves (or the ledge) over the head: dug through, the drop's own perch too.
                    let dig = self
                        .dig
                        .get_or_insert_with(|| crate::dig::Dig::new(w, head, tick));
                    let (c, act, status) = dig.step(w, tick);
                    out.controls = c;
                    out.acts.extend(act);
                    if !matches!(status, crate::dig::DigStatus::Running) {
                        // Ended with the block still there: a fresh dig next tick.
                        self.dig = None;
                    }
                    return out;
                }
                self.dig = None;
                let Some(block) = filler(w) else {
                    out.said.push((
                        "eye fetch given up".to_owned(),
                        format!("no filler held, {} blocks up", self.placed.len()),
                    ));
                    self.down(tick);
                    return out;
                };
                if let Hold::Act(a) = hold::toward(w, block) {
                    out.acts.push(a);
                    return out;
                }
                out.controls = Controls {
                    jump: body.on_ground,
                    pitch: Some(crate::endermen::EYES_DOWN),
                    yaw: w.controls.yaw,
                    ..Controls::default()
                };
                if let Some(b) = self.base
                    && !body.on_ground
                    && body.pos[1] >= f64::from(b.1) + 1.0
                    && open_cell(w, b)
                    && w.click.is_none()
                    && self
                        .clicked_at
                        .is_none_or(|t| tick.saturating_sub(t) >= rules.climb_every)
                {
                    out.acts.push(Act::UseOn {
                        pos: world::BlockPos::new(b.0, b.1 - 1, b.2),
                        face: 1,
                    });
                    self.clicked_at = Some(tick);
                    if self.placed.last() != Some(&b) {
                        self.placed.push(b);
                    }
                }
            }
            ClimbStage::Wait => {
                // Still on the top, looking at the drop: the pickup comes on its own.
                out.controls.pitch = Some(0.0);
                if lying.is_some_and(|p| {
                    body.pos[1] < p[1] - rules.climb_within - 0.5
                        || (self.placed.is_empty() && flat(p, body.pos) > rules.climb_beside)
                }) {
                    // Below it again, or (on the ground) not beside it: back to the climb, whose
                    // first check sends a far one to the cut.
                    self.stage = ClimbStage::Up;
                }
            }
            ClimbStage::Down => {
                let over_time = self
                    .down_since
                    .is_some_and(|t| tick.saturating_sub(t) > rules.climb_ticks);
                // The top block laid, when it is still there; one already gone is passed.
                while let Some(&top) = self.placed.last() {
                    if open_cell(w, top) {
                        self.placed.pop();
                        self.dig = None;
                    } else {
                        break;
                    }
                }
                let Some(&top) = self.placed.last() else {
                    out.said.push((
                        "eye fetch: back down".to_owned(),
                        format!("at {feet:?}, the pillar dug"),
                    ));
                    out.over = Some(self.picked);
                    return out;
                };
                if over_time {
                    out.said.push((
                        "eye fetch: back down given up".to_owned(),
                        format!(
                            "{} blocks left at {top:?} after {} ticks",
                            self.placed.len(),
                            rules.climb_ticks
                        ),
                    ));
                    out.over = Some(self.picked);
                    return out;
                }
                // Landed on the next block down before it is dug (the fall takes a few ticks).
                if !body.on_ground || feet.1 != top.1 + 1 {
                    return out;
                }
                let dig = self
                    .dig
                    .get_or_insert_with(|| crate::dig::Dig::new(w, top, tick));
                let (c, act, status) = dig.step(w, tick);
                if !matches!(status, crate::dig::DigStatus::Running) {
                    // Ended with the block still there: a fresh dig next tick.
                    self.dig = None;
                }
                out.controls = Controls {
                    forward: false,
                    jump: false,
                    ..c
                };
                out.acts.extend(act);
            }
        }
        out
    }
}

/// A walk to a dropped item's cell: where it lies within the pickup box.
fn pickup_walk(pos: [f64; 3], rise: i32, tick: u64) -> Walk {
    let cell = path::feet_cell(pos);
    Walk::new(
        cell,
        Goal::Pickup {
            pos: cell,
            range: path::DIAGONAL_COST,
            rise,
        },
        Arrive::Goal,
        tick,
    )
}

impl Throw {
    pub fn new(
        w: &World,
        why: Why,
        bearing: Option<[f64; 2]>,
        rules: &EyeRules,
        tick: u64,
    ) -> Self {
        let yaw = bearing.map_or_else(|| w.controls.yaw, yaw_of);
        Self {
            why,
            yaw,
            pitch: rules.throw_pitch,
            started: tick,
            phase: Phase::Aim { since: tick },
            eyes_before: craft::count(w, ItemKind::EnderEye),
            old_eyes: ids_of(w, |e| e.kind == EntityKind::EyeOfEnder),
            old_items: ids_of(w, dropped_eye),
            flight: Flight {
                from: w.body.map_or([0.0; 3], |b| b.pos),
                ..Flight::default()
            },
            read: false,
            end: None,
        }
    }

    fn look(&self) -> Controls {
        Controls {
            yaw: self.yaw,
            pitch: Some(self.pitch),
            ..Controls::default()
        }
    }

    pub fn step(&mut self, w: &World, rules: &EyeRules, tick: u64) -> ThrowOut {
        let mut out = ThrowOut {
            controls: self.look(),
            acts: Vec::new(),
            status: ThrowStatus::Running,
            reading: None,
            said: Vec::new(),
        };
        let feet = w.body.map_or(self.flight.from, |b| b.pos);
        match &mut self.phase {
            Phase::Aim { since } => {
                match hold::toward(w, ItemKind::EnderEye) {
                    Hold::Held => {}
                    Hold::Act(a) => out.acts.push(a),
                    Hold::Wait => {}
                    Hold::Missing => out.status = ThrowStatus::Failed(ThrowFailure::NoEye),
                }
                if hold::held_item(w) == Some(ItemKind::EnderEye)
                    && w.inventory.carried.is_none()
                    && out.acts.is_empty()
                    && tick.saturating_sub(*since) >= rules.settle_ticks
                {
                    self.eyes_before = craft::count(w, ItemKind::EnderEye);
                    self.old_eyes = ids_of(w, |e| e.kind == EntityKind::EyeOfEnder);
                    self.old_items = ids_of(w, dropped_eye);
                    self.flight.from = feet;
                    self.phase = Phase::Sent { at: tick };
                    out.acts.push(Act::UseItem);
                }
            }
            Phase::Sent { at } => {
                let middle = [feet[0], feet[1] + 0.9, feet[2]];
                let own = w
                    .entities
                    .iter()
                    .filter(|(id, e)| {
                        e.kind == EntityKind::EyeOfEnder && !e.dead && !self.old_eyes.contains(id)
                    })
                    .map(|(id, e)| {
                        let d = (0..3).map(|i| (e.pos[i] - middle[i]).powi(2)).sum::<f64>();
                        (d.sqrt(), *id, e.pos)
                    })
                    .filter(|(d, _, _)| *d <= rules.seen_within)
                    .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
                if let Some((_, id, pos)) = own {
                    self.flight.id = id;
                    self.flight.push(pos);
                    self.phase = Phase::Flying { since: tick };
                } else if tick.saturating_sub(*at) > rules.answer_ticks {
                    let now = craft::count(w, ItemKind::EnderEye);
                    out.said.push((
                        "eye not seen".to_owned(),
                        format!(
                            "no eye entity within {} of the feet {} ticks after the use; eyes held {} (before {})",
                            rules.seen_within, rules.answer_ticks, now, self.eyes_before
                        ),
                    ));
                    out.status = ThrowStatus::Failed(ThrowFailure::NotSeen);
                }
            }
            Phase::Flying { since } => {
                let live = w
                    .entities
                    .get(&self.flight.id)
                    .filter(|e| !e.dead)
                    .map(|e| e.pos);
                if let Some(p) = live {
                    self.flight.push(p);
                }
                if live.is_none() || tick.saturating_sub(*since) > rules.flight_max {
                    let pos = self.flight.samples.last().copied().unwrap_or(feet);
                    out.reading = self.flight.reading(rules);
                    self.read = true;
                    let first = self.flight.samples.first().copied().unwrap_or(pos);
                    let what = match out.reading {
                        Some(l) if l.is_point() => format!(
                            "eye flight: sank within {} at ({:.1}, {:.1}): the stronghold is under it",
                            rules.near_radius, l.from[0], l.from[1]
                        ),
                        Some(l) => format!(
                            "eye flight: heading {:.2} (yaw), spread {:.2} deg",
                            yaw_of(l.dir),
                            l.spread.to_degrees()
                        ),
                        None => "eye flight: no line".to_owned(),
                    };
                    out.said.push((
                        what,
                        format!(
                            "{} positions over {} ticks, ({:.1}, {:.1}, {:.1}) to ({:.1}, {:.1}, {:.1}){}",
                            self.flight.samples.len(),
                            tick.saturating_sub(*since),
                            first[0],
                            first[1],
                            first[2],
                            pos[0],
                            pos[1],
                            pos[2],
                            if live.is_some() { "; still flying at the cap" } else { "" }
                        ),
                    ));
                    self.phase = Phase::Ended { at: tick, pos };
                }
            }
            Phase::Ended { at, pos } => {
                let drop = w
                    .entities
                    .iter()
                    .filter(|(id, e)| dropped_eye(e) && !self.old_items.contains(id))
                    .map(|(id, e)| (flat(e.pos, *pos), *id, e.pos))
                    .filter(|(d, _, _)| *d <= rules.drop_radius)
                    .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
                if let Some((_, item, at_pos)) = drop {
                    let reach = flat(at_pos, feet);
                    let rise = (at_pos[1] - feet[1]).abs();
                    if reach <= rules.pickup_radius {
                        out.said.push((
                            format!(
                                "eye ended: dropped at ({:.1}, {:.1}, {:.1})",
                                at_pos[0], at_pos[1], at_pos[2]
                            ),
                            format!("{reach:.1} off on the plane, {rise:.1} in height: walk to it"),
                        ));
                        self.phase = Phase::Pickup {
                            item,
                            since: tick,
                            walks: 1,
                            walk: Box::new(pickup_walk(at_pos, rules.pickup_rise, tick)),
                            rest: None,
                        };
                    } else {
                        out.said.push((
                            "eye ended: dropped out of reach".to_owned(),
                            format!(
                                "{reach:.1} off, over the {} pickup radius: lost",
                                rules.pickup_radius
                            ),
                        ));
                        self.end = Some(End::Lost);
                        out.status = ThrowStatus::Done;
                    }
                } else if tick.saturating_sub(*at) > rules.drop_grace {
                    out.said.push((
                        format!(
                            "eye ended: shattered at ({:.1}, {:.1}, {:.1})",
                            pos[0], pos[1], pos[2]
                        ),
                        format!(
                            "no dropped eye within {} in {} ticks",
                            rules.drop_radius, rules.drop_grace
                        ),
                    ));
                    self.end = Some(End::Shattered);
                    out.status = ThrowStatus::Done;
                }
            }
            Phase::Pickup {
                item,
                since,
                walks,
                walk,
                rest,
            } => {
                let picked = w.pickups.iter().any(|p| p.item_entity == *item);
                let lying = w.entities.get(item).map(|e| e.pos);
                let back = craft::count(w, ItemKind::EnderEye) >= self.eyes_before;
                let high =
                    !picked && lying.is_some_and(|p| rests_high(rest, p[1], feet[1], rules, tick));
                if picked || (lying.is_none() && back) {
                    out.said.push((
                        "eye picked up".to_owned(),
                        format!(
                            "{} ticks after it dropped; eyes held {}",
                            tick.saturating_sub(*since),
                            craft::count(w, ItemKind::EnderEye)
                        ),
                    ));
                    self.end = Some(End::Kept);
                    out.status = ThrowStatus::Done;
                } else if let (true, Some(p)) = (high, lying)
                    && p[1] - feet[1] <= rules.climb_rise_max
                    && filler(w).is_some()
                {
                    // Out of reach on a canopy or a ledge, filler held: a pillar up to it.
                    out.said.push((
                        "eye at rest high: fetch it".to_owned(),
                        format!(
                            "at rest at ({:.1}, {:.1}, {:.1}), {:.1} over the feet and {:.1} off; a pillar of {:?}",
                            p[0],
                            p[1],
                            p[2],
                            p[1] - feet[1],
                            flat(p, feet),
                            filler(w)
                        ),
                    ));
                    let id = *item;
                    self.phase = Phase::Climb(Box::new(Climb::new(id, tick)));
                } else if let (true, Some(p)) = (high, lying) {
                    out.said.push((
                        "eye pickup given up: rests high".to_owned(),
                        format!(
                            "at rest at ({:.1}, {:.1}, {:.1}), {:.1} over the feet (over {}): {}",
                            p[0],
                            p[1],
                            p[2],
                            p[1] - feet[1],
                            rules.rest_rise,
                            if filler(w).is_none() {
                                "no filler held to pillar up".to_owned()
                            } else {
                                format!("over the {} a pillar climbs", rules.climb_rise_max)
                            }
                        ),
                    ));
                    self.end = Some(End::Lost);
                    out.status = ThrowStatus::Done;
                } else if lying.is_none() || tick.saturating_sub(*since) > rules.pickup_ticks {
                    out.said.push((
                        "eye pickup given up".to_owned(),
                        if lying.is_none() {
                            "the dropped eye is gone and none came back".to_owned()
                        } else {
                            format!("not picked up in {} ticks", rules.pickup_ticks)
                        },
                    ));
                    self.end = Some(End::Lost);
                    out.status = ThrowStatus::Done;
                } else {
                    let (c, status) = walk.step(w, tick);
                    let (acts, said) = walk.take_out();
                    out.acts.extend(acts);
                    out.said.extend(said);
                    out.controls = c;
                    match status {
                        TaskStatus::Running => {}
                        // A drop over the reach is not given up by walks: its rest decides (a pillar).
                        TaskStatus::Done | TaskStatus::Failed(_)
                            if *walks < rules.pickup_walks
                                || lying.is_some_and(|p| p[1] - feet[1] > rules.rest_rise) =>
                        {
                            // At the cell and not picked up (it rolled), or no way yet: walk again
                            // to where it lies now.
                            *walks += 1;
                            if let Some(p) = lying {
                                **walk = pickup_walk(p, rules.pickup_rise, tick);
                            }
                        }
                        TaskStatus::Done | TaskStatus::Failed(_) => {
                            out.said.push((
                                "eye pickup given up".to_owned(),
                                format!("{walks} walks to it ended without it ({status:?})"),
                            ));
                            self.end = Some(End::Lost);
                            out.status = ThrowStatus::Done;
                        }
                    }
                }
            }
            Phase::Climb(c) => {
                let step = c.step(w, rules, self.eyes_before, tick);
                out.controls = step.controls;
                out.acts.extend(step.acts);
                out.said.extend(step.said);
                if let Some(picked) = step.over {
                    self.end = Some(if picked { End::Kept } else { End::Lost });
                    out.status = ThrowStatus::Done;
                }
            }
        }
        out
    }
}

/// The eyes' running record on the plan (beside `Plan.fix` and `Plan.throws`).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct EyeState {
    /// Eyes thrown (a use sent with an eye in hand), and how each ended.
    pub thrown: u32,
    pub kept: u32,
    pub lost: u32,
    pub shattered: u32,
    /// Where each throw was made from, on the plane.
    pub spots: Vec<[f64; 2]>,
    /// When a throw that is due and blocked, or a craft that cannot go on, was last noted.
    pub noted_at: Option<u64>,
    /// Walks out from trees before the first throw (`open_side`).
    #[serde(default)]
    pub open_walks: u32,
    /// The throw count at which `on_surface` last held under the line (noted once a throw).
    #[serde(default)]
    pub held_under: Option<u32>,
    /// The points the roof's walks to open sky were sent to (`open_side_untried`).
    #[serde(default)]
    pub open_tried: Vec<path::Cell>,
    /// Wall blocks dug to get out from under a roof with no way out (`DIG_OUTS` a throw).
    #[serde(default)]
    pub dig_outs: u32,
    /// When a due throw first had no open sky over the feet (cleared once it has), the wait
    /// last waived, and throws made under cover in the run (`sky_wait_max`).
    #[serde(default)]
    pub sky_from: Option<u64>,
    #[serde(default)]
    pub sky_waived_from: Option<u64>,
    #[serde(default)]
    pub sky_waives: u32,
    // >>> overland and stronghold (Q4): set by `eyes_stronghold_task` once the throw spot's
    // moves are spent; the column guard then lets the throw go. Cleared at the next throw.
    #[serde(default)]
    pub force_throw: bool,
    // <<< overland and stronghold
    /// Blocks dug from over the head for a throw that waited on the open sky (`roof_digs`).
    #[serde(default)]
    pub roof_digs: u32,
    // >>> fx-late: the wait on a foe bounded (`FOE_WAIT_TICKS`). Entity ids are the session's,
    // so neither survives a resume.
    /// The foes a due throw waits on: each id, since when, and the nearest it has come.
    #[serde(skip)]
    pub foe_waits: Vec<(i32, u64, f64)>,
    /// Foes that came no nearer in `FOE_WAIT_TICKS`: no longer a reason to wait.
    #[serde(skip)]
    pub foes_passed: Vec<i32>,
    // <<< fx-late
}

/// A due throw waits on a foe within `hostile_clear` at most this long without it coming a block
/// nearer; then it is passed over. Race 47779157395 lane 1 waited from tick 23,860 to past 40,000
/// on one spider (391) and one skeleton (390) within 16 that never came (the defend rule answers
/// any that does); one minute is three of `note_every`'s notes.
pub const FOE_WAIT_TICKS: u64 = 1200;

/// What survives a resume: written beside the snapshot and read back (`Plan::eyes_kept`,
/// `Plan::restore_eyes`).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Kept {
    #[serde(default)]
    pub fix: Option<Fix>,
    #[serde(default)]
    pub throws: Vec<Line>,
    #[serde(default)]
    pub state: EyeState,
}

impl Plan {
    pub(crate) fn eye_rules(&self) -> EyeRules {
        self.table
            .as_ref()
            .map_or_else(EyeRules::default, |t| t.eyes.clone())
    }

    pub(crate) fn eyes_known<'a>(&'a self, w: &World, rules: &EyeRules) -> Known<'a> {
        Known {
            lines: &self.throws,
            fix: self.fix.as_ref(),
            spots: &self.eyes.spots,
            thrown: self.eyes.thrown,
            frames_seen: frames_seen(w, rules),
        }
    }

    fn eyes_note_due(&self, tick: u64, every: u64) -> bool {
        self.eyes
            .noted_at
            .is_none_or(|t| tick.saturating_sub(t) >= every)
    }

    /// The eyes' state to keep across a resume.
    pub fn eyes_kept(&self) -> Kept {
        Kept {
            fix: self.fix,
            throws: self.throws.clone(),
            state: self.eyes.clone(),
        }
    }

    /// The eyes' state read back on a resume, noted at tick 0 (the run's start) so a resume's
    /// carried lines are counted in the ledger.
    pub fn restore_eyes(&mut self, kept: Kept) {
        self.note(
            0,
            "eyes: restored".to_owned(),
            format!(
                "{} lines, fix {}",
                kept.throws.len(),
                kept.fix.map_or_else(
                    || "none".to_owned(),
                    |f| format!(
                        "{:.0},{:.0} (along {:.0}, across {:.0})",
                        f.point[0], f.point[1], f.err_along, f.err_across
                    )
                )
            ),
        );
        self.fix = kept.fix;
        self.throws = kept.throws;
        self.eyes = kept.state;
    }

    /// Where the overland leg should walk for the next reading (`way`), with the baseline turned
    /// counter-clockwise; `None` before the first line.
    pub fn eyes_way(&self, w: &World) -> Option<[f64; 2]> {
        let rules = self.eye_rules();
        let feet = w.body?.pos;
        way(&rules, &self.eyes_known(w, &rules), [feet[0], feet[2]], 1.0)
    }

    /// The eyes craft (19c.1), where the bot stands: the next 2x2 craft toward `eyes_target`, or
    /// `None` when no more eyes can be made (or the planner cannot go on: noted).
    pub fn eyes_craft_task(&mut self, w: &World, tick: u64) -> Option<Task> {
        let table = self.table.clone()?;
        let counts = crate::held(w);
        let row = eyes_row(&table, &counts)?;
        let target = row.provides.first().map_or(0, |(_, n)| *n);
        let wear = make::Wear::default();
        let traced = make::make_traced(&table, &counts, &|_: BlockKind| false, false, &wear, &row);
        let next = match self.traced_want(crate::keep::Sub::Eyes, &row.id, tick, traced) {
            Choice::Act(r) => match r.act {
                Some(make::Act::Craft(rec)) if make::fits_grid(rec) => Ok(rec),
                Some(_) | None => Err(format!("{} is not a 2x2 craft", r.id)),
            },
            Choice::Done => return None,
            Choice::Stuck => Err("not makeable from what is held".to_owned()),
        };
        match next {
            Ok(rec) => {
                self.note(
                    tick,
                    format!("eyes: craft {}", rec.id),
                    format!(
                        "toward {target} eyes: eyes {} pearls {} powder {} rods {} held",
                        craft::count(w, ItemKind::EnderEye),
                        craft::count(w, ItemKind::EnderPearl),
                        craft::count(w, ItemKind::BlazePowder),
                        craft::count(w, ItemKind::BlazeRod)
                    ),
                );
                Some(Task::Craft(crate::craft::Craft::new(rec, tick)))
            }
            Err(why) => {
                if self.eyes_note_due(tick, table.eyes.note_every) {
                    self.eyes.noted_at = Some(tick);
                    self.note(tick, "eyes: craft cannot go on".to_owned(), why);
                }
                None
            }
        }
    }

    /// The wait on each foe within `hostile_clear` (not passed over): held while it comes a block
    /// nearer at least once in `FOE_WAIT_TICKS`, else passed over and noted.
    fn eyes_foe_wait(&mut self, w: &World, rules: &EyeRules, tick: u64) {
        let Some(body) = w.body else {
            return;
        };
        let near: Vec<(i32, data::EntityKind, f64)> = w
            .entities
            .iter()
            .filter(|(id, e)| {
                !e.dead && crate::defend::hostile(e.kind) && !self.eyes.foes_passed.contains(id)
            })
            .map(|(id, e)| {
                let d = (0..3)
                    .map(|i| (body.pos[i] - e.pos[i]).powi(2))
                    .sum::<f64>()
                    .sqrt();
                (*id, e.kind, d)
            })
            .filter(|(_, _, d)| *d <= rules.hostile_clear)
            .collect();
        self.eyes
            .foe_waits
            .retain(|(f, _, _)| near.iter().any(|(id, _, _)| id == f));
        for (id, kind, d) in near {
            let at = self.eyes.foe_waits.iter().position(|(f, _, _)| *f == id);
            let Some(i) = at else {
                self.eyes.foe_waits.push((id, tick, d));
                continue;
            };
            let (_, since, best) = self.eyes.foe_waits[i];
            if d < best - 1.0 {
                self.eyes.foe_waits[i] = (id, tick, d);
            } else if tick.saturating_sub(since) >= FOE_WAIT_TICKS {
                self.eyes.foe_waits.remove(i);
                self.eyes.foes_passed.push(id);
                self.note(
                    tick,
                    format!("eye throw: a {kind:?} ({id}) passed over"),
                    format!(
                        "within {} and no block nearer in {} ticks (nearest {best:.1}, now \
                         {d:.1}): not coming",
                        rules.hostile_clear,
                        tick.saturating_sub(since)
                    ),
                );
            }
        }
    }

    /// A throw, when the policy has one due here (`due`) and nothing blocks it (`blocked`); a due
    /// throw that is blocked is noted every `note_every`. Its yaw is along the fix or the last
    /// line's bearing.
    pub fn eyes_task(&mut self, w: &World, tick: u64) -> Option<Task> {
        let rules = self.eye_rules();
        let feet = w.body?.pos;
        let flat = [feet[0], feet[2]];
        let why = due(&rules, &self.eyes_known(w, &rules), flat)?;
        self.eyes_foe_wait(w, &rules, tick);
        let block = blocked_except(w, &rules, &self.eyes.foes_passed);
        let no_sky = block.as_deref() == Some(NO_SKY);
        if !no_sky {
            self.eyes.sky_from = None;
        }
        let sky_from = *self.eyes.sky_from.get_or_insert(tick);
        // On the surface only (`roof_min_y`): a cave's roof is no canopy.
        let waive = no_sky
            && on_surface(
                path::feet_cell(feet).1,
                rules.roof_min_y,
                rules.walks_hold,
                self.eyes.open_walks,
            )
            && sky_waived(
                rules.sky_wait_max,
                tick.saturating_sub(sky_from),
                self.eyes.open_walks < rules.open_walks_max,
                w.is_night() == Some(false),
            );
        if waive && self.eyes.sky_waived_from != Some(sky_from) {
            self.eyes.sky_waived_from = Some(sky_from);
            self.eyes.sky_waives += 1;
            self.note(
                tick,
                format!(
                    "eye throw {} ({}): under cover, the wait for open sky is over",
                    self.eyes.thrown + 1,
                    why.name()
                ),
                format!(
                    "no open sky over the feet for {} ticks by day ({} at most) and the {} walks \
                     are spent; an eye flies through leaves; {} in the run",
                    tick.saturating_sub(sky_from),
                    rules.sky_wait_max,
                    rules.open_walks_max,
                    self.eyes.sky_waives
                ),
            );
        }
        if let Some(block) = block.filter(|_| !waive) {
            // Under a roof by day with an eye held (the night's hut, never left: race
            // 50520294133): the block over the head is dug, `roof_digs` in a run at most.
            let under = rules.roof_digs > 0
                && in_overworld(w)
                && craft::count(w, ItemKind::EnderEye) > 0
                && w.is_night() == Some(false)
                && !world::stage::open_sky(w)
                && on_surface(
                    path::feet_cell(feet).1,
                    rules.roof_min_y,
                    rules.walks_hold,
                    self.eyes.open_walks,
                );
            if under
                && path::feet_cell(feet).1 < rules.roof_min_y
                && self.eyes.held_under != Some(self.eyes.thrown)
            {
                self.eyes.held_under = Some(self.eyes.thrown);
                self.note(
                    tick,
                    format!(
                        "eye throw {} ({}): under the roof line, still a surface throw",
                        self.eyes.thrown + 1,
                        why.name()
                    ),
                    format!(
                        "feet at y {} under {} with {} of its walks made: the walks and the roof rule go on",
                        path::feet_cell(feet).1,
                        rules.roof_min_y,
                        self.eyes.open_walks
                    ),
                );
            }
            // Nothing in reach to dig (vines or a canopy higher up: race 50528246690 lane 3 spent
            // its digs on vines under a jungle tree and waited on to no-progress): out from under
            // it, as the first throw's walk to open ground goes.
            if under
                && roof_over(w, path::feet_cell(feet)).is_none()
                && self.eyes.open_walks < rules.open_walks_max
            {
                // A point with no route is tried and passed over without spending a walk (race
                // 50601961264 lane 1: four points 16 out on the feet's level, each NoPath within
                // 20 ticks, then 20,760 ticks waiting); the goal is the point's column, the
                // ground there at its own height.
                let mut routed = None;
                for _ in 0..8 {
                    let to = open_side_untried(w, feet, &rules, &self.eyes.open_tried);
                    if to == path::feet_cell(feet) || self.eyes.open_tried.contains(&to) {
                        break;
                    }
                    self.eyes.open_tried.push(to);
                    let mut walk = Walk::new(
                        to,
                        Goal::Plane {
                            pos: to,
                            range: 3.0,
                        },
                        Arrive::Goal,
                        tick,
                    );
                    if walk_out(walk.route_now(w, tick), walk.route) {
                        routed = Some((to, walk));
                        break;
                    }
                }
                if let Some((to, walk)) = routed {
                    self.eyes.open_walks += 1;
                    self.note(
                        tick,
                        format!(
                            "eye throw {} ({}): walk to open sky",
                            self.eyes.thrown + 1,
                            why.name()
                        ),
                        format!(
                            "no open sky over the feet by day and nothing to dig within {ROOF_REACH}; walk {} to {to:?} (walk {} of {}; {} points tried)",
                            rules.open_walk,
                            self.eyes.open_walks,
                            rules.open_walks_max,
                            self.eyes.open_tried.len()
                        ),
                    );
                    return Some(Task::Explore(walk));
                }
                // No side has a way out: shut in (probe 50626407522: race 50618470417 lane 1
                // stood in its night hut at (-188, 64, -189), netherrack and nether bricks on
                // three sides and leaves on the fourth, under a trunk cut up to y 67; ten walks
                // each NoPath at once). One wall block toward the most open side, the head's
                // first, `DIG_OUTS` a throw at most.
                if self.eyes.dig_outs < DIG_OUTS
                    && let Some(t) = self.overland_dig_out(w, open_side(w, feet, &rules), tick)
                {
                    self.eyes.dig_outs += 1;
                    self.note(
                        tick,
                        format!(
                            "eye throw {} ({}): shut in, a wall dug",
                            self.eyes.thrown + 1,
                            why.name()
                        ),
                        format!(
                            "no open sky over the feet and no side with a way out; dig {} of {DIG_OUTS}",
                            self.eyes.dig_outs
                        ),
                    );
                    return Some(t);
                }
            }
            if under
                && self.eyes.roof_digs < rules.roof_digs
                && let Some(roof) = roof_over(w, path::feet_cell(feet))
            {
                self.eyes.roof_digs += 1;
                self.note(
                    tick,
                    format!("eye throw: the roof over the head opened at {roof:?}"),
                    format!(
                        "throw {} ({}) waits on the open sky by day; dig {} of {}",
                        self.eyes.thrown + 1,
                        why.name(),
                        self.eyes.roof_digs,
                        rules.roof_digs
                    ),
                );
                return Some(Task::Dig(crate::dig::Dig::new(w, roof, tick)));
            }
            if self.eyes_note_due(tick, rules.note_every) {
                self.eyes.noted_at = Some(tick);
                // The points are asked again at the next note: chunks load and night ends.
                self.eyes.open_tried.clear();
                self.note(
                    tick,
                    format!("eye throw {} ({}) waits", self.eyes.thrown + 1, why.name()),
                    block,
                );
            }
            return None;
        }
        let bearing = self
            .fix
            .and_then(|f| unit(sub(f.point, flat)))
            .or_else(|| self.throws.iter().rev().find_map(|l| unit(l.dir)));
        // The drop's column on the bearing: a throw with no bearing yet (the first) cannot know
        // where its eye comes down, and goes; the rest-height rule bounds what that one loses.
        // >>> overland and stronghold (Q4): `force_throw`, set once the throw spot's moves are
        // spent (`eyes_stronghold_task`), throws through a blocked column: a lost eye costs less
        // than a stalled run, and the canopy fetch recovers most.
        let forced = self.eyes.force_throw;
        // <<< overland and stronghold
        if let Some(cell) = bearing.and_then(|b| apex_blocked(w, feet, b, &rules))
            && forced
        {
            self.note(
                tick,
                format!("eye throw {} ({}) forced", self.eyes.thrown + 1, why.name()),
                format!(
                    "the column on the bearing is blocked at {cell:?}; the spot's moves are spent"
                ),
            );
        } else if let Some(cell) = bearing.and_then(|b| apex_blocked(w, feet, b, &rules)) {
            if self.eyes_note_due(tick, rules.note_every) {
                self.eyes.noted_at = Some(tick);
                self.note(
                    tick,
                    format!("eye throw {} ({}) waits", self.eyes.thrown + 1, why.name()),
                    format!(
                        "the drop's column {} out on the bearing is blocked at {cell:?} (a canopy or a cliff)",
                        rules.apex_out
                    ),
                );
            }
            return None;
        }
        // The first throw: no bearing, so its eye may come down on any side. A blocked column in
        // the ring 10 to 14 out, or a tree near the feet, could catch it: walk out to the most
        // open point first, at most `open_walks_max` times (Q4's race 45698008920).
        if bearing.is_none()
            && self.eyes.open_walks < rules.open_walks_max
            && let Some(cell) = first_blocked(w, feet, &rules)
        {
            let to = open_side(w, feet, &rules);
            self.eyes.open_walks += 1;
            self.note(
                tick,
                format!(
                    "eye throw {} ({}): walk to open ground",
                    self.eyes.thrown + 1,
                    why.name()
                ),
                format!(
                    "{} of 8 sides blocked {}-{} out (first at {cell:?}), or a tree within {}; walk {} to {to:?} (walk {} of {})",
                    ring_blocked(w, feet, &rules).len(),
                    rules.ring_from,
                    rules.ring_to,
                    rules.first_clear,
                    rules.open_walk, self.eyes.open_walks, rules.open_walks_max
                ),
            );
            return Some(Task::Explore(Walk::new(
                to,
                // Near enough: the spot is re-checked on arrival, and walked from again if needed.
                Goal::Near {
                    pos: to,
                    range: 3.0,
                },
                Arrive::Goal,
                tick,
            )));
        }
        let t = Throw::new(w, why, bearing, &rules, tick);
        // >>> overland and stronghold (Q4): a forced throw is a one-off.
        self.eyes.force_throw = false;
        // <<< overland and stronghold
        self.note(
            tick,
            format!("eye throw {} ({})", self.eyes.thrown + 1, why.name()),
            format!(
                "from ({:.1}, {:.1}), yaw {:.1} pitch {:.1}; eyes held {}; {} lines, fix {}",
                flat[0],
                flat[1],
                t.yaw,
                t.pitch,
                t.eyes_before,
                self.throws.len(),
                self.fix.map_or_else(
                    || "none".to_owned(),
                    |f| format!("({:.0}, {:.0})", f.point[0], f.point[1])
                )
            ),
        );
        Some(Task::Throw(Box::new(t)))
    }

    /// A dropped eye lying at `item` fetched as a throw's pickup is (no throw made): the walk to
    /// it, or the pillar when it rests high. For a drop seen after a cut throw, and for tests.
    pub fn fetch_eye_task(&mut self, w: &World, item: i32, tick: u64) -> Option<Task> {
        let pos = w.entities.get(&item).filter(|e| dropped_eye(e))?.pos;
        let rules = self.eye_rules();
        let mut t = Throw::new(w, Why::First, None, &rules, tick);
        t.read = true;
        t.eyes_before = craft::count(w, ItemKind::EnderEye) + 1;
        t.phase = Phase::Pickup {
            item,
            since: tick,
            walks: 1,
            walk: Box::new(pickup_walk(pos, rules.pickup_rise, tick)),
            rest: None,
        };
        self.note(
            tick,
            "eye fetch".to_owned(),
            format!(
                "a dropped eye ({item}) at ({:.1}, {:.1}, {:.1})",
                pos[0], pos[1], pos[2]
            ),
        );
        Some(Task::Throw(Box::new(t)))
    }

    /// One tick of `Task::Throw`: the step's acts sent, its notes written, a reading added to the
    /// lines and the fix crossed again, and its end counted.
    pub(crate) fn throw_step(&mut self, w: &World, tick: u64) -> Controls {
        let rules = self.eye_rules();
        let Task::Throw(t) = &mut self.task else {
            return Controls::default();
        };
        let out = t.step(w, &rules, tick);
        let end = t.end;
        let from = t.flight.from;
        let used = out.acts.contains(&Act::UseItem);
        self.acts.extend(out.acts);
        for (what, why) in out.said {
            self.note(tick, what, why);
        }
        if used {
            self.eyes.thrown += 1;
            self.eyes.spots.push([from[0], from[2]]);
            // Each throw has its own walks and roof digs (the roof rule on): race 50604551487
            // lane 0 spent its four walks before throw 1 and its four digs at throw 2, then
            // waited 11,280 ticks (12,780 to 24,060) under a tree for throw 2.
            if self.eye_rules().roof_digs > 0
                && throw_resets(self.eyes.open_walks, self.eyes.roof_digs)
            {
                self.note(
                    tick,
                    "eye throw: the walks and roof digs begin again".to_owned(),
                    format!(
                        "{} walks and {} roof digs were spent before throw {}",
                        self.eyes.open_walks, self.eyes.roof_digs, self.eyes.thrown
                    ),
                );
                self.eyes.open_walks = 0;
                self.eyes.roof_digs = 0;
                self.eyes.dig_outs = 0;
                self.eyes.open_tried.clear();
            }
        }
        if let Some(line) = out.reading {
            self.throws.push(line);
            if rules.drop_behind && self.fix.is_none() {
                let n = drop_behind(&mut self.throws);
                if n > 0 {
                    self.note(
                        tick,
                        format!("eye lines dropped: {n} behind the newest"),
                        format!(
                            "the crossing lay behind a throw; {} lines kept",
                            self.throws.len()
                        ),
                    );
                }
            }
            match fix_why(&self.throws) {
                Ok(f) => {
                    self.fix = Some(f);
                    let feet = w.body.map_or(from, |b| b.pos);
                    self.note(
                        tick,
                        format!(
                            "fix ({:.0}, {:.0}) err along {:.0} across {:.0}",
                            f.point[0], f.point[1], f.err_along, f.err_across
                        ),
                        format!(
                            "{} lines; {:.0} blocks off on the plane",
                            self.throws.len(),
                            norm(sub(f.point, [feet[0], feet[2]]))
                        ),
                    );
                }
                Err(r) => self.note(
                    tick,
                    format!("no fix from {} lines", self.throws.len()),
                    format!(
                        "{}; the fix held: {}",
                        r.name(),
                        self.fix.map_or_else(
                            || "none".to_owned(),
                            |f| format!("({:.0}, {:.0})", f.point[0], f.point[1])
                        )
                    ),
                ),
            }
        }
        match out.status {
            ThrowStatus::Running => out.controls,
            ThrowStatus::Done => {
                match end {
                    Some(End::Kept) => self.eyes.kept += 1,
                    Some(End::Lost) => self.eyes.lost += 1,
                    Some(End::Shattered) => self.eyes.shattered += 1,
                    None => {}
                }
                self.task = Task::Idle;
                self.retry_at = tick;
                self.note(
                    tick,
                    "eye throw over".to_owned(),
                    format!(
                        "thrown {}, kept {}, lost {}, shattered {}; eyes held {}",
                        self.eyes.thrown,
                        self.eyes.kept,
                        self.eyes.lost,
                        self.eyes.shattered,
                        craft::count(w, ItemKind::EnderEye)
                    ),
                );
                Controls::default()
            }
            ThrowStatus::Failed(f) => {
                self.task = Task::Idle;
                self.retry_at = tick + crate::RETRY_TICKS;
                *self.failures.entry(format!("{f:?}")).or_default() += 1;
                self.note(
                    tick,
                    format!("eye throw failed: {f:?}"),
                    format!("thrown {}; choose again", self.eyes.thrown),
                );
                Controls::default()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEG: f64 = std::f64::consts::PI / 180.0;

    fn toward(from: [f64; 2], to: [f64; 2], off_deg: f64, spread_deg: f64) -> Line {
        let d = unit(sub(to, from)).unwrap();
        Line {
            from,
            dir: turn(d, off_deg),
            spread: spread_deg * DEG,
        }
    }

    fn miss(f: &Fix, t: [f64; 2]) -> f64 {
        norm(sub(f.point, t))
    }

    /// Q5's parity 45688030470: a drop resting on a canopy at feet +4 is given up once still for
    /// `rest_ticks`; one falling past that height, or resting within 2, is walked to.
    #[test]
    fn a_drop_resting_over_the_reach_is_given_up_and_a_falling_one_is_not() {
        let r = EyeRules::default();
        let feet = 64.0;
        // Falling: a new height every 4 ticks, through feet +9 to feet +4 and on down.
        let mut rest = None;
        for (i, y) in [73.0, 71.5, 69.0, 66.0, 64.0].into_iter().enumerate() {
            assert!(!rests_high(&mut rest, y, feet, &r, 100 + 4 * i as u64));
        }
        // On the canopy at feet +4: given up once still for `rest_ticks`, not before.
        let mut rest = None;
        assert!(!rests_high(&mut rest, 68.0, feet, &r, 200));
        assert!(!rests_high(&mut rest, 68.0, feet, &r, 204));
        assert!(rests_high(&mut rest, 68.0, feet, &r, 208));
        // Still at feet +1.5: within reach, walked to however long it lies.
        let mut rest = None;
        assert!(!rests_high(&mut rest, 65.5, feet, &r, 300));
        assert!(!rests_high(&mut rest, 65.5, feet, &r, 900));
    }

    #[test]
    fn two_clean_lines_cross_at_the_target_with_the_baseline_error_along() {
        let t = [1000.0, 2000.0];
        let lines = [
            toward([0.0, 0.0], t, 0.0, 1.0),
            toward([300.0, 0.0], t, 0.0, 1.0),
        ];
        let f = fix(&lines).unwrap();
        assert!(miss(&f, t) < 1e-6, "{f:?}");
        // About d * spread / sqrt 2 across (d about 2,200) and sqrt 2 * d^2 * spread / b along
        // (b about 270 square to the bearing).
        assert!(f.err_across > 15.0 && f.err_across < 45.0, "{f:?}");
        assert!(f.err_along > 250.0 && f.err_along < 900.0, "{f:?}");
        assert!(f.err_along > 5.0 * f.err_across, "{f:?}");
    }

    #[test]
    fn three_noisy_lines_with_a_side_refine_land_near_the_target() {
        let t = [-1500.0, 1200.0];
        // The refine spot: 350 from the target square to the bearing.
        let b = unit(t).unwrap();
        let refine = [t[0] - b[1] * 350.0, t[1] + b[0] * 350.0];
        let lines = [
            toward([0.0, 0.0], t, 0.5, 1.0),
            toward([190.0, 240.0], t, -0.6, 1.0),
            toward(refine, t, 0.4, 1.0),
        ];
        let f = fix(&lines).unwrap();
        let m = miss(&f, t);
        assert!(m < 40.0, "{f:?} missed by {m}");
        assert!(
            m <= 3.0 * f.err_along.hypot(f.err_across),
            "{f:?} missed by {m}"
        );
        assert!(f.err_along < 60.0 && f.err_across < 60.0, "{f:?}");
    }

    #[test]
    fn at_the_jars_spread_a_140_baseline_fixes_within_the_frame_view() {
        // The heading is exact (the jar): only the configured floor's spread; 1,500 off.
        let r = rules();
        let t = [1500.0, 0.0];
        let lines = [
            toward([0.0, 0.0], t, 0.1, r.spread_floor_deg),
            toward([100.0, 140.0], t, -0.1, r.spread_floor_deg),
        ];
        let f = fix(&lines).unwrap();
        assert!(f.err_along < 128.0, "{f:?}");
        assert!(miss(&f, t) < 128.0, "{f:?}");
    }

    #[test]
    fn lines_within_three_degrees_are_refused_as_parallel() {
        let a = Line {
            from: [0.0, 0.0],
            dir: [0.0, 1.0],
            spread: DEG,
        };
        let b = Line {
            from: [100.0, 0.0],
            dir: turn([0.0, 1.0], 1.0),
            spread: DEG,
        };
        assert_eq!(fix_why(&[a, b]), Err(Refusal::Parallel));
        assert_eq!(fix_why(&[a]), Err(Refusal::TooFew));
        assert_eq!(fix_why(&[]), Err(Refusal::TooFew));
    }

    #[test]
    fn a_crossing_behind_a_throw_is_refused() {
        let a = Line {
            from: [0.0, 0.0],
            dir: [0.0, 1.0],
            spread: DEG,
        };
        let b = Line {
            from: [100.0, 0.0],
            dir: unit([1.0, 1.0]).unwrap(),
            spread: DEG,
        };
        // They cross at (0, -100): behind both.
        assert_eq!(fix_why(&[a, b]), Err(Refusal::Behind));
    }

    #[test]
    fn a_stale_line_behind_the_newest_is_dropped() {
        // Throw 1 pointed south; two later throws far north agree on a point to the north-east.
        let stale = Line {
            from: [195.0, -193.0],
            dir: unit([3.0, 11.6]).unwrap(),
            spread: DEG,
        };
        let b = toward([279.0, -437.0], [1010.0, -1322.0], 0.0, 0.2);
        let c = toward([-128.0, -581.0], [1010.0, -1322.0], 0.0, 0.2);
        let mut lines = vec![stale, b];
        assert_eq!(fix_why(&lines), Err(Refusal::Behind));
        assert_eq!(drop_behind(&mut lines), 1);
        assert_eq!(lines, vec![b]);
        lines.push(c);
        assert_eq!(drop_behind(&mut lines), 0);
        let f = fix(&lines).unwrap();
        assert!(miss(&f, [1010.0, -1322.0]) < 1.0, "{f:?}");
        // Lines that cross ahead are all kept.
        let mut good = vec![b, c];
        assert_eq!(drop_behind(&mut good), 0);
        assert_eq!(good.len(), 2);
    }

    #[test]
    fn a_near_line_is_the_fix() {
        let far = toward([0.0, 0.0], [800.0, 800.0], 0.0, 1.0);
        let near = Line {
            from: [812.5, 790.5],
            dir: [0.0, 0.0],
            spread: 2.0,
        };
        let f = fix(&[far, near]).unwrap();
        assert_eq!(f.point, [812.5, 790.5]);
        assert_eq!((f.err_along, f.err_across), (2.0, 2.0));
    }

    fn rules() -> EyeRules {
        EyeRules::default()
    }

    #[test]
    fn a_flight_toward_a_far_point_reads_its_bearing() {
        let to = unit([3.0, -4.0]).unwrap();
        let mut f = Flight {
            id: 7,
            from: [10.0, 64.0, 20.0],
            samples: Vec::new(),
        };
        // Moves every 4 ticks, rising toward 8 up over 12 blocks, each told twice.
        for i in 0..20 {
            let s = 0.6 * f64::from(i);
            let p = [
                10.0 + to[0] * s,
                65.0 + 0.4 * f64::from(i),
                20.0 + to[1] * s,
            ];
            f.push(p);
            f.push(p);
        }
        assert_eq!(f.samples.len(), 20);
        let l = f.reading(&rules()).unwrap();
        assert!(!l.is_point());
        assert!(dot(l.dir, to) > (0.1 * DEG).cos(), "{l:?}");
        assert!(
            (l.spread - rules().spread_floor_deg * DEG).abs() < 1e-9,
            "a perfect fit takes the floor"
        );
        assert!(norm(sub(l.from, [10.0, 20.0])) < 1e-6, "{l:?}");
    }

    #[test]
    fn an_eye_that_sinks_near_is_a_point() {
        let mut f = Flight {
            id: 7,
            from: [0.0, 70.0, 0.0],
            samples: Vec::new(),
        };
        for i in 0..20 {
            let s = 0.3 * f64::from(i);
            f.push([s, 71.0 - 0.3 * f64::from(i), -s]);
        }
        let l = f.reading(&rules()).unwrap();
        assert!(l.is_point());
        assert!((l.from[0] - 5.7).abs() < 1e-9 && (l.from[1] + 5.7).abs() < 1e-9);
        // A flight that did not move gives no line.
        let still = Flight {
            id: 1,
            from: [0.0, 70.0, 0.0],
            samples: vec![[0.0, 71.0, 0.0]; 3],
        };
        assert_eq!(still.line(&rules()), None);
    }

    #[test]
    fn the_policy_throws_first_then_after_a_baseline_then_to_refine() {
        // The plan's first numbers (a 1 degree spread): the mechanism, whatever the config says.
        let r = EyeRules {
            baseline: 300.0,
            baseline_across: 150.0,
            baseline_turn_deg: 35.0,
            refine_from: 400.0,
            refine_offset: 350.0,
            ..rules()
        };
        let none = Known {
            lines: &[],
            fix: None,
            spots: &[],
            thrown: 0,
            frames_seen: false,
        };
        assert_eq!(due(&r, &none, [0.0, 0.0]), Some(Why::First));
        let first = [Line {
            from: [0.0, 0.0],
            dir: [0.0, 1.0],
            spread: DEG,
        }];
        let one = Known {
            lines: &first,
            spots: &[[0.0, 0.0]],
            thrown: 1,
            ..none
        };
        // On the line, or too near: no throw.
        assert_eq!(due(&r, &one, [0.0, 500.0]), None);
        assert_eq!(due(&r, &one, [120.0, 120.0]), None);
        // 300 out at 35 degrees: across 172.
        let spot = way(&r, &one, [0.0, 0.0], 1.0).unwrap();
        assert!((norm(spot) - 332.0).abs() < 1e-6);
        let at = [-(35.0 * DEG).sin() * 310.0, (35.0 * DEG).cos() * 310.0];
        assert!(norm(sub(spot, [at[0] * 332.0 / 310.0, at[1] * 332.0 / 310.0])) < 1e-6);
        assert_eq!(due(&r, &one, at), Some(Why::Baseline));
        // With a fix: a refine within 400, from a fresh spot, once; then the final within 64.
        let f = Fix {
            point: [0.0, 2000.0],
            err_along: 230.0,
            err_across: 25.0,
        };
        let spots = [[0.0, 0.0], at];
        let fixed = Known {
            fix: Some(&f),
            spots: &spots,
            thrown: 2,
            ..one
        };
        assert_eq!(due(&r, &fixed, [0.0, 1500.0]), None);
        let side = way(&r, &fixed, [100.0, 1000.0], 1.0).unwrap();
        assert!((norm(sub(side, f.point)) - 350.0).abs() < 1e-6, "{side:?}");
        assert_eq!(due(&r, &fixed, side), Some(Why::Refine));
        let spots3 = [[0.0, 0.0], at, side];
        let refined = Known {
            spots: &spots3,
            thrown: 3,
            ..fixed
        };
        assert_eq!(way(&r, &refined, side, 1.0), Some(f.point));
        assert_eq!(due(&r, &refined, [0.0, 1700.0]), None);
        assert_eq!(due(&r, &refined, [10.0, 1990.0]), Some(Why::Final));
        // Four thrown, or a frame seen: no more.
        let spent = Known {
            thrown: 4,
            ..refined
        };
        assert_eq!(due(&r, &spent, [10.0, 1990.0]), None);
        let seen = Known {
            frames_seen: true,
            ..refined
        };
        assert_eq!(due(&r, &seen, [10.0, 1990.0]), None);
    }

    #[test]
    fn the_eyes_made_are_the_pearls_up_to_the_powder_and_the_cap() {
        let r = rules();
        let c = |v: &[(ItemKind, i32)]| v.iter().copied().collect::<make::Counts>();
        use ItemKind::{BlazePowder, BlazeRod, EnderEye, EnderPearl};
        assert_eq!(
            eyes_target(&r, &c(&[(EnderPearl, 12), (BlazeRod, 7)])),
            Some(12)
        );
        assert_eq!(
            eyes_target(&r, &c(&[(EnderPearl, 14), (BlazeRod, 7)])),
            Some(14)
        );
        assert_eq!(
            eyes_target(&r, &c(&[(EnderPearl, 16), (BlazeRod, 9)])),
            Some(14)
        );
        assert_eq!(
            eyes_target(&r, &c(&[(EnderPearl, 12), (BlazeRod, 5)])),
            Some(10)
        );
        assert_eq!(
            eyes_target(&r, &c(&[(EnderPearl, 2), (BlazePowder, 1), (EnderEye, 10)])),
            Some(11)
        );
        assert_eq!(eyes_target(&r, &c(&[(EnderEye, 12)])), None);
        assert_eq!(eyes_target(&r, &c(&[(BlazeRod, 7)])), None);
    }
}
