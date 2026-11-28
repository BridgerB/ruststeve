//! The shapes the generated tables are made of. Hand-written; the values are generated.

use crate::generated::blocks::BlockKind;
use crate::generated::entities::EntityKind;
use crate::generated::items::ItemKind;
use crate::generated::mobs::MobCategory;

/// The server version the tables were generated from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Version {
    pub id: &'static str,
    pub protocol: u32,
    pub world: u32,
    pub java: u32,
}

/// One block property and its values, in the order the state ids count through them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Property {
    pub name: &'static str,
    pub values: &'static [&'static str],
}

/// A block's state ids (`first_state..=last_state`, the last property counting fastest), its
/// default state and its properties.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlockInfo {
    pub name: &'static str,
    /// The definition type from the blocks report, without its namespace (`slab`, `stair`,
    /// `block`): how the game builds the block; routes classify by it.
    pub definition: &'static str,
    pub first_state: u32,
    pub last_state: u32,
    pub default_state: u32,
    pub properties: &'static [Property],
}

/// How a crafting recipe is laid out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// A pattern trimmed like vanilla trims it; `cells` row by row, `None` an empty cell. Each
    /// cell accepts any of its items.
    Shaped {
        width: u8,
        height: u8,
        cells: &'static [Option<&'static [ItemKind]>],
    },
    /// Ingredients in any cells; each accepts any of its items.
    Shapeless {
        ingredients: &'static [&'static [ItemKind]],
    },
}

/// A shaped or shapeless crafting recipe.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Recipe {
    pub id: &'static str,
    pub result: ItemKind,
    pub count: u8,
    pub shape: Shape,
}

/// A furnace recipe: any one of `input` cooks into `count` of `result` in `ticks` game ticks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Smelt {
    pub id: &'static str,
    pub input: &'static [ItemKind],
    pub result: ItemKind,
    pub count: u8,
    pub ticks: u32,
}

/// One loot try: `item` drops with probability `chance` (1.0 always).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drop {
    pub item: ItemKind,
    pub chance: f64,
}

/// A block's loot tries, in the order the game tries them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlockDrops {
    pub block: BlockKind,
    pub tries: &'static [Drop],
}

/// A mob's drop: the item and the range its count is rolled in (issue 12c).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MobDrop {
    pub item: ItemKind,
    pub min: i64,
    pub max: i64,
}

/// A mob's unconditioned loot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MobDrops {
    pub entity: EntityKind,
    pub drops: &'static [MobDrop],
}

/// A dimension type's column: `sections` 16-block sections from `min_y`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DimensionType {
    pub name: &'static str,
    pub id: u32,
    pub min_y: i32,
    pub height: u32,
    pub sections: u32,
    pub logical_height: u32,
    pub coordinate_scale: f64,
}

/// The tool kind a `mineable/*` tag names.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ToolKind {
    Pickaxe,
    Axe,
    Shovel,
    Hoe,
}

/// The lowest tool tier a `needs_*_tool` tag asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Tier {
    Stone,
    Iron,
    Diamond,
}

/// Which tool kind mines a block faster, and the lowest tier that makes it drop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Harvest {
    pub block: BlockKind,
    pub tool: Option<ToolKind>,
    pub needs: Option<Tier>,
}

/// The index of `name` in a registry name table, which is what the wire sends.
pub fn index_of(table: &[&str], name: &str) -> Option<u32> {
    table
        .iter()
        .position(|n| *n == name)
        .and_then(|i| u32::try_from(i).ok())
}

/// A block's default-state collision shape, read from the game (`getCollisionShape`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Collision {
    /// Nothing to stand on or bump into (air, flowers, portals).
    Empty,
    /// A full cube.
    Full,
    /// Neither: `top` is the top of the shape in blocks (a slab 0.5, a carpet 0.0625).
    Partial { top: f64 },
}

/// What a block does to a body moving on it, read from the game (`Block.getSpeedFactor`,
/// `getJumpFactor`, `getFriction`; the game's own floats).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Movement {
    /// The horizontal velocity is multiplied by this after each move of a body standing in or
    /// on the block (soul sand and honey 0.4).
    pub speed_factor: f32,
    /// A jump's velocity is multiplied by this (honey 0.5).
    pub jump_factor: f32,
    /// The slipperiness of the block underfoot (ice 0.98, slime 0.8).
    pub friction: f32,
}

impl Movement {
    /// Every block that sets none of them (`BlockBehaviour.Properties`' defaults).
    pub const DEFAULT: Movement = Movement {
        speed_factor: 1.0,
        jump_factor: 1.0,
        friction: 0.6,
    };
}

/// A tool material (`ToolMaterial`): mining speed, durability, and the block tag it cannot drop.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToolMaterial {
    /// The constant's name, lower-cased (`wood`, `stone`, `iron`, `gold`, ...).
    pub name: &'static str,
    pub speed: f32,
    pub durability: u32,
    /// The block tag (without namespace) this material cannot get drops from.
    pub incorrect_for_drops: &'static str,
}

/// A tool (an item with the `tool` component): its speed against the blocks it mines faster
/// than a hand (sorted by block id; 1.0 elsewhere) and the blocks whose drops it gets (sorted).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tool {
    pub item: ItemKind,
    pub speeds: &'static [(BlockKind, f32)],
    pub correct: &'static [BlockKind],
}

impl Tool {
    /// Its speed against a block (`Item.getDestroySpeed` on the block's default state).
    pub fn speed(&self, block: BlockKind) -> f32 {
        self.speeds
            .binary_search_by_key(&block.id(), |(b, _)| b.id())
            .ok()
            .and_then(|i| self.speeds.get(i))
            .map_or(1.0, |(_, s)| *s)
    }

    /// Whether it gets the block's drops (`ItemStack.isCorrectToolForDrops`).
    pub fn correct_for(&self, block: BlockKind) -> bool {
        self.correct
            .binary_search_by_key(&block.id(), |b| b.id())
            .is_ok()
    }
}

/// A food (the `food` and `consumable` components): nutrition, saturation, whether it can be
/// eaten full, and the ticks eating takes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Food {
    pub item: ItemKind,
    pub nutrition: u8,
    pub saturation: f32,
    pub always: bool,
    pub ticks: u16,
    /// The item left in its place once eaten (`use_remainder`: a honey bottle's glass bottle).
    pub remainder: Option<ItemKind>,
}

/// A main-hand item's `attack_damage` and `attack_speed` modifiers (the player's base is 1 and
/// 4: a stone sword hits for 5 at 1.6 swings a second).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Weapon {
    pub item: ItemKind,
    /// Attribute modifiers are doubles (a spear's speed is not a float).
    pub damage: f64,
    pub speed: f64,
}

/// An item that burns in a furnace, and for how many game ticks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fuel {
    pub item: ItemKind,
    pub ticks: u32,
}

/// An entity data serializer and the id the wire names it by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DataSerializer {
    /// The `EntityDataSerializers` constant (`BYTE`, `INT`, `ITEM_STACK`, ...).
    pub name: &'static str,
    pub id: u32,
}

/// An entity type the game gives attributes to (the living ones): its base max health and
/// spawn category.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mob {
    pub entity: EntityKind,
    pub max_health: f64,
    pub category: MobCategory,
    /// Its box: width (x and z) and height over the feet, blocks (`EntityType.getWidth`,
    /// `getHeight`: the type's default dimensions; a slime's size or a baby scales them).
    pub width: f64,
    pub height: f64,
    /// Server ticks between two move packets while it moves (`EntityType.updateInterval`,
    /// `ServerEntity.sendChanges`: `tickCount % updateInterval == 0`).
    pub update_interval: u32,
}
