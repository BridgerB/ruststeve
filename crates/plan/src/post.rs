//! The built fight post (config/post.toml): a nook on the blaze spawner's deck, its open side
//! toward the spawner. The open deck (`defend::post_cells`) is where every spawn is within a
//! strike, and it is refused whenever more than `defend::POST_EYES` shooters see every cell of
//! it; three walls and a roof leave only the spawner's side to see the bot from. Pure: the
//! rules and the side; the planner (`Plan::built_post_step`) places the blocks and notes them.

use serde::Deserialize;

use crate::path::Cell;

/// The rules, compiled in (an edit needs a rebuild).
pub const POST_TOML: &str = include_str!("../../../config/post.toml");

/// config/post.toml: each value with its source there.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct PostRules {
    /// Whether the nook is built on the deck at all.
    pub built: bool,
    /// Blocks the nook may take where the bot stands.
    pub max_blocks: u32,
    /// Whether the heal pocket goes up in the fight for the rods (`Plan::heal_pocket_fight`).
    #[serde(default)]
    pub heal_fight: bool,
    /// Health at or under which it goes up.
    #[serde(default)]
    pub heal_below: u16,
    /// Health at which its rest is over.
    #[serde(default)]
    pub heal_until: u16,
    /// Pockets a run at most.
    #[serde(default)]
    pub heal_pockets: u32,
}

impl PostRules {
    /// Parses config/post.toml's text.
    pub fn parse(text: &str) -> Result<Self, String> {
        toml::from_str(text).map_err(|e| format!("config/post.toml: {e}"))
    }

    /// Whether the bot walls itself in at the spawner at all (either switch).
    pub fn walls(&self) -> bool {
        self.built || self.heal_fight
    }

    /// The compiled-in rules; a file that does not parse is off.
    pub fn compiled() -> Self {
        Self::parse(POST_TOML).unwrap_or(Self {
            built: false,
            max_blocks: 0,
            heal_fight: false,
            heal_below: 0,
            heal_until: 0,
            heal_pockets: 0,
        })
    }
}

/// Blocks on the plane within which a blaze calls the healed bot out of its nook: the deck is
/// `defend::POST_CELLS` (2) round the spawner and a spawn lands within 4 of it (vanilla
/// BaseSpawner's spawn range), so 8 covers every spawn from any deck cell.
pub const SALLY_RANGE: f64 = 8.0;

/// `open_side` among the sides that are open: the sides in the order toward the spawner on the
/// farther axis, toward it on the other, then away on each, the first whose cell beside the feet
/// `open` says is open at the feet and the head. With none open, `open_side`'s (the firing run
/// 50465009195 left "open" a side that was a brick of the deck).
pub fn open_side_of(open: impl Fn(Cell) -> bool, feet: Cell, spawner: Cell) -> (i32, i32) {
    let first = open_side(feet, spawner);
    let (dx, dz) = (spawner.0 - feet.0, spawner.2 - feet.2);
    let second = if first.1 == 0 {
        (0, if dz < 0 { -1 } else { 1 })
    } else {
        (if dx < 0 { -1 } else { 1 }, 0)
    };
    [first, second, (-second.0, -second.1), (-first.0, -first.1)]
        .into_iter()
        .find(|d| {
            let c = (feet.0 + d.0, feet.1, feet.2 + d.1);
            open(c) && open((c.0, c.1 + 1, c.2))
        })
        .unwrap_or(first)
}

/// Ticks between two "post nook: held to heal" notes (10 s: a senses row's span).
pub const HELD_NOTE_TICKS: u64 = 200;

/// The side of `feet` left open: the step on the plane toward the spawner, along the axis it is
/// farther on (x on a tie, and with the spawner straight over or under the feet).
pub fn open_side(feet: Cell, spawner: Cell) -> (i32, i32) {
    let (dx, dz) = (spawner.0 - feet.0, spawner.2 - feet.2);
    if dx.abs() >= dz.abs() {
        (if dx < 0 { -1 } else { 1 }, 0)
    } else {
        (0, dz.signum())
    }
}
