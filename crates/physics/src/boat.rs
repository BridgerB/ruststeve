//! A boat's motion as a pure function (issue 73): `AbstractBoat.tick` of the 26.1.2 jar, with the
//! player as its controlling passenger. The numbers are config/boat.toml's, which the test
//! `boat_config` holds equal to these.
//!
//! The client owns the motion of a boat it controls and reports the pose each tick; the server
//! checks it for speed and collision (`handleMoveVehicle`), so the hull's collisions are the part
//! that must be right. Not modelled: the push of flowing water (docs/problems/boats.md).

use crate::{
    Aabb, FluidAt, FluidKind, Solid, Vec3, clip, expand, floor, fluid_height, shift, solid_boxes,
};
use serde::{Deserialize, Serialize};

/// `EntityType.OAK_BOAT`'s width and height: `sized(1.375, 0.5625)`.
pub const WIDTH: f64 = 1.375;
pub const HEIGHT: f64 = 0.5625;

pub const WATER_DRAG: f32 = 0.9;
pub const UNDER_WATER_DRAG: f32 = 0.45;
pub const GRAVITY: f64 = 0.04;
pub const UNDER_FLOWING_GRAVITY: f64 = 7.0e-4;
pub const UNDER_WATER_LIFT: f64 = 0.009_999_999_776_482_582;
pub const LIFT_SCALE: f64 = 0.65;
pub const LIFT_DRAG: f64 = 0.75;
pub const LANDING_RISE: f64 = 0.101;
pub const TURN: f32 = 1.0;
pub const TURN_PUSH: f32 = 0.005;
pub const FORWARD_PUSH: f32 = 0.04;
pub const BACK_PUSH: f32 = -0.005;
pub const OUT_OF_CONTROL_TICKS: u32 = 60;
pub const TOO_QUICK_SQ: f64 = 100.0;
pub const WRONGLY_SQ: f64 = 0.0625;
pub const DAMAGE_SCALE: f64 = 10.0;
pub const BREAK_OVER: f64 = 40.0;

/// `AbstractBoat.Status`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Status {
    InWater,
    UnderWater,
    UnderFlowingWater,
    OnLand,
    InAir,
}

/// A boat and its motion.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Boat {
    /// The hull's bottom centre.
    pub pos: Vec3,
    pub vel: Vec3,
    /// Degrees, Notchian.
    pub yaw: f32,
    /// `deltaRotation`: degrees a tick, turned into `yaw` by `controlBoat`.
    pub turn: f32,
    /// The last tick's status; `None` before the first (a null `oldStatus`).
    pub status: Option<Status>,
    /// The vertical velocity at the last move (`lastYd`).
    pub last_yd: f64,
    pub on_ground: bool,
    pub horizontal_collision: bool,
}

/// The keys that work a boat (`setInput`), as the rider holds them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Keys {
    pub left: bool,
    pub right: bool,
    pub forward: bool,
    pub back: bool,
}

impl Boat {
    /// A still boat, as it is when boarded.
    pub fn at(pos: Vec3, yaw: f32) -> Boat {
        Boat {
            pos,
            vel: [0.0; 3],
            yaw,
            turn: 0.0,
            status: None,
            last_yd: 0.0,
            on_ground: false,
            horizontal_collision: false,
        }
    }
}

impl Keys {
    /// The paddles that turn (`setPaddleState`): left, right.
    pub fn paddles(self) -> (bool, bool) {
        (
            (self.right && !self.left) || self.forward,
            (self.left && !self.right) || self.forward,
        )
    }
}

/// The hull whose bottom centre is `pos`.
pub fn hull([x, y, z]: Vec3) -> Aabb {
    let h = WIDTH / 2.0;
    [x - h, y, z - h, x + h, y + HEIGHT, z + h]
}

fn ceil(v: f64) -> i32 {
    v.ceil() as i32
}

/// The top of the water in a cell, above the cell's floor; `None` where there is none.
fn water(fluid: &impl FluidAt, x: i32, y: i32, z: i32) -> Option<(f64, bool)> {
    fluid(x, y, z)
        .filter(|f| f.kind == FluidKind::Water)
        .map(|f| (fluid_height(f.level), f.level == 0))
}

/// `isUnderwater`: the hull's top is under the surface; flowing water at any cell decides.
fn under_water(fluid: &impl FluidAt, b: &Aabb) -> Option<Status> {
    let top = b[4] + 0.001;
    let mut under = false;
    for x in floor(b[0])..ceil(b[3]) {
        for y in floor(b[4])..ceil(top) {
            for z in floor(b[2])..ceil(b[5]) {
                if let Some((h, source)) = water(fluid, x, y, z)
                    && top < f64::from(y) + h
                {
                    if !source {
                        return Some(Status::UnderFlowingWater);
                    }
                    under = true;
                }
            }
        }
    }
    under.then_some(Status::UnderWater)
}

/// `checkInWater`: the highest water in the cells at the hull's bottom, and whether it is over it.
fn bottom_water(fluid: &impl FluidAt, b: &Aabb) -> (bool, f64) {
    let (mut wet, mut level) = (false, f64::MIN);
    for x in floor(b[0])..ceil(b[3]) {
        for y in floor(b[1])..ceil(b[1] + 0.001) {
            for z in floor(b[2])..ceil(b[5]) {
                if let Some((h, _)) = water(fluid, x, y, z) {
                    let top = f64::from(y) + h;
                    level = level.max(top);
                    wet |= b[1] < top;
                }
            }
        }
    }
    (wet, level)
}

/// `getWaterLevelAbove`: the surface over the hull's top, falling from `last_yd`.
fn level_above(fluid: &impl FluidAt, b: &Aabb, last_yd: f64) -> f64 {
    let end = ceil(b[4] - last_yd);
    'row: for y in floor(b[4])..end {
        let mut h: f64 = 0.0;
        for x in floor(b[0])..ceil(b[3]) {
            for z in floor(b[2])..ceil(b[5]) {
                if let Some((top, _)) = water(fluid, x, y, z) {
                    h = h.max(top);
                }
                if h >= 1.0 {
                    continue 'row;
                }
            }
        }
        return f64::from(y) + h;
    }
    f64::from(end + 1)
}

/// `getGroundFriction`: the mean friction of the blocks the hull rests on, cells one wider on
/// each side without the corners. `friction` gives `None` for a block to skip (a lily pad).
fn ground_friction(
    solid: &impl Solid,
    friction: &impl Fn(i32, i32, i32) -> Option<f32>,
    b: &Aabb,
) -> Option<f32> {
    let probe = [b[0], b[1] - 0.001, b[2], b[3], b[1], b[5]];
    let (x0, x1) = (floor(probe[0]) - 1, ceil(probe[3]) + 1);
    let (y0, y1) = (floor(probe[1]) - 1, ceil(probe[4]) + 1);
    let (z0, z1) = (floor(probe[2]) - 1, ceil(probe[5]) + 1);
    let (mut sum, mut n) = (0.0_f32, 0_u16);
    let mut boxes = Vec::new();
    for x in x0..x1 {
        for z in z0..z1 {
            let edges = i32::from(x == x0 || x == x1 - 1) + i32::from(z == z0 || z == z1 - 1);
            if edges == 2 {
                continue;
            }
            for y in y0..y1 {
                if edges > 0 && (y == y0 || y == y1 - 1) {
                    continue;
                }
                let Some(f) = friction(x, y, z) else {
                    continue;
                };
                boxes.clear();
                solid.boxes_at(x, y, z, &mut boxes);
                if boxes
                    .iter()
                    .any(|c| (0..3).all(|a| crate::overlaps(&probe, c, a)))
                {
                    sum += f;
                    n += 1;
                }
            }
        }
    }
    (n > 0).then(|| sum / f32::from(n))
}

/// `getStatus`: the status, the water level it goes with, and the land's friction.
fn read_status(
    solid: &impl Solid,
    fluid: &impl FluidAt,
    friction: &impl Fn(i32, i32, i32) -> Option<f32>,
    b: &Aabb,
) -> (Status, f64, f32) {
    if let Some(s) = under_water(fluid, b) {
        return (s, b[4], 0.0);
    }
    let (wet, level) = bottom_water(fluid, b);
    if wet {
        return (Status::InWater, level, 0.0);
    }
    match ground_friction(solid, friction, b) {
        Some(f) if f > 0.0 => (Status::OnLand, level, f),
        _ => (Status::InAir, level, 0.0),
    }
}

/// Does the hull at `pos` touch no block's box?
pub fn fits(solid: &impl Solid, pos: Vec3) -> bool {
    let b = hull(pos);
    solid_boxes(solid, b)
        .iter()
        .all(|c| !(0..3).all(|a| crate::overlaps(&b, c, a)))
}

/// `floatBoat`: drag, gravity and lift for this status.
fn float_boat(
    solid: &impl Solid,
    fluid: &impl FluidAt,
    boat: &mut Boat,
    old: Option<Status>,
    (status, level, land): (Status, f64, f32),
) -> Status {
    if old == Some(Status::InAir) && status != Status::InAir && status != Status::OnLand {
        let y = level_above(fluid, &hull(boat.pos), boat.last_yd) - HEIGHT + LANDING_RISE;
        let to = [boat.pos[0], y, boat.pos[2]];
        if fits(solid, to) {
            boat.pos = to;
            boat.vel[1] = 0.0;
            boat.last_yd = 0.0;
        }
        return Status::InWater;
    }
    let (gravity, lift, drag) = match status {
        Status::InWater => (GRAVITY, (level - boat.pos[1]) / HEIGHT, WATER_DRAG),
        Status::UnderFlowingWater => (UNDER_FLOWING_GRAVITY, 0.0, WATER_DRAG),
        Status::UnderWater => (GRAVITY, UNDER_WATER_LIFT, UNDER_WATER_DRAG),
        Status::InAir => (GRAVITY, 0.0, WATER_DRAG),
        Status::OnLand => (GRAVITY, 0.0, land),
    };
    boat.vel[0] *= f64::from(drag);
    boat.vel[1] -= gravity;
    boat.vel[2] *= f64::from(drag);
    boat.turn *= drag;
    if lift > 0.0 {
        boat.vel[1] = (boat.vel[1] + lift * (GRAVITY / LIFT_SCALE)) * LIFT_DRAG;
    }
    status
}

/// `controlBoat`: the turn, then the push along the new heading.
fn control_boat(boat: &mut Boat, keys: Keys) {
    let mut push = 0.0_f32;
    if keys.left {
        boat.turn -= TURN;
    }
    if keys.right {
        boat.turn += TURN;
    }
    if keys.right != keys.left && !keys.forward && !keys.back {
        push += TURN_PUSH;
    }
    boat.yaw += boat.turn;
    if keys.forward {
        push += FORWARD_PUSH;
    }
    if keys.back {
        push += BACK_PUSH;
    }
    let yaw = f64::from(boat.yaw).to_radians();
    boat.vel[0] += -yaw.sin() * f64::from(push);
    boat.vel[2] += yaw.cos() * f64::from(push);
}

/// `Entity.move` for a hull: collide down or up first, then the longer horizontal axis. A boat
/// steps up nothing.
fn slide(solid: &impl Solid, boat: &mut Boat) {
    let [vx, vy, vz] = boat.vel;
    let b = hull(boat.pos);
    let boxes = solid_boxes(solid, expand(b, boat.vel));
    let dy = clip(&b, &boxes, 1, vy);
    let mut moved = shift(b, 1, dy);
    let mut d = [0.0, dy, 0.0];
    let order = if vx.abs() < vz.abs() { [2, 0] } else { [0, 2] };
    for axis in order {
        let v = if axis == 0 { vx } else { vz };
        d[axis] = clip(&moved, &boxes, axis, v);
        moved = shift(moved, axis, d[axis]);
    }
    boat.last_yd = vy;
    for (a, d) in d.iter().enumerate() {
        boat.pos[a] += d;
        if *d != boat.vel[a] {
            boat.vel[a] = 0.0;
        }
    }
    boat.on_ground = dy != vy && vy < 0.0;
    boat.horizontal_collision = d[0] != vx || d[2] != vz;
}

/// Where a hull at `pos` moved by `d` ends, blocks stopping it: the server's own move of a
/// reported pose.
pub fn slid(solid: &impl Solid, pos: Vec3, d: Vec3) -> Vec3 {
    let mut boat = Boat {
        vel: d,
        ..Boat::at(pos, 0.0)
    };
    slide(solid, &mut boat);
    boat.pos
}

/// One tick of a boat the player controls.
pub fn tick(
    solid: &impl Solid,
    fluid: &impl FluidAt,
    friction: &impl Fn(i32, i32, i32) -> Option<f32>,
    boat: &Boat,
    keys: Keys,
) -> Boat {
    let mut out = *boat;
    let read = read_status(solid, fluid, friction, &hull(boat.pos));
    let status = float_boat(solid, fluid, &mut out, boat.status, read);
    out.status = Some(status);
    control_boat(&mut out, keys);
    slide(solid, &mut out);
    out
}
