//! The Nether-arrival shield waits until the bot is clear of its portal (config/shield.toml
//! [arrival]). The shield row ran where the bot arrives, and by a nether portal no table or
//! furnace is placed (`place::by_portal`): the 9 AM sprint 50340631747 (Dec 18) made 0 shields
//! in 22 attempts, 14 of them ended on a place that failed `NoRoom`. A walk off the portal found
//! no cell in a closed arrival (practice race 50402732033), so the row waits instead: the leg
//! goes on (its walk or tunnel leaves the portal) and the row begins once no portal block is
//! near. A pure step; the planner (`Plan::shield_waits_portal`) notes the first wait.

use data::BlockKind;
use serde::Deserialize;
use world::World;

/// The rules, compiled in (an edit needs a rebuild).
pub const SHIELD_TOML: &str = include_str!("../../../config/shield.toml");

/// config/shield.toml [arrival]: each number with its source there.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct ArrivalRules {
    /// Cells from the feet (a cube) within which a nether portal block holds the row; 0 is off.
    pub portal_clear: i32,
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
        Self::parse(SHIELD_TOML).unwrap_or(Self { portal_clear: 0 })
    }
}

/// Whether the row waits: a row to make, not yet begun, and a portal block near.
pub fn waits(row: bool, begun: bool, portal_near: bool, r: &ArrivalRules) -> bool {
    r.portal_clear > 0 && row && !begun && portal_near
}

/// The nearest nether portal block within `reach` cells of `feet` on every axis, if any.
pub fn portal_near(w: &World, feet: (i32, i32, i32), reach: i32) -> Option<(i32, i32, i32)> {
    let mut best: Option<(i32, (i32, i32, i32))> = None;
    for dx in -reach..=reach {
        for dy in -reach..=reach {
            for dz in -reach..=reach {
                let c = (feet.0 + dx, feet.1 + dy, feet.2 + dz);
                let portal = w.block_at(world::BlockPos::new(c.0, c.1, c.2))
                    == Some(BlockKind::NetherPortal);
                let d = dx * dx + dy * dy + dz * dz;
                if portal && best.is_none_or(|(b, bc)| (d, c) < (b, bc)) {
                    best = Some((d, c));
                }
            }
        }
    }
    best.map(|(_, c)| c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_compiled_rules_parse_and_ship_off() {
        let r = ArrivalRules::parse(SHIELD_TOML).unwrap();
        assert_eq!(r.portal_clear, 0);
        assert!(!waits(true, false, true, &r));
    }

    #[test]
    fn a_row_not_yet_begun_waits_while_a_portal_is_near() {
        let r = ArrivalRules { portal_clear: 4 };
        assert!(waits(true, false, true, &r));
        assert!(!waits(true, false, false, &r), "clear of the portal");
        assert!(!waits(true, true, true, &r), "a row begun goes on");
        assert!(!waits(false, false, true, &r), "nothing to make");
    }
}
