//! 72b, ladders made ahead of need (docs/problems/climb.md): the walker lays held ladders up a
//! wall (`path::MoveKind::Ladder`), so a bot with a table at hand and the wood in its pack makes
//! a few, as the spare pickaxes are made: where it stands, from what it holds, never a trip for
//! wood. The `ladders` row of config/goals.toml says how many.

use data::ItemKind;
use world::World;

use crate::craft;
use crate::path;

/// Sticks one ladder craft takes (the `ladder` recipe: 7 sticks make 3, crates/data/src/
/// generated/recipes.rs).
pub const STICKS_PER_CRAFT: i32 = 7;
/// Sticks kept back from the ladders: two stone pickaxes' worth (2 each) and a torch's.
pub const STICKS_KEPT: i32 = 5;
/// Ticks before the row is asked again once it could not be made.
pub const RETRY_TICKS: u64 = 2400;

/// Sticks the pack makes without a gather: sticks held, two a plank, eight a log.
pub fn sticks_makeable(w: &World) -> i32 {
    let planks: i32 = w
        .inventory
        .slots
        .values()
        .filter(|(k, _)| k.name().is_some_and(|n| n.ends_with("_planks")))
        .map(|(_, n)| *n)
        .sum();
    let logs: i32 = w
        .inventory
        .slots
        .values()
        .filter(|(k, _)| {
            k.name()
                .is_some_and(|n| n.ends_with("_log") || n.ends_with("_stem"))
        })
        .map(|(_, n)| *n)
        .sum();
    craft::count(w, ItemKind::Stick) + 2 * planks + 8 * logs
}

/// Whether ladders are due: climbing on, under `path::LADDER_MIN` held, a table at hand, and the
/// pack's wood makes a craft's sticks over the kept ones.
pub fn due(w: &World, table_near: bool) -> bool {
    path::CLIMB_ON
        && table_near
        && craft::count(w, ItemKind::Ladder) < path::LADDER_MIN
        && sticks_makeable(w) >= STICKS_PER_CRAFT + STICKS_KEPT
}
