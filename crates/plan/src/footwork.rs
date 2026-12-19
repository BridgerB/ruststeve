//! Issue 75: footwork against a melee mob (docs/problems/footwork.md, config/footwork.toml).
//!
//! A melee mob strikes when its attack box (its own box grown sideways by the attack reach)
//! touches the player's box and its cooldown is spent (`Mob.isWithinMeleeAttackRange`,
//! `MeleeAttackGoal.checkAndPerformAttack`); the player strikes from 3 blocks. So there is a band
//! the bot can strike from and the mob cannot: footwork keeps the bot in it. Inside the mob's
//! reach with its blow due, the bot backs out (diagonally, to the side it circles, when that
//! way is open); with no way back it raises the shield (`Move::Guard`, the planner's
//! `shield::Duty::guard`), or with none it stands and trades. Outside the mob's reach and inside
//! the bot's own, it steps across the mob's approach (`Move::Circle`) while the charge fills.
//!
//! Pure: the world, the body and the rules in, a move out; the defend writes it in the ledger.

use data::EntityKind;
use physics::Body;
use serde::Deserialize;
use world::World;

use crate::strike::FoeNext;

/// The rules, compiled in (an edit needs a rebuild).
pub const FOOTWORK_TOML: &str = include_str!("../../../config/footwork.toml");

/// config/footwork.toml: each number with its source there.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct FootRules {
    /// The switch for the paired races (issue 75): false and a melee fight's feet are not
    /// chosen (no let-come, no back, circle, guard or stand); the swarm's retreat and dig-in stay.
    #[serde(default = "on")]
    pub enabled: bool,
    /// How far a mob's attack box reaches past its own box, sideways.
    pub attack_reach: f64,
    /// Half the player's width.
    pub player_half_width: f64,
    /// The player's height.
    pub player_height: f64,
    /// Blocks outside the mob's reach the bot keeps when its blow is due.
    pub margin: f64,
    /// A foe this far under the bot's reach in height (a step it can jump) is answered as if level.
    pub climb: f64,
    /// A foe this far over the bot's head (a drop it takes in its stride) is answered as if level.
    pub drop: f64,
    /// A foe out of the bot's reach but this near its own reach is not walked at: it comes.
    pub let_come: f64,
    /// A blow due within this many ticks is "due": the bot gets out of reach first.
    pub blow_window: u64,
    /// The kinds footwork answers, with their boxes.
    pub kinds: Vec<Size>,
    /// When a fight is no fight (`swarm`).
    pub swarm: Swarm,
    /// 75e: a blaze's touch clock (`BlazeClock`).
    pub blaze: BlazeTouch,
    /// 75i: the health a burn still owes, counted off while the bot is alight.
    pub burn: f64,
}

// >>> 75e: the blaze's touch clock (docs/problems/footwork.md "Issue 75e")
/// config/footwork.toml [blaze]: ticks from each sign to the earliest touch.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub struct BlazeTouch {
    pub touch_every: u64,
    pub charge: u64,
    pub after_volley: u64,
}

/// When a blaze's next touch can land, from what the bot has seen of it: its charge flag turning
/// on or off (`Entity::blaze_charged`) and its touches on the bot. A blaze's touch and its
/// volley share one timer (config/footwork.toml [blaze]), so the end of a volley spends its touch
/// for 100 ticks, as a zombie's swing spends its blow for 20.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct BlazeClock {
    /// The flag as last read.
    pub seen: Option<bool>,
    /// The last change of the flag seen: to what, and the tick.
    pub turned: Option<(bool, u64)>,
    /// The tick of its last touch on the bot.
    pub touched: Option<u64>,
}

impl BlazeClock {
    /// One tick's read: the flag now, and whether a touch of it landed since the last read.
    pub fn read(&mut self, charged: bool, touched: bool, tick: u64) {
        if self.seen.is_some_and(|s| s != charged) {
            self.turned = Some((charged, tick));
        }
        self.seen = Some(charged);
        if touched {
            self.touched = Some(tick);
        }
    }

    /// Its next touch: `Due(n)` from the latest sign, `Unknown` with none seen (no change of the
    /// flag and no touch: the timer could be spent).
    pub fn next(&self, rules: &BlazeTouch, tick: u64) -> FoeNext {
        let from_flag = self
            .turned
            .map(|(on, at)| at + if on { rules.charge } else { rules.after_volley });
        let from_touch = self.touched.map(|at| at + rules.touch_every);
        from_flag
            .max(from_touch)
            .map_or(FoeNext::Unknown, |at| FoeNext::Due(at.saturating_sub(tick)))
    }
}
// <<< 75e

const fn on() -> bool {
    true
}

/// config/footwork.toml [swarm].
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Swarm {
    pub count: usize,
    pub radius: f64,
    pub dig_in_within: f64,
    pub depth: i32,
    pub dig_max_ticks: u64,
    pub dig_in_ticks: u64,
    /// In the overworld, no shaft whose floor reaches this y or lower.
    pub lava_level: i32,
    /// The switch for the shut-out (`shut_out`): a kind's `shut_out_within` is read only when on.
    #[serde(default)]
    pub shut_out: bool,
}

/// The radius a foe of `kind` is shut out within (its [[kinds]] row's `shut_out_within`), the
/// switch on; `None` for every other kind and with the switch off.
pub fn shut_out_radius(rules: &FootRules, kind: EntityKind) -> Option<f64> {
    if !rules.swarm.shut_out {
        return None;
    }
    rules
        .kinds
        .iter()
        .find(|s| EntityKind::from_name(&s.name) == Some(kind))
        .and_then(|s| s.shut_out_within)
}

/// The nearest live foe of a shut-out kind within its radius that `seen` admits: distance, id,
/// kind. The pick alone; `shut_out` adds the sight rule and the shaft.
pub fn shut_out_of(
    w: &World,
    rules: &FootRules,
    seen: &dyn Fn(&world::Entity) -> bool,
) -> Option<(f64, i32, EntityKind)> {
    let body = w.body?;
    w.entities
        .iter()
        .filter(|(_, e)| !e.dead && seen(e))
        .filter_map(|(id, e)| {
            let r = shut_out_radius(rules, e.kind)?;
            let d = (0..3)
                .map(|i| (e.pos[i] - body.pos[i]).powi(2))
                .sum::<f64>()
                .sqrt();
            (d <= r).then_some((d, *id, e.kind))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)))
}

/// The foe the bot shuts itself in from now: `shut_out_of` by the sight rule, and only where a
/// shut-out can be made: the bot stands in a shaft one wide, or one can be dug where it stands
/// (`dig_in::DigIn::new` begins with a dig; a pillar two high is under a tall mob's reach, so
/// it does not count). Elsewhere `None`, and the kind is fought as before.
pub fn shut_out(w: &World, rules: &FootRules) -> Option<(f64, i32, EntityKind)> {
    let found = shut_out_of(w, rules, &|e| crate::seen::entity_seen(w, e))?;
    let s = &rules.swarm;
    let shaft = crate::dig_in::in_shaft(w)
        || crate::dig_in::DigIn::new(w, 0, s.dig_in_ticks, s.dig_max_ticks, s.depth, s.lava_level)
            .is_ok_and(|d| d.phase == crate::dig_in::Phase::Dig);
    shaft.then_some(found)
}

/// The melee foes (kinds footwork answers, alive) within `radius` of the feet, nearest first:
/// distance and id.
pub fn melee_near(w: &World, rules: &FootRules, radius: f64) -> Vec<(f64, i32)> {
    let Some(body) = w.body else {
        return Vec::new();
    };
    let mut out: Vec<(f64, i32)> = w
        .entities
        .iter()
        .filter(|(_, e)| !e.dead && rules.size(e.kind).is_some())
        .map(|(id, e)| {
            let d = (0..3)
                .map(|i| (e.pos[i] - body.pos[i]).powi(2))
                .sum::<f64>()
                .sqrt();
            (d, *id)
        })
        .filter(|(d, _)| *d <= radius)
        .collect();
    out.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    out
}

/// The width a one-wide cell leaves beside the bot's body: 1 less the player's 0.6.
const BESIDE: f64 = 0.4;

/// Whether a mob fits in a shaft one wide beside the bot (a silverfish, an endermite: 0.4 wide):
/// no shaft keeps it out (docs/problems/end-kit-down.md wall 4).
pub fn fits_beside(rules: &FootRules, kind: EntityKind) -> bool {
    rules.size(kind).is_some_and(|(width, _)| width <= BESIDE)
}

/// The melee foes within `radius` that fit beside the bot in a shaft, nearest first.
pub fn small_near(w: &World, rules: &FootRules, radius: f64) -> Vec<(f64, i32)> {
    let mut out = melee_near(w, rules, radius);
    out.retain(|(_, id)| {
        w.entities
            .get(id)
            .is_some_and(|e| fits_beside(rules, e.kind))
    });
    out
}

/// How many melee foes press the bot when that is a swarm (`swarm.count` or more within
/// `swarm.radius`, not the small ones a retreat into a shaft does not shut out): the defend
/// retreats from it, never fights it.
pub fn swarm(w: &World, rules: &FootRules) -> Option<usize> {
    let n = melee_near(w, rules, rules.swarm.radius).len()
        - small_near(w, rules, rules.swarm.radius).len();
    (n >= rules.swarm.count).then_some(n)
}

/// A mob kind's box, by its registry name.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Size {
    pub name: String,
    pub width: f64,
    pub height: f64,
    /// One seen foe of this kind within this many blocks and the bot digs in (`shut_out`).
    #[serde(default)]
    pub shut_out_within: Option<f64>,
}

impl FootRules {
    pub fn parse(text: &str) -> Result<Self, String> {
        toml::from_str(text).map_err(|e| format!("config/footwork.toml: {e}"))
    }

    /// The compiled-in rules.
    pub fn compiled() -> Result<Self, String> {
        Self::parse(FOOTWORK_TOML)
    }

    /// The box of a kind footwork answers: its width and height.
    pub fn size(&self, kind: EntityKind) -> Option<(f64, f64)> {
        self.kinds
            .iter()
            .find(|s| EntityKind::from_name(&s.name) == Some(kind))
            .map(|s| (s.width, s.height))
    }

    /// The distance from the mob's centre to the bot's, along either horizontal axis, inside
    /// which the mob's attack box meets the bot's box (the two are boxes: the test is per axis).
    pub fn its_reach(&self, kind: EntityKind) -> Option<f64> {
        self.size(kind)
            .map(|(width, _)| width / 2.0 + self.attack_reach + self.player_half_width)
    }
}

/// The way the bot circles a mob: the left key or the right one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Side {
    #[default]
    Left,
    Right,
}

impl Side {
    pub fn other(self) -> Self {
        match self {
            Self::Left => Self::Right,
            Self::Right => Self::Left,
        }
    }
}

/// What the feet do this tick of a fight in reach.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Move {
    /// Outside the mob's reach (or its blow is not due): stand, face it, strike when charged.
    Hold,
    /// Outside its reach, inside the bot's: across its approach while the charge fills.
    Circle(Side),
    /// Inside its reach with its blow due: back out, with a side key when that way is open.
    Back(Option<Side>),
    /// Inside its reach, its blow due, no way back: the shield up toward it, no strike.
    Guard,
    /// Inside its reach, its blow due, no way back and no shield: stand and strike.
    Stand,
}

impl Move {
    /// The keys: forward, back, left, right.
    pub fn keys(self) -> (bool, bool, bool, bool) {
        match self {
            Self::Hold | Self::Guard | Self::Stand => (false, false, false, false),
            Self::Circle(Side::Left) => (false, false, true, false),
            Self::Circle(Side::Right) => (false, false, false, true),
            Self::Back(None) => (false, true, false, false),
            Self::Back(Some(Side::Left)) => (false, true, true, false),
            Self::Back(Some(Side::Right)) => (false, true, false, true),
        }
    }

    /// The way the body moves under these keys, facing `facing` (degrees): left is the facing
    /// less 90 (`Entity.getInputVector` turns the input `(left, forward)` by the yaw).
    pub fn heading(self, facing: f64) -> Option<f64> {
        let off = match self {
            Self::Hold | Self::Guard | Self::Stand => return None,
            Self::Circle(Side::Left) => -90.0,
            Self::Circle(Side::Right) => 90.0,
            Self::Back(None) => 180.0,
            Self::Back(Some(Side::Left)) => -135.0,
            Self::Back(Some(Side::Right)) => 135.0,
        };
        Some((facing + off).rem_euclid(360.0))
    }

    /// The ledger's word for it.
    pub fn word(self) -> &'static str {
        match self {
            Self::Hold => "hold",
            Self::Circle(_) => "circle",
            Self::Back(_) => "back out",
            Self::Guard => "guard",
            Self::Stand => "stand",
        }
    }
}

/// The tick's footing: the move, how far outside the mob's reach the bot stands (negative:
/// inside), and when its blow is due (`None`: not seen yet).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Footing {
    pub mv: Move,
    pub gap: f64,
    pub due: Option<u64>,
    /// Its box is not in height with the bot's yet: a step under or a drop over it.
    pub off_level: bool,
    /// The back move goes up a one-block step, with a jump (`step_up_way`): no level way back
    /// was open (75c, race 47107563576 rs-l01-b02: a bot that cut stairs down stood in a zombie's
    /// reach, its blow due, and took it).
    pub climb: bool,
}

/// Whether the body can step along `yaw`: no lava, fire or deep drop ahead (the fight's own
/// close-in test), and the cells at the feet and the head there seen open.
pub fn open_way(w: &World, body: &Body, yaw: f64) -> bool {
    if !crate::defend::safe_ahead(w, body, yaw) || crate::defend::fire_ahead(w, body.pos, yaw) {
        return false;
    }
    let rad = yaw.to_radians();
    let ahead = crate::path::feet_cell([
        body.pos[0] - rad.sin() * 0.9,
        body.pos[1],
        body.pos[2] + rad.cos() * 0.9,
    ]);
    let open = |c: crate::path::Cell| {
        crate::cast::seen(w, c).is_some_and(|k| {
            data::generated::shapes::collision(k) == Some(data::types::Collision::Empty)
        })
    };
    open(ahead) && open((ahead.0, ahead.1 + 1, ahead.2))
}

/// Whether the body can back up a one-block step along `yaw`: the cell ahead at the feet a full
/// block, the two over it air (seen), the cell over the head air (the jump's room), and no fire
/// ahead. Air, not merely open: lava and water have no collision either.
pub fn step_up_way(w: &World, body: &Body, yaw: f64) -> bool {
    if crate::defend::fire_ahead(w, body.pos, yaw) {
        return false;
    }
    let rad = yaw.to_radians();
    let ahead = crate::path::feet_cell([
        body.pos[0] - rad.sin() * 0.9,
        body.pos[1],
        body.pos[2] + rad.cos() * 0.9,
    ]);
    let feet = crate::path::feet_cell(body.pos);
    let air = |c: crate::path::Cell| {
        matches!(
            crate::cast::seen(w, c),
            Some(data::BlockKind::Air | data::BlockKind::CaveAir | data::BlockKind::VoidAir)
        )
    };
    let full = crate::cast::seen(w, ahead).and_then(data::generated::shapes::collision)
        == Some(data::types::Collision::Full);
    full && air((ahead.0, ahead.1 + 1, ahead.2))
        && air((ahead.0, ahead.1 + 2, ahead.2))
        && air((feet.0, feet.1 + 2, feet.2))
}

/// The melee foe as the fight sees it: its feet, its kind and when its next blow can land.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Foe {
    pub pos: [f64; 3],
    pub kind: EntityKind,
    pub next: FoeNext,
}

/// How far the bot stands outside the reach of the mob `id` (negative: inside), on the wider of
/// the two axes. `None`: no such mob, or a kind footwork does not answer.
pub fn gap(w: &World, id: i32, rules: &FootRules) -> Option<f64> {
    let body = w.body?;
    let e = w.entities.get(&id).filter(|e| !e.dead)?;
    let axis = (e.pos[0] - body.pos[0])
        .abs()
        .max((e.pos[2] - body.pos[2]).abs());
    Some(axis - rules.its_reach(e.kind)?)
}

/// The footing against a melee `foe`, the bot circling to `side`, with a shield in the off
/// hand or not. `None` when footwork has no say:
/// a kind it does not answer, a foe that deals no melee blow, the body off the ground or in
/// water, or the mob above or below the bot's box.
pub fn choose(
    w: &World,
    body: &Body,
    foe: &Foe,
    side: Side,
    shield: bool,
    rules: &FootRules,
) -> Option<Footing> {
    let Foe {
        pos: foe,
        kind,
        next,
    } = *foe;
    let (_, height) = rules.size(kind)?;
    let reach = rules.its_reach(kind)?;
    if !body.on_ground || body.in_water || body.in_lava {
        return None;
    }
    // The attack box is grown sideways only: a mob whose box does not overlap the bot's in
    // height cannot strike it, but one a step under or a drop over it is in height within a few
    // ticks (docs/problems/footwork.md "The step").
    if foe[1] >= body.pos[1] + rules.player_height + rules.drop
        || foe[1] + height + rules.climb <= body.pos[1]
    {
        return None;
    }
    let due = match next {
        FoeNext::NotMelee => return None,
        FoeNext::Unknown => None,
        FoeNext::Due(n) => Some(n),
    };
    let axis = (foe[0] - body.pos[0])
        .abs()
        .max((foe[2] - body.pos[2]).abs());
    let gap = axis - reach;
    let soon = due.is_none_or(|n| n <= rules.blow_window);
    let facing = crate::walk::yaw_to(body.pos, foe);
    let way = |mv: Move| mv.heading(facing).is_some_and(|y| open_way(w, body, y));
    let backs = [
        Move::Back(Some(side)),
        Move::Back(None),
        Move::Back(Some(side.other())),
    ];
    let up = |mv: Move| mv.heading(facing).is_some_and(|y| step_up_way(w, body, y));
    let mut climb = false;
    let mv = if gap < rules.margin && soon {
        backs
            .into_iter()
            .find(|m| way(*m))
            .or_else(|| {
                let m = backs.into_iter().find(|m| up(*m));
                climb = m.is_some();
                m
            })
            .unwrap_or(if shield { Move::Guard } else { Move::Stand })
    } else if gap >= rules.margin {
        [Move::Circle(side), Move::Circle(side.other())]
            .into_iter()
            .find(|m| way(*m))
            .unwrap_or(Move::Hold)
    } else {
        Move::Hold
    };
    let off_level = foe[1] >= body.pos[1] + rules.player_height || foe[1] + height <= body.pos[1];
    Some(Footing {
        mv,
        gap,
        due,
        off_level,
        climb,
    })
}
