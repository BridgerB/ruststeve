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

/// config/shield.toml [kit]: the Nether kit's budget at the lit portal, each switch with its
/// source there. Both off is the kit as before.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct KitRules {
    /// A stone press begun in the kit's choice is not counted against the kit's tasks.
    #[serde(default)]
    pub press_free: bool,
    /// No new table is made or the placed one taken up while a shield row waits to be made.
    #[serde(default)]
    pub table_stays: bool,
    /// With a lit portal known and no walk to it, the bot tunnels back to it (`portal_back`).
    #[serde(default)]
    pub portal_back: bool,
}

#[derive(Deserialize)]
struct KitFile {
    #[serde(default)]
    kit: KitRules,
}

impl KitRules {
    /// Parses config/shield.toml's text.
    pub fn parse(text: &str) -> Result<Self, String> {
        toml::from_str::<KitFile>(text)
            .map(|f| f.kit)
            .map_err(|e| e.to_string())
    }

    /// The compiled-in rules; a file that does not parse is off.
    pub fn compiled() -> Self {
        Self::parse(SHIELD_TOML).unwrap_or_default()
    }
}

/// Whether the bot tunnels back to its lit portal: the switch on, a portal cell known, and no
/// walk to any of them. Sprint 50622495641 lane 4's rs-l04-b01 lit its portal at about
/// (-53, -54, -176) at tick 64,340, climbed to the surface for the kit's wood, held the kit at
/// 100,640 at (-87, 68, -180), and with no walk down chose nothing for 23,000 ticks, fed and
/// unhurt, to its no-progress end.
pub fn portal_back(r: &KitRules, known: bool, walked: bool) -> bool {
    r.portal_back && known && !walked
}

/// Whether a kit task is spared the count: it is a stone press (sprint 50533496081: 20 of 28
/// kits given up had 4 to 15 of their 16 tasks spent on presses, and 0 of 41 bots carried a
/// shield into the Nether).
pub fn press_free(r: &KitRules, press: bool) -> bool {
    r.press_free && press
}

/// Whether the kit's "a table held" step yields to the shield row: the kit's choice is a new
/// table, a shield row is still to make, and a placed table stands at hand. The same sprint: the
/// shield row placed the table, the kit row took it up again, five and six times over (6 kits
/// given up on it, the shield one craft away).
pub fn table_stays(
    r: &KitRules,
    kit_row: bool,
    shield_row: bool,
    new_table: bool,
    at_hand: bool,
) -> bool {
    r.table_stays && kit_row && shield_row && new_table && at_hand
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
    fn the_kit_switches_ship_on_and_gate_their_rules() {
        let shipped = KitRules::parse(SHIELD_TOML).unwrap();
        assert!(shipped.press_free && shipped.table_stays);
        // A file with no [kit] is the kit as before.
        let off = KitRules::parse("[arrival]\nportal_clear = 4\n").unwrap();
        assert_eq!(off, KitRules::default());
        assert!(!press_free(&off, true));
        // The way back to the portal ships off, and asks only with a portal known and no walk.
        assert!(!shipped.portal_back);
        assert!(!portal_back(&shipped, true, false));
        let back = KitRules::parse("[kit]\nportal_back = true\n").unwrap();
        assert!(portal_back(&back, true, false));
        assert!(!portal_back(&back, false, false));
        assert!(!portal_back(&back, true, true));
        assert!(!table_stays(&off, true, true, true, true));
        let on = KitRules::parse(
            "[arrival]\nportal_clear = 4\n[kit]\npress_free = true\ntable_stays = true\n",
        )
        .unwrap();
        // A press is spared; any other task is counted.
        assert!(press_free(&on, true));
        assert!(!press_free(&on, false));
        // The table stays only in the kit's choice, with a shield row to make, a new table
        // chosen and a placed one at hand.
        assert!(table_stays(&on, true, true, true, true));
        assert!(!table_stays(&on, false, true, true, true));
        assert!(!table_stays(&on, true, false, true, true));
        assert!(!table_stays(&on, true, true, false, true));
        assert!(!table_stays(&on, true, true, true, false));
    }

    #[test]
    fn the_compiled_rules_parse_and_ship_on() {
        let r = ArrivalRules::parse(SHIELD_TOML).unwrap();
        assert_eq!(r.portal_clear, 4);
        assert!(waits(true, false, true, &r));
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
