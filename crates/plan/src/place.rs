//! The place task (brain/ruststeve/design/placing.md): put a held block down on the floor beside
//! the feet (or a block up or down), the item held first (`hold`), then `use_item_on` the top of the floor block, then the
//! block update that shows it there. A cell the body is in, or one with nothing solid under it,
//! is never chosen; a placement the server refused (the update shows something else) is tried in
//! another cell, and the third refusal fails.

use data::{BlockKind, ItemKind};
use world::{Act, BlockPos, World};

use crate::dig::{Dig, DigStatus};
use crate::hold::{self, Hold};
use crate::path::Cell;

/// Ticks to wait for the block update before a placement counts as refused.
pub const CONFIRM_TICKS: u64 = 40;
/// Tries before the task fails.
pub const MAX_TRIES: u32 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum PlaceFailure {
    /// The item is not held and not in the inventory.
    Missing,
    /// No floor cell beside the feet takes it.
    NoRoom,
    /// Three placements were refused.
    Refused,
    Lost,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaceStatus {
    Running,
    Done(Cell),
    Failed(PlaceFailure),
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Place {
    pub block: BlockKind,
    pub item: ItemKind,
    /// The cell tried, and when the click went.
    pub at: Option<(Cell, u64)>,
    pub tried: Vec<Cell>,
    pub started: u64,
    /// A wall cell being dug to make room (issue 13b: a furnace in a one-wide staircase whose
    /// only free cell the table took), and how many have been.
    #[serde(default)]
    pub clearing: Option<Dig>,
    #[serde(default)]
    pub cleared: u32,
    /// fx-stall (#197): digs of a wall with a falling block over it (sand, gravel), which falls
    /// in and is dug again; counted apart from `cleared`, at most `MAX_FALLING_DIGS`.
    #[serde(default)]
    pub falling_digs: u32,
    /// Issue 85c: the one cell it may go in (a bucket's water poured into a hole dug for it);
    /// no other is chosen and no wall is dug for room.
    #[serde(default)]
    pub only: Option<Cell>,
    /// Only a cell with no full block over it (a chest under one does not open): recovery's
    /// pickaxe cache (issue 81). No wall is dug for room then.
    #[serde(default)]
    pub headroom: bool,
    /// stand-cell: the cells round the body are counted from `path::stand_cell` (the cell over
    /// soul sand the feet rest in), and soul sand is a floor (`floor_for`). Off: `feet_cell`.
    #[serde(default)]
    pub stand: bool,
}

/// Wall cells dug to make room before the task fails `NoRoom`.
pub const MAX_CLEARED: u32 = 2;

/// fx-stall (#197): digs of a wall under falling blocks before the place fails `NoRoom`: a
/// wall cell and the sand over it, dug until the column is open. Race 47695350599's rs-l01-b03
/// dug in for the night at (-109, 62, 56) in badlands sand three deep (sand at y 62 to 64 over
/// sandstone, why probe 47774992803), every wall refused for the sand over it, and failed its
/// table's place `NoRoom` 819 times until no-progress.
pub const MAX_FALLING_DIGS: u32 = 6;

/// Blocks put down to be dug and taken back (a table, a furnace): never beside a nether portal.
/// Issue 82 wall 18: race 47418552798 lane 0 stood in its arrival portal, put its table beside
/// it, and the table's drop, dug, fell into the portal and was carried to the overworld (the
/// dig read `Taken`; probe 47426698957): 57 nuggets with no table to the cap.
pub const TAKEN_BACK: [BlockKind; 2] = [BlockKind::CraftingTable, BlockKind::Furnace];

/// Whether a nether portal block is in any of the 26 cells round `c` (an item that touches one
/// goes through it).
pub fn by_portal(w: &World, (x, y, z): Cell) -> bool {
    (-1..=1).any(|dx| {
        (-1..=1).any(|dy| {
            (-1..=1).any(|dz| kind(w, (x + dx, y + dy, z + dz)) == Some(BlockKind::NetherPortal))
        })
    })
}

fn above((x, y, z): Cell) -> Cell {
    (x, y + 1, z)
}

fn kind(w: &World, (x, y, z): Cell) -> Option<BlockKind> {
    w.block_at(BlockPos::new(x, y, z))
}

fn empty(k: Option<BlockKind>) -> bool {
    matches!(
        k,
        Some(BlockKind::Air | BlockKind::CaveAir | BlockKind::ShortGrass | BlockKind::Fern)
    )
}

// >>> 76 (bow-mobs.md wall 8): a single snow layer is replaced by a block put into it (vanilla
// SnowLayerBlock.canBeReplaced: layers 1, its default state). A cold bot on snowy_taiga "in snow"
// failed 48 gravel redigs at once with no room beside its feet (race 47054631291 b04).
/// One snow layer at `c`: room for a placed block.
fn one_snow_layer(w: &World, (x, y, z): Cell) -> bool {
    w.block_at(BlockPos::new(x, y, z)) == Some(BlockKind::Snow)
        && w.state_at(BlockPos::new(x, y, z)) == BlockKind::Snow.info().map(|i| i.default_state)
}
// <<< 76

/// Blocks a right-click opens instead of placing against (the server opens their menu): never a
/// floor to place on (issue 13b: a furnace clicked onto the table opened it).
/// Blocks a right-click opens instead of placing against (never clicked to put a block).
pub const OPENS: &[BlockKind] = &[
    BlockKind::CraftingTable,
    BlockKind::Furnace,
    BlockKind::BlastFurnace,
    BlockKind::Smoker,
    BlockKind::Chest,
    BlockKind::TrappedChest,
    BlockKind::Barrel,
];

fn full(k: Option<BlockKind>) -> bool {
    k.and_then(data::generated::shapes::collision) == Some(data::types::Collision::Full)
}

/// stand-cell: a block a placed block rests on, and a wall dug for its room: a full block, or,
/// when asked, soul sand (a box 0.875 high, so not `full`). Race 50762252670 lane 0 stood in its
/// tunnel through a soul sand valley at (-521, 41.9, -40) with no pickaxe, 45 cobblestone, 3
/// sticks and a table: the feet floored into the soul sand's own cell, no cell round it was a
/// floor or a wall, and the table's place failed `NoRoom` 16 times in two rounds; it cut the
/// fortress's bricks by hand, 600 ticks a stair, for the last 13,000 ticks.
#[must_use]
pub fn floor_for(k: Option<BlockKind>, stand: bool) -> bool {
    full(k) || (stand && k == Some(BlockKind::SoulSand))
}

impl Place {
    pub fn new(block: BlockKind, tick: u64) -> Option<Self> {
        let item = block.info().and_then(|i| ItemKind::from_name(i.name))?;
        Some(Self {
            block,
            item,
            at: None,
            tried: Vec::new(),
            started: tick,
            clearing: None,
            cleared: 0,
            falling_digs: 0,
            only: None,
            headroom: false,
            stand: false,
        })
    }

    /// stand-cell: asked for by the planner (`[survival] place_stand_cell`).
    #[must_use]
    pub fn on_stand(mut self, on: bool) -> Self {
        self.stand = on;
        self
    }

    /// The body's cell for the cells round it.
    fn feet(&self, w: &World, pos: [f64; 3]) -> Cell {
        if self.stand {
            crate::path::stand_cell(w, pos)
        } else {
            crate::path::feet_cell(pos)
        }
    }

    /// Issue 85c: `item` used on the floor under `cell` puts `block` there (a water bucket's
    /// water), into that cell only.
    pub fn into_cell(block: BlockKind, item: ItemKind, cell: Cell, tick: u64) -> Self {
        Self {
            block,
            item,
            at: None,
            tried: Vec::new(),
            started: tick,
            clearing: None,
            cleared: 0,
            falling_digs: 0,
            only: Some(cell),
            headroom: false,
            stand: false,
        }
    }

    /// As `new`, onto a cell with no full block over it (`headroom`).
    pub fn with_headroom(block: BlockKind, tick: u64) -> Option<Self> {
        Self::new(block, tick).map(|p| Self {
            headroom: true,
            ..p
        })
    }

    /// Whether a cell to put the block on is beside the feet now.
    pub fn has_room(&self, w: &World) -> bool {
        self.choose(w).is_some()
    }

    /// A floor cell beside the feet (straight neighbours first, then diagonals) that is empty,
    /// has a full block under it and is not one the body's box is in.
    fn choose(&self, w: &World) -> Option<Cell> {
        let body = w.body?;
        let (fx, fy, fz) = self.feet(w, body.pos);
        let b = physics::aabb(body.pos);
        let in_body = |(x, y, z): Cell| {
            let c = [
                f64::from(x),
                f64::from(y),
                f64::from(z),
                f64::from(x) + 1.0,
                f64::from(y) + 1.0,
                f64::from(z) + 1.0,
            ];
            (0..3).all(|a| physics::overlaps(&b, &c, a))
        };
        [
            (1, 0),
            (-1, 0),
            (0, 1),
            (0, -1),
            (1, 1),
            (1, -1),
            (-1, 1),
            (-1, -1),
        ]
        .into_iter()
        // At the feet's height, then a block up (the stair just come down, in a staircase
        // whose walls are solid at the feet: found by issue 11b's sim measure), then a block down.
        .flat_map(|(dx, dz)| [0, 1, -1].map(|dy| (fx + dx, fy + dy, fz + dz)))
        .chain(self.only)
        .filter(|c| self.only.is_none_or(|o| o == *c))
        .find(|c| {
            !self.tried.contains(c)
                && (empty(kind(w, *c)) || one_snow_layer(w, *c))
                && floor_for(kind(w, (c.0, c.1 - 1, c.2)), self.stand)
                && !kind(w, (c.0, c.1 - 1, c.2)).is_some_and(|k| OPENS.contains(&k))
                && !in_body(*c)
                && (!self.headroom || !full(kind(w, (c.0, c.1 + 1, c.2))))
                && !(self.only.is_none() && TAKEN_BACK.contains(&self.block) && by_portal(w, *c))
        })
    }

    /// A wall cell beside the feet to dig for room: a full block at the feet's height with a full
    /// block under it, nothing above it at head height but air or another wall, no fluid near.
    fn wall(&self, w: &World) -> Option<Cell> {
        if self.headroom {
            return None;
        }
        let body = w.body?;
        let (fx, fy, fz) = self.feet(w, body.pos);
        [(1, 0), (-1, 0), (0, 1), (0, -1)]
            .into_iter()
            .map(|(dx, dz)| (fx + dx, fy, fz + dz))
            .find(|c| {
                floor_for(kind(w, *c), self.stand)
                    && floor_for(kind(w, (c.0, c.1 - 1, c.2)), self.stand)
                    // Wall 18: never a portal's frame dug for a table's room (race 47428491729
                    // lane 0 stood in its portal and its place ran 4,700 ticks on the frame).
                    && !(TAKEN_BACK.contains(&self.block) && by_portal(w, *c))
                    && crate::stairs::refusal_unfalling(w, &[*c], (c.0, c.1 - 1, c.2)).is_none()
                    // fx-stall (#197): a wall under sand only while its digs last.
                    && (self.falling_digs < MAX_FALLING_DIGS
                        || !crate::stairs::falls(kind(w, (c.0, c.1 + 1, c.2))))
                    // Never into an aquifer: a wall with water on any side floods when dug, and a
                    // bot at y 12 dug flooding walls for 23,000 ticks (docs/problems/iron-kit.md
                    // wall 23).
                    && [(1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1)]
                        .iter()
                        .all(|(dx, dy, dz)| {
                            !matches!(
                                kind(w, (c.0 + dx, c.1 + dy, c.2 + dz)),
                                Some(BlockKind::Water | BlockKind::Lava | BlockKind::BubbleColumn)
                            )
                        })
            })
    }

    pub fn step(&mut self, w: &World, tick: u64) -> (Option<Act>, PlaceStatus) {
        if w.body.is_none() {
            return (None, PlaceStatus::Failed(PlaceFailure::Lost));
        }
        if let Some(d) = &mut self.clearing {
            let (_, act, status) = d.step(w, tick);
            match status {
                DigStatus::Running => return (act, PlaceStatus::Running),
                DigStatus::Done | DigStatus::Failed(_) => {
                    self.clearing = None;
                    if act.is_some() {
                        return (act, PlaceStatus::Running);
                    }
                }
            }
        }
        if let Some((c, sent)) = self.at {
            if kind(w, c) == Some(self.block) {
                return (None, PlaceStatus::Done(c));
            }
            if tick.saturating_sub(sent) < CONFIRM_TICKS {
                return (None, PlaceStatus::Running);
            }
            self.at = None;
            if self.tried.len() >= MAX_TRIES as usize {
                return (None, PlaceStatus::Failed(PlaceFailure::Refused));
            }
        }
        match hold::toward(w, self.item) {
            Hold::Held => {}
            Hold::Act(a) => return (Some(a), PlaceStatus::Running),
            Hold::Wait => return (None, PlaceStatus::Running),
            Hold::Missing => return (None, PlaceStatus::Failed(PlaceFailure::Missing)),
        }
        let Some(c) = self.choose(w) else {
            if let Some(wall) = self.wall(w).filter(|_| self.only.is_none())
                && (self.cleared < MAX_CLEARED || crate::stairs::falls(kind(w, above(wall))))
            {
                if crate::stairs::falls(kind(w, above(wall))) {
                    self.falling_digs += 1;
                } else {
                    self.cleared += 1;
                }
                self.clearing = Some(Dig::new(w, wall, tick));
                return (None, PlaceStatus::Running);
            }
            return (None, PlaceStatus::Failed(PlaceFailure::NoRoom));
        };
        self.tried.push(c);
        self.at = Some((c, tick));
        // A bucket has no use on a block: the server pours along the look (`handleUseItem`), so
        // the use goes with `bucket_look` (race 47285061796: 14 pours sent as uses on the
        // hole's floor, each `NoRoom` with no water).
        if self.bucket() {
            return (Some(Act::UseItem), PlaceStatus::Running);
        }
        let act = Act::UseOn {
            pos: BlockPos::new(c.0, c.1 - 1, c.2),
            face: 1,
        };
        (Some(act), PlaceStatus::Running)
    }

    fn bucket(&self) -> bool {
        matches!(self.item, ItemKind::WaterBucket | ItemKind::LavaBucket)
    }

    /// A bucket's place: the look at the top of the floor in the cell chosen (the controls carry
    /// it on the use's tick), else none.
    pub fn bucket_look(&self, w: &World) -> Option<(f64, f32)> {
        if !self.bucket() {
            return None;
        }
        let body = w.body?;
        let c = self.at.map(|(c, _)| c).or_else(|| self.choose(w))?;
        let eye = [body.pos[0], body.pos[1] + physics::EYE_HEIGHT, body.pos[2]];
        Some(crate::walk::look_at(
            eye,
            [
                f64::from(c.0) + 0.5,
                f64::from(c.1) + 0.02,
                f64::from(c.2) + 0.5,
            ],
        ))
    }
}
