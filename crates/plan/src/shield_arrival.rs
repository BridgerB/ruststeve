//! The Nether-arrival shield steps off its portal first (config/shield.toml [arrival]). The
//! shield row runs where the bot arrives, and by a nether portal no table or furnace is placed
//! (`place::by_portal`): the 9 AM sprint 50340631747 (Dec 18) made 0 shields in 22 attempts, 14
//! of them ended on a place that failed `NoRoom`. The barter leg met the same wall and walks off
//! the portal (`barter::off_portal`); this is that walk for the shield, as a pure step.

use serde::Deserialize;

/// The rules, compiled in (an edit needs a rebuild).
pub const SHIELD_TOML: &str = include_str!("../../../config/shield.toml");

/// config/shield.toml [arrival]: each number with its source there.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct ArrivalRules {
    /// Walks off the portal before the shield's first place; 0 is off.
    pub off_portal_walks: u32,
}

#[derive(Deserialize)]
struct File {
    arrival: ArrivalRules,
}

impl ArrivalRules {
    /// Parses config/shield.toml's text.
    pub fn parse(text: &str) -> Result<Self, String> {
        toml::from_str::<File>(text)
            .map(|f| f.arrival)
            .map_err(|e| e.to_string())
    }

    /// The compiled-in rules; a file that does not parse is off.
    pub fn compiled() -> Self {
        Self::parse(SHIELD_TOML).unwrap_or(Self {
            off_portal_walks: 0,
        })
    }
}

/// Whether the shield row first walks off the portal: a row to make, the feet by a portal, and
/// walks left.
pub fn step_off(row: bool, by_portal: bool, walked: u32, r: &ArrivalRules) -> bool {
    row && by_portal && walked < r.off_portal_walks
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_compiled_rules_parse_and_ship_off() {
        let r = ArrivalRules::parse(SHIELD_TOML).unwrap();
        assert_eq!(r.off_portal_walks, 0);
        assert!(!step_off(true, true, 0, &r));
    }

    #[test]
    fn by_the_portal_with_a_row_the_bot_steps_off_until_its_walks_are_spent() {
        let r = ArrivalRules {
            off_portal_walks: 3,
        };
        assert!(step_off(true, true, 0, &r));
        assert!(step_off(true, true, 2, &r));
        assert!(!step_off(true, true, 3, &r));
        assert!(!step_off(true, false, 0, &r));
        assert!(!step_off(false, true, 0, &r));
    }
}
