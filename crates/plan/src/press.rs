//! The stone press's bound (overworld-leg wall 12): junk stone over the keep is pressed eight
//! to one into furnaces, up to `PressRules::stacks` stacks of them (config/press.toml). A pure
//! rule over the counts held; the planner's press (`press_recipe` in lib.rs) asks it.

use serde::Deserialize;

/// config/press.toml, compiled in.
pub const PRESS_TOML: &str = include_str!("../../../config/press.toml");

/// Stacks the press filled before config/press.toml: the old `PRESS_STACKS`, used if the file
/// does not parse.
pub const OLD_STACKS: i32 = 4;

/// A furnace stack's size.
pub const STACK: i32 = 64;

/// Stone over the keep at which a new stack of furnaces (a slot) is begun: a stack of stone, a
/// slot emptied for the one filled (wall 12).
pub const NEW_STACK_AT: i32 = 64;

/// config/press.toml: each number with its source there.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct PressRules {
    pub stacks: i32,
}

impl PressRules {
    /// The rules from config/press.toml's text.
    pub fn parse(text: &str) -> Result<Self, String> {
        toml::from_str(text).map_err(|e| format!("config/press.toml: {e}"))
    }

    /// The compiled-in rules.
    pub fn compiled() -> Result<Self, String> {
        Self::parse(PRESS_TOML)
    }

    /// The compiled-in bound, or the old one when the file does not parse.
    #[must_use]
    pub fn compiled_stacks() -> i32 {
        Self::compiled().map_or(OLD_STACKS, |r| r.stacks)
    }
}

/// Whether eight of the `over` stone held over the keep are pressed into one more furnace with
/// `furnaces` held: eight at least over the keep, under `stacks` stacks of furnaces, and a new
/// stack (a slot) begun only for `NEW_STACK_AT` stone over, which empties a slot of its own.
#[must_use]
pub fn press_ok(over: i32, furnaces: i32, stacks: i32) -> bool {
    let room = furnaces < STACK || furnaces % STACK != 0 || over >= NEW_STACK_AT;
    over >= 8 && furnaces < stacks.saturating_mul(STACK) && room
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compiled_rules_parse_to_one_stack() {
        assert_eq!(PressRules::compiled(), Ok(PressRules { stacks: 1 }));
        assert_eq!(PressRules::compiled_stacks(), 1);
    }

    #[test]
    fn the_press_stops_at_one_stack_of_furnaces() {
        // Sprint 50241337631's runaway: 153 furnaces held and more stone over the keep.
        assert!(!press_ok(200, 153, 1));
        assert!(!press_ok(200, 64, 1));
        assert!(press_ok(200, 63, 1));
        // The old bound pressed on to four stacks.
        assert!(press_ok(200, 153, OLD_STACKS));
        assert!(!press_ok(200, 256, OLD_STACKS));
    }

    #[test]
    fn eight_over_the_keep_and_a_new_stack_only_for_a_stack_of_stone() {
        assert!(!press_ok(7, 0, 1));
        assert!(press_ok(8, 0, 1));
        assert!(press_ok(8, 10, 1));
        // A second stack begun only for 64 stone over (OLD_STACKS lets one begin at all).
        assert!(!press_ok(63, 64, OLD_STACKS));
        assert!(press_ok(64, 64, OLD_STACKS));
        // Nothing is pressed with the bound at 0.
        assert!(!press_ok(500, 0, 0));
    }
}
