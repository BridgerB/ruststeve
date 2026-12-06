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
/// Sticks kept back from the ladders: six stone pickaxes' worth (2 each), a run's pickaxes
/// (fx-stall, docs/problems/pickaxe-reserve.md): race 47626280828's 112 bots made 555 stone
/// pickaxes, about five a bot, and 27 of its 31 long spans with no pickaxe held began after 14
/// to 44 sticks had gone into ladders, with 0 or 1 left. It was 5, and only the row's first
/// craft asked it.
pub const STICKS_KEPT: i32 = 12;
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

/// Whether the pack's wood makes a ladder craft's sticks over the kept ones. Asked before every
/// craft of the row, not only its first: the row makes six (two crafts, 14 sticks), so a gate
/// on its start alone let it take the kept sticks too.
pub fn craft_fits(w: &World) -> bool {
    sticks_makeable(w) >= STICKS_PER_CRAFT + STICKS_KEPT
}

/// Whether ladders are due: climbing on, under `path::LADDER_MIN` held, a table at hand, and the
/// pack's wood makes a craft's sticks over the kept ones.
pub fn due(w: &World, table_near: bool) -> bool {
    path::CLIMB_ON
        && table_near
        && craft::count(w, ItemKind::Ladder) < path::LADDER_MIN
        && craft_fits(w)
}
