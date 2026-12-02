//! Moving while looking elsewhere (issue 70, docs/problems/strafe.md,
//! brain/ruststeve/design/strafe-moves.md): which of the four move keys to hold so the body goes
//! one way while its eyes face another. A dodge keeps its eyes on the dragon or its fireball, a
//! retreat backs off facing the foe.
//!
//! The keys build vanilla's input vector (`KeyboardInput.tick`: strafe = left − right, forward =
//! forward − back, each ±1), rotated by the look's yaw (`Entity.getInputVector`): "left" moves
//! the body toward yaw − 90 (facing south, +z, left is east, +x), "right" toward yaw + 90, and a
//! diagonal, normalised, exactly 45 degrees between. So eight ways, 45 degrees apart, relative to
//! the look; and the sprint runs only with a forward impulse (`LocalPlayer.hasForwardImpulse`).
//!
//! Yaws are degrees, Notchian (south 0, west +90), as `physics::Controls::yaw`. Pure.

use physics::Controls;

/// Degrees between two neighbouring ways of the eight.
pub const STEP: f64 = 45.0;
/// The most a threat may lie off the wanted way and still be watched from a sprinting move: a
/// look `STEP` off the way (forward and a side), the threat up to `STEP` off the look, inside a
/// 16:9 screen's half width at the default 70-degree vertical field of view (about 51).
pub const SPRINT_WATCH: f64 = 2.0 * STEP;

/// The move keys held: a closed set of four.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Keys {
    pub forward: bool,
    pub back: bool,
    pub left: bool,
    pub right: bool,
}

impl Keys {
    /// No key held.
    pub const NONE: Keys = Keys {
        forward: false,
        back: false,
        left: false,
        right: false,
    };

    /// The keys for the way `k` steps of `STEP` clockwise (yaw up) from the look, `k` in -4..=4:
    /// 0 forward, 1 forward and right, 2 right, 3 back and right, ±4 back, -1 forward and left,
    /// -2 left, -3 back and left.
    fn of_step(k: i32) -> Keys {
        Keys {
            forward: k.abs() <= 1,
            back: k.abs() >= 3,
            left: (-3..=-1).contains(&k),
            right: (1..=3).contains(&k),
        }
    }

    /// The degrees the body's way lies clockwise (yaw up) of the look with these keys held, or
    /// `None` when they cancel to no move (none held, or forward with back and left with right).
    pub fn offset(self) -> Option<f64> {
        let forward = f64::from(i8::from(self.forward) - i8::from(self.back));
        let strafe = f64::from(i8::from(self.left) - i8::from(self.right));
        if forward == 0.0 && strafe == 0.0 {
            return None;
        }
        Some((-strafe).atan2(forward).to_degrees())
    }

    /// The keys as the ledger writes them: "F", "F+L", "B+R", "L", "none".
    pub fn words(self) -> String {
        let held: Vec<&str> = [
            (self.forward, "F"),
            (self.back, "B"),
            (self.left, "L"),
            (self.right, "R"),
        ]
        .iter()
        .filter(|(on, _)| *on)
        .map(|(_, w)| *w)
        .collect();
        if held.is_empty() {
            "none".to_owned()
        } else {
            held.join("+")
        }
    }
}

/// An angle in degrees brought into [-180, 180).
pub fn wrap(deg: f64) -> f64 {
    (deg + 180.0).rem_euclid(360.0) - 180.0
}

/// The steps of `STEP` nearest `deg` (already wrapped), a tie (exactly half way) going to the
/// step nearer zero: toward forward, so a sprint can run.
fn nearest_step(deg: f64) -> i32 {
    let q = deg / STEP;
    let k = if q >= 0.0 {
        (q - 0.5).ceil()
    } else {
        (q + 0.5).floor()
    };
    k as i32
}

/// Which keys move the body along `want_yaw` while it faces `look_yaw`: of the eight ways, the
/// nearest to the wanted one; a tie goes toward forward. Exact when the two differ by a multiple
/// of 45 degrees (`hold` makes them so).
pub fn relative(look_yaw: f64, want_yaw: f64) -> Keys {
    Keys::of_step(nearest_step(wrap(want_yaw - look_yaw)))
}

/// `c` with the look at `look_yaw` and `keys` held in place of its move keys. The sprint wish is
/// kept only with a forward impulse (vanilla refuses it otherwise); jump, sneak and pitch are
/// kept.
pub fn apply(c: Controls, look_yaw: f64, keys: Keys) -> Controls {
    Controls {
        forward: keys.forward,
        back: keys.back,
        left: keys.left,
        right: keys.right,
        yaw: look_yaw,
        sprint: c.sprint && keys.forward,
        ..c
    }
}

/// The keys `c` holds.
pub fn keys_of(c: &Controls) -> Keys {
    Keys {
        forward: c.forward,
        back: c.back,
        left: c.left,
        right: c.right,
    }
}

/// The yaw the body moves along under `c`: its look turned by its keys' offset; `None` when its
/// keys make no move. A forward-only move's heading is its yaw, bit for bit (not wrapped: a
/// check reading it reads what it read before).
pub fn heading(c: &Controls) -> Option<f64> {
    keys_of(c).offset().map(|o| c.yaw + o)
}

/// A move along a wanted way with a threat watched: the look, the keys, and whether the sprint
/// may be asked.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Hold {
    pub look: f64,
    pub keys: Keys,
    pub sprint: bool,
    // >>> dodge sprint (70, L5)
    /// The look given up for the way: the threat lay past `SPRINT_WATCH` off it, and the move
    /// faced its way to sprint (`dodge_hold`).
    #[serde(default)]
    pub faced: bool,
    // <<< dodge sprint
}

impl Hold {
    /// The ledger's words for it: "keys F+L, sprint asked" or "keys B, no sprint".
    pub fn words(self) -> String {
        format!(
            "keys {}, {}",
            self.keys.words(),
            if self.sprint {
                "sprint asked"
            } else {
                "no sprint"
            }
        )
    }
}

/// The look and keys that move the body exactly along `want_yaw` with the threat at `threat_yaw`
/// watched. The look is always the wanted way turned a whole number of `STEP`s, so the keys move
/// it exactly there (no drift off a walk's line):
/// - the threat within `SPRINT_WATCH` of the way: the look the way itself, or `STEP` off it
///   toward the threat (forward, or forward and a side), so the sprint can still be asked; the
///   threat at most `STEP` off the look;
/// - past that (the threat behind the way: a retreat, a dodge back): the look the turned way
///   nearest the threat (a side, back and a side, or back), the threat within half a `STEP` of
///   it, and no sprint (no forward impulse).
///
/// Ties go toward forward.
pub fn hold(threat_yaw: f64, want_yaw: f64) -> Hold {
    let off = wrap(threat_yaw - want_yaw);
    // A hair over the line from float rounding (a bearing of exactly 90) is on it.
    let k = if off.abs() <= SPRINT_WATCH + 1e-9 {
        nearest_step(off).clamp(-1, 1)
    } else {
        nearest_step(off)
    };
    let look = wrap(want_yaw + f64::from(k) * STEP);
    let keys = relative(look, want_yaw);
    Hold {
        look,
        keys,
        sprint: keys.forward,
        faced: false,
    }
}

// >>> dodge sprint (70, L5: docs/problems/strafe.md)
/// A dragon knock or charge dodge's hold: the sprint first. With the threat within
/// `SPRINT_WATCH` of the way it is `hold` (watched, forward held, the sprint asked). Past that a
/// watched dodge could only walk (a back or a side key has no forward impulse, and vanilla's
/// back and strafe speed is the walk's: parity p03), so the look is given up for the way:
/// forward alone, the sprint asked, `faced` set. Races 46871105397 and 46878662213: 87 of 125
/// dragon blows came within 40 ticks of a knock or charge dodge, which walked at all but 6.
pub fn dodge_hold(threat_yaw: f64, want_yaw: f64) -> Hold {
    let off = wrap(threat_yaw - want_yaw);
    if off.abs() <= SPRINT_WATCH + 1e-9 {
        return hold(threat_yaw, want_yaw);
    }
    Hold {
        look: want_yaw,
        keys: Keys {
            forward: true,
            ..Keys::NONE
        },
        sprint: true,
        faced: true,
    }
}
// <<< dodge sprint

/// `c`, a move toward its own yaw, turned into the same move with the eyes held on the threat at
/// `threat_yaw` (`hold`): the look, the keys and the sprint wish kept only where a forward key
/// is held. A tick with no move key keeps still, its look on the threat. The hold made is
/// returned for the ledger, its `sprint` the wish as sent.
pub fn watching(c: Controls, threat_yaw: f64) -> (Controls, Option<Hold>) {
    watching_by(c, threat_yaw, hold)
}

// >>> dodge sprint (70, L5)
/// `watching` for a dragon knock or charge dodge (`dodge_hold`): the sprint first, the threat
/// watched only where a sprinting move can watch it. A faced move keeps its own yaw (its
/// heading bit for bit). The sprint is asked whatever the move wished (a straight dodge's
/// `toward` wished none): a dodge is safety, and the pace gate still refuses it at the food
/// floor, a sneak, water, a wall, a drop or lava.
pub fn dodge_watching(c: Controls, threat_yaw: f64) -> (Controls, Option<Hold>) {
    watching_by(Controls { sprint: true, ..c }, threat_yaw, dodge_hold)
}

/// `watching` with the hold `rule` gives: `hold`, or `dodge_hold`.
fn watching_by(
    c: Controls,
    threat_yaw: f64,
    rule: impl Fn(f64, f64) -> Hold,
) -> (Controls, Option<Hold>) {
    // <<< dodge sprint
    if !c.forward {
        return (
            Controls {
                yaw: threat_yaw,
                ..c
            },
            None,
        );
    }
    let h = rule(threat_yaw, c.yaw);
    // The hold says what was sent: the sprint asked only where the move wished it too.
    let h = Hold {
        sprint: c.sprint && h.sprint,
        ..h
    };
    (apply(c, h.look, h.keys), Some(h))
}

/// The retreat's look (`Plan::retreat_facing`): the Defend task (by `task_serial`) the counts are
/// for, the ticks it backed off facing its foe, the flips (a facing begun again after the
/// sprint had come back), whether the last tick faced it; and the run's totals.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct RetreatFacing {
    pub serial: u64,
    pub ticks: u64,
    pub flips: u32,
    pub facing: bool,
    pub run_ticks: u64,
    pub run_flips: u32,
}

impl crate::Plan {
    /// After the pace gate: a retreat from a `never_fight` kind (a creeper) whose move goes on
    /// with no sprint (the gate refused it, or the body cannot) backs off with its eyes on the
    /// foe, the way of travel unchanged (`watching`): straight away from it, the back key. No
    /// speed is given up (a walk backward is a walk), and every safety read of the move (the
    /// retreat's lava ahead, the walk's edge cells, the gate's ground) was taken on the way of
    /// travel before this. Where the sprint is had it faces the way and sprints. Noted each time
    /// a facing begins, with the task's ticks and flips.
    pub fn retreat_facing(&mut self, w: &world::World, c: Controls) -> Controls {
        if self.facing.serial != self.task_serial {
            self.facing = RetreatFacing {
                serial: self.task_serial,
                run_ticks: self.facing.run_ticks,
                run_flips: self.facing.run_flips,
                ..RetreatFacing::default()
            };
        }
        let crate::Task::Defend(d) = &self.task else {
            self.facing.facing = false;
            return c;
        };
        let never_fight = self
            .table
            .as_ref()
            .is_some_and(|t| t.survival.never_fight.contains(&d.kind));
        let retreat = matches!(d.stance, crate::defend::Stance::Retreat);
        let Some(body) = w.body else {
            return c;
        };
        if !retreat || !never_fight || !c.forward || c.sprint || body.in_water || body.eye_in_water
        {
            self.facing.facing = false;
            return c;
        }
        // The foe where it is seen, else where it was last.
        let foe = w
            .entities
            .get(&d.foe)
            .filter(|e| !e.dead)
            .map_or(d.last_seen, |e| e.pos);
        let kind = d.kind;
        let (out, held) = watching(c, crate::walk::yaw_to(body.pos, foe));
        let Some(h) = held else {
            return c;
        };
        let f = &mut self.facing;
        f.ticks += 1;
        f.run_ticks += 1;
        if !f.facing {
            f.facing = true;
            if f.ticks > 1 {
                f.flips += 1;
                f.run_flips += 1;
            }
            let why = format!(
                "the sprint not had; {} ticks faced in the task, {} flips; {} ticks and {} flips in the run",
                f.ticks, f.flips, f.run_ticks, f.run_flips
            );
            self.note(
                w.ticks,
                format!(
                    "strafe: retreat backs off facing the {} ({})",
                    format!("{kind:?}").to_lowercase(),
                    h.words()
                ),
                why,
            );
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) -> bool {
        wrap(a - b).abs() < 1e-9
    }

    const F: Keys = Keys {
        forward: true,
        back: false,
        left: false,
        right: false,
    };

    fn keys(forward: bool, back: bool, left: bool, right: bool) -> Keys {
        Keys {
            forward,
            back,
            left,
            right,
        }
    }

    #[test]
    fn every_octant_has_its_keys() {
        // Facing south (0): east (+x, yaw -90) is left, west (+90) right, north (180) back.
        let cases = [
            (0.0, keys(true, false, false, false)),
            (45.0, keys(true, false, false, true)),
            (90.0, keys(false, false, false, true)),
            (135.0, keys(false, true, false, true)),
            (180.0, keys(false, true, false, false)),
            (-135.0, keys(false, true, true, false)),
            (-90.0, keys(false, false, true, false)),
            (-45.0, keys(true, false, true, false)),
        ];
        for look in [-170.0, -90.0, 0.0, 33.0, 179.0] {
            for (off, k) in cases {
                assert_eq!(relative(look, look + off), k, "look {look} off {off}");
                // The keys' offset is the way back.
                let o = k.offset().unwrap();
                assert!(close(o, off), "{o} vs {off}");
            }
        }
        // Near a way is that way.
        assert_eq!(relative(0.0, 10.0), F);
        assert_eq!(relative(0.0, -80.0), keys(false, false, true, false));
    }

    #[test]
    fn the_wrap_at_180_is_one_way() {
        assert!(close(wrap(190.0), -170.0));
        assert!(close(wrap(-190.0), 170.0));
        assert!(close(wrap(540.0), -180.0));
        // Looking 170, wanting -170: 20 clockwise, forward.
        assert_eq!(relative(170.0, -170.0), F);
        // Looking -170, wanting 170 (20 the other way): forward.
        assert_eq!(relative(-170.0, 170.0), F);
        // Looking 170, wanting -100 (90 clockwise across the wrap): right.
        assert_eq!(relative(170.0, -100.0), keys(false, false, false, true));
        // Back across the wrap from either side.
        assert_eq!(relative(-179.0, 1.0), keys(false, true, false, false));
        assert_eq!(relative(179.0, -1.0), keys(false, true, false, false));
        let c = Controls {
            yaw: 170.0,
            right: true,
            ..Controls::default()
        };
        assert!(close(heading(&c).unwrap(), -100.0));
    }

    #[test]
    fn ties_go_toward_forward() {
        assert_eq!(relative(0.0, 22.5), F);
        assert_eq!(relative(0.0, -22.5), F);
        assert_eq!(relative(0.0, 67.5), keys(true, false, false, true));
        assert_eq!(relative(0.0, -67.5), keys(true, false, true, false));
        assert_eq!(relative(0.0, 112.5), keys(false, false, false, true));
        assert_eq!(relative(0.0, 157.5), keys(false, true, false, true));
        assert_eq!(relative(0.0, -157.5), keys(false, true, true, false));
    }

    #[test]
    fn apply_holds_the_look_and_drops_the_sprint_without_forward() {
        let c = Controls {
            forward: true,
            jump: true,
            yaw: 12.0,
            pitch: Some(30.0),
            sprint: true,
            ..Controls::default()
        };
        let l = apply(c, 57.0, keys(true, false, true, false));
        assert!(l.forward && l.left && !l.right && !l.back && l.sprint && l.jump);
        assert!(close(l.yaw, 57.0) && l.pitch == Some(30.0));
        let s = apply(c, 57.0, keys(false, false, true, false));
        assert!(!s.forward && s.left && !s.sprint);
        assert!(close(heading(&s).unwrap(), -33.0));
        assert_eq!(heading(&apply(c, 0.0, Keys::NONE)), None);
        // Opposites cancel.
        assert_eq!(keys(true, true, false, false).offset(), None);
        assert_eq!(keys(false, false, true, true).offset(), None);
    }

    #[test]
    fn a_threat_beside_the_way_is_watched_from_a_sprint() {
        // Moving south (0) with the threat due west (+90): the look 45 toward it, forward and
        // left, sprint asked; the threat 45 off the look.
        let h = hold(90.0, 0.0);
        assert!(close(h.look, 45.0), "{h:?}");
        assert_eq!(h.keys, keys(true, false, true, false));
        assert!(h.sprint);
        assert!(close(h.look + h.keys.offset().unwrap(), 0.0));
        // The other side: forward and right.
        let h = hold(-90.0, 0.0);
        assert!(close(h.look, -45.0) && h.keys == keys(true, false, false, true) && h.sprint);
        // Ahead (within half a step): the look the way, forward only.
        let h = hold(20.0, 0.0);
        assert!(close(h.look, 0.0) && h.keys == F && h.sprint);
        // Across the wrap: moving 170, the threat at -100 (90 clockwise).
        let h = hold(-100.0, 170.0);
        assert!(close(h.look, -145.0) && h.sprint, "{h:?}");
        assert!(close(h.look + h.keys.offset().unwrap(), 170.0));
    }

    #[test]
    fn a_threat_behind_the_way_is_faced_with_no_sprint() {
        // A retreat: moving north (180) from a threat due south (0): back, facing it.
        let h = hold(0.0, 180.0);
        assert!(close(h.look, 0.0), "{h:?}");
        assert_eq!(h.keys, keys(false, true, false, false));
        assert!(!h.sprint);
        // The threat 100 off the way: the look the turned way nearest (90 off), a pure strafe.
        let h = hold(100.0, 0.0);
        assert!(close(h.look, 90.0) && h.keys == keys(false, false, true, false));
        assert!(!h.sprint);
        // 120 off: nearer 135 than 90, back and a side.
        let h = hold(120.0, 0.0);
        assert!(close(h.look, 135.0) && h.keys == keys(false, true, true, false));
        assert!(!h.sprint);
        // 150 off: back and a side.
        let h = hold(-150.0, 0.0);
        assert!(close(h.look, -135.0) && h.keys == keys(false, true, false, true));
        // Every case moves exactly along the way.
        for t in (-180..180).step_by(7) {
            for want in [-170.0, -30.0, 0.0, 95.0, 179.5] {
                let h = hold(f64::from(t), want);
                let way = h.look + h.keys.offset().unwrap();
                assert!(close(way, want), "threat {t} want {want}: {h:?}");
                let seen = wrap(f64::from(t) - h.look).abs();
                if h.sprint {
                    assert!(seen <= STEP + 1e-9, "threat {t} want {want}: {h:?}");
                } else {
                    assert!(seen <= STEP / 2.0 + 1e-9, "threat {t} want {want}: {h:?}");
                }
            }
        }
    }

    // >>> dodge sprint (70, L5)
    #[test]
    fn a_dodge_faces_its_way_to_sprint_with_the_threat_behind() {
        // Away north (180) from a dragon due south (0): faced north, forward alone, the sprint.
        let h = dodge_hold(0.0, 180.0);
        assert!(
            close(h.look, 180.0) && h.keys == F && h.sprint && h.faced,
            "{h:?}"
        );
        // The threat beside the way (90 off): watched as `hold` watches it, the sprint kept.
        let h = dodge_hold(90.0, 0.0);
        assert_eq!(h, hold(90.0, 0.0));
        assert!(h.sprint && !h.faced && h.keys.forward);
        // Every case: forward held, the sprint asked, the body exactly along the way, and the
        // threat watched (within a step of the look) whenever it is not faced away.
        for t in (-180..180).step_by(7) {
            for want in [-170.0, -30.0, 0.0, 95.0, 179.5] {
                let h = dodge_hold(f64::from(t), want);
                assert!(h.keys.forward && h.sprint, "threat {t} want {want}: {h:?}");
                let way = h.look + h.keys.offset().unwrap();
                assert!(close(way, want), "threat {t} want {want}: {h:?}");
                let seen = wrap(f64::from(t) - h.look).abs();
                assert_eq!(h.faced, seen > STEP + 1e-9, "threat {t} want {want}: {h:?}");
            }
        }
    }

    #[test]
    fn dodge_watching_asks_the_sprint_and_keeps_a_still_tick_still() {
        // A straight dodge's `toward` wished no sprint: asked all the same.
        let go = Controls {
            forward: true,
            yaw: 180.0,
            ..Controls::default()
        };
        let (c, h) = dodge_watching(go, 0.0);
        let h = h.unwrap();
        assert!(
            c.forward && !c.back && c.sprint && h.faced && h.sprint,
            "{c:?} {h:?}"
        );
        assert_eq!(
            c.yaw.to_bits(),
            180.0_f64.to_bits(),
            "its heading bit for bit"
        );
        assert_eq!(h.words(), "keys F, sprint asked");
        let still = Controls {
            yaw: 0.0,
            ..Controls::default()
        };
        let (s, h) = dodge_watching(still, 77.0);
        assert!(h.is_none() && !s.forward && close(s.yaw, 77.0));
        // `watching` is unchanged: back, no sprint.
        let (b, h) = watching(go, 0.0);
        assert!(b.back && !b.sprint && h.is_some_and(|h| !h.faced));
    }
    // <<< dodge sprint

    #[test]
    fn watching_keeps_a_still_tick_still() {
        let c = Controls {
            yaw: 0.0,
            ..Controls::default()
        };
        let (s, h) = watching(c, 77.0);
        assert!(h.is_none() && !s.forward && !s.back && !s.left && !s.right);
        assert!(close(s.yaw, 77.0));
        let go = Controls {
            forward: true,
            sprint: true,
            yaw: 0.0,
            ..Controls::default()
        };
        let (b, h) = watching(go, 180.0);
        assert!(b.back && !b.forward && !b.sprint && h.is_some_and(|h| !h.sprint));
    }
}
