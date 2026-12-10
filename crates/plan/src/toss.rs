//! A junk drop thrown clear of the feet (ready-leg.md wall 4, issue #207): the drop's click
//! held one tick while the body looks level along the most open of the four headings, then
//! sent, so the stack lands two or more blocks out, past the pick-up reach (the body's box
//! grown a block each way). A tick's look goes out with its move, after its acts (`give`), so
//! a click sent with its look would be thrown along the old one.
//!
//! Race 47819125662: three bots at the gear stage with 0 free slots crafted at a table facing
//! a wall; each stack dropped while looking at it fell at the feet and was picked up again 40
//! to 80 ticks later (andesite 64 -> 0 -> 64 in 80 ticks), the kind was held back, the pack
//! stayed full, and every craft failed `Missing` or `StaleWindow` to "stuck" at the cap.

use crate::dragon::cell_of;
use world::{Act, World};

/// Open cells, feet and head both, along a heading that throw a stack clear: a level throw
/// from the eye flies about 2.7 blocks and slides on (0.3 a tick, air drag 0.98, gravity
/// 0.04, from 1.32 above the feet), and the pick-up reach is 1.3 from the body's centre, so
/// two open cells land it out of reach even against a wall at the third.
pub const TOSS_OPEN: i32 = 2;
/// Cells looked along each heading: past three the throw has landed.
pub const TOSS_LOOK: i32 = 4;

/// The four headings in their fixed order of preference on a tie (dx, dz).
const HEADINGS: [(i32, i32); 4] = [(0, 1), (-1, 0), (0, -1), (1, 0)];

/// A drop's click held for the look (one tick).
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Held {
    pub act: Act,
    /// The kind the click drops when it was chosen (the slot's or the cursor's): the click goes
    /// only if it still drops that.
    pub kind: Option<data::ItemKind>,
    pub yaw: f64,
    pub heading: (i32, i32),
    pub open: i32,
    pub at: u64,
}

/// Whether `act` drops a stack out of the pack: a slot's ctrl+Q or the cursor clicked outside.
pub fn is_drop(act: &Act) -> bool {
    matches!(
        act,
        Act::Click { mode: 4, .. }
            | Act::Click {
                slot: crate::OUTSIDE,
                mode: 0,
                ..
            }
    )
}

/// The kind `act` would drop now: the slot's stack for a ctrl+Q, the cursor's for a click
/// outside.
pub fn dropped_kind(w: &World, act: &Act) -> Option<data::ItemKind> {
    match act {
        Act::Click { slot, .. } if *slot == crate::OUTSIDE => w.inventory.carried.map(|(k, _)| k),
        Act::Click { slot, .. } => w.inventory.slots.get(slot).map(|(k, _)| *k),
        _ => None,
    }
}

/// Open cells (feet and head both free of collision) from the feet along `(dx, dz)`, up to
/// `TOSS_LOOK`; unknown cells count as shut (`World::solid`).
pub fn open_along(w: &World, feet: [i32; 3], (dx, dz): (i32, i32)) -> i32 {
    (1..=TOSS_LOOK)
        .take_while(|s| {
            let (x, z) = (feet[0] + dx * s, feet[2] + dz * s);
            w.solid(x, feet[1], z).is_none() && w.solid(x, feet[1] + 1, z).is_none()
        })
        .count() as i32
}

/// The most open heading from `pos` with its open cells, if one has `TOSS_OPEN` or more; the
/// first of `HEADINGS` on a tie.
pub fn clear_heading(w: &World, pos: [f64; 3]) -> Option<((i32, i32), i32)> {
    let feet = cell_of(pos);
    HEADINGS
        .iter()
        .map(|h| (*h, open_along(w, feet, *h)))
        .fold(None, |best: Option<((i32, i32), i32)>, (h, n)| match best {
            Some((_, b)) if b >= n => best,
            _ => Some((h, n)),
        })
        .filter(|(_, n)| *n >= TOSS_OPEN)
}

/// Notchian yaw (south 0, west +90) along a heading.
pub fn yaw_of((dx, dz): (i32, i32)) -> f64 {
    f64::from(-dx).atan2(f64::from(dz)).to_degrees()
}

impl crate::Plan {
    /// The tick's drop clicks held for a look along `clear_heading`, sent the next tick under
    /// that look; the body still both ticks so the walk does not veer. With no heading open
    /// `TOSS_OPEN` cells the drop goes as it was (at the feet), noted. Every throw is noted.
    pub(crate) fn toss_gate(&mut self, w: &World, c: physics::Controls) -> physics::Controls {
        let tick = w.session.server_ticks;
        if let Some(h) = self.toss.take() {
            let still = w.window.is_none() && dropped_kind(w, &h.act) == h.kind;
            if still {
                self.acts.insert(0, h.act);
                self.note(
                    tick,
                    format!("junk thrown clear: {}", kind_name(h.kind)),
                    format!(
                        "looked along {:?} ({} cells open) a tick before the drop",
                        h.heading, h.open
                    ),
                );
            } else {
                self.note(
                    tick,
                    "junk throw let go".to_owned(),
                    format!(
                        "the stack moved under the look ({} wanted)",
                        kind_name(h.kind)
                    ),
                );
            }
            return looked(c, h.yaw);
        }
        if w.window.is_some() {
            return c;
        }
        let Some(i) = self.acts.iter().position(is_drop) else {
            return c;
        };
        let act = self.acts[i];
        let kind = dropped_kind(w, &act);
        let Some(pos) = w.player.pos else {
            return c;
        };
        let Some((heading, open)) = clear_heading(w, pos) else {
            self.note(
                tick,
                format!("junk dropped at the feet: {}", kind_name(kind)),
                format!("no heading has {TOSS_OPEN} open cells to throw along"),
            );
            return c;
        };
        self.acts.remove(i);
        let yaw = yaw_of(heading);
        self.toss = Some(Held {
            act,
            kind,
            yaw,
            heading,
            open,
            at: tick,
        });
        looked(c, yaw)
    }
}

fn kind_name(k: Option<data::ItemKind>) -> String {
    k.map_or_else(|| "nothing".to_owned(), |k| format!("{k:?}"))
}

/// `c` looking level along `yaw`, the body still.
fn looked(c: physics::Controls, yaw: f64) -> physics::Controls {
    physics::Controls {
        forward: false,
        back: false,
        left: false,
        right: false,
        sprint: false,
        yaw,
        pitch: Some(0.0),
        ..c
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use data::{BlockKind, ItemKind};
    use protocol::S2c;
    use protocol::chunk::{Column, Paletted, Section};
    use std::sync::Arc;
    use world::Event;

    fn state(k: BlockKind) -> u32 {
        k.info().map(|i| i.default_state).unwrap_or(0)
    }

    fn set(w: &mut World, x: i32, y: i32, z: i32, k: BlockKind) {
        w.step(&Event::Packet(S2c::BlockUpdate {
            pos: (x, y, z),
            state: state(k),
        }));
    }

    /// Stone to y 63 over chunks -1..=1; a one-wide tunnel east at y 64..=65 from (0, 64, 0) to
    /// (4, 64, 0), the feet at its west end, a crafting table to the south (the shape of race
    /// 47819125662 lane 0's crafts: the table faced, the stack dropped at the feet).
    fn tunnel() -> World {
        let section = |k: BlockKind| Section {
            block_count: if k == BlockKind::Air { 0 } else { 4096 },
            fluid_count: 0,
            blocks: Paletted::Single(state(k)),
            biomes: Paletted::Single(0),
        };
        let col = Arc::new(Column {
            min_y: 0,
            sections: std::iter::repeat_n(section(BlockKind::Stone), 5)
                .chain(std::iter::repeat_n(section(BlockKind::Air), 11))
                .collect(),
        });
        let mut w = World::new();
        w.step(&Event::Packet(S2c::Login {
            entity_id: 1,
            view_distance: 8,
            simulation_distance: 3,
            dimension_type: 0,
            dimension: "minecraft:overworld".to_owned(),
            game_type: 0,
        }));
        for x in -1..=1 {
            for z in -1..=1 {
                w.step(&Event::Packet(S2c::LevelChunkWithLight {
                    x,
                    z,
                    column: Arc::clone(&col),
                }));
            }
        }
        for x in 0..=4 {
            for y in 64..=65 {
                set(&mut w, x, y, 0, BlockKind::Air);
            }
        }
        set(&mut w, 0, 64, 1, BlockKind::CraftingTable);
        w.player.pos = Some([0.5, 64.0, 0.5]);
        w
    }

    #[test]
    fn the_throw_goes_along_the_tunnel_not_at_the_wall() {
        let mut w = tunnel();
        assert_eq!(clear_heading(&w, [0.5, 64.0, 0.5]), Some(((1, 0), 4)));
        assert_eq!(yaw_of((1, 0)).round(), -90.0);
        assert_eq!(yaw_of((0, 1)).round(), 0.0);
        // One open cell only: no heading throws clear.
        for x in 2..=4 {
            for y in 64..=65 {
                set(&mut w, x, y, 0, BlockKind::Stone);
            }
        }
        assert_eq!(clear_heading(&w, [0.5, 64.0, 0.5]), None);
    }

    /// The drop's click waits one tick under a level look east, then goes with the same look,
    /// noted; with the tunnel shut it goes at once, noted as dropped at the feet.
    #[test]
    fn a_drop_waits_a_tick_for_its_look() {
        let mut w = tunnel();
        w.inventory.slots.insert(20, (ItemKind::Andesite, 64));
        let drop = Act::Click {
            slot: 20,
            button: 1,
            mode: 4,
        };
        let mut p = crate::Plan::new(crate::Aim::Race);
        p.acts.push(drop);
        let walk = physics::Controls {
            forward: true,
            yaw: 0.0,
            ..physics::Controls::default()
        };
        let c = p.toss_gate(&w, walk);
        assert!(p.acts.is_empty(), "{:?}", p.acts);
        assert_eq!(
            (c.yaw.round(), c.pitch, c.forward),
            (-90.0, Some(0.0), false)
        );
        let c = p.toss_gate(&w, walk);
        assert_eq!(p.acts, vec![drop]);
        assert_eq!((c.yaw.round(), c.forward), (-90.0, false));
        assert!(
            p.events
                .iter()
                .any(|e| e.what == "junk thrown clear: Andesite")
        );
        assert!(p.toss.is_none());
        // Shut in: dropped at once, at the feet.
        for x in 2..=4 {
            set(&mut w, x, 64, 0, BlockKind::Stone);
        }
        let mut p = crate::Plan::new(crate::Aim::Race);
        p.acts.push(drop);
        let c = p.toss_gate(&w, walk);
        assert_eq!(p.acts, vec![drop]);
        assert!(c.forward);
        assert!(
            p.events
                .iter()
                .any(|e| e.what == "junk dropped at the feet: Andesite")
        );
    }

    /// #258 (race 48484809811): a full pack of junk in a shut pocket has no drop to wait for,
    /// since a drop at the feet is picked up again; with a heading open the wait stays.
    #[test]
    fn a_full_pack_in_a_shut_pocket_does_not_wait_for_a_drop() {
        let goals: crate::make::Goals =
            toml::from_str(include_str!("../../../config/goals.toml")).unwrap();
        let table = std::sync::Arc::new(crate::make::Table::new(&goals).unwrap());
        let mut w = tunnel();
        for slot in 9..=44 {
            w.inventory.slots.insert(slot, (ItemKind::Andesite, 64));
        }
        w.session.server_ticks = 1_000;
        let mut p = crate::Plan::with_table(crate::Aim::Race, std::sync::Arc::clone(&table));
        p.equip(&w, 1_000);
        assert!(p.drop_due, "the open tunnel has a drop due");
        for x in 2..=4 {
            set(&mut w, x, 64, 0, BlockKind::Stone);
        }
        let mut p = crate::Plan::with_table(crate::Aim::Race, table);
        p.equip(&w, 1_000);
        assert!(!p.drop_due);
        assert!(
            p.events
                .iter()
                .any(|e| e.what == "full pack: the junk has no room to throw, tasks go on"),
            "{:?}",
            p.events.iter().map(|e| e.what.clone()).collect::<Vec<_>>()
        );
    }

    #[test]
    fn only_drops_are_held() {
        assert!(is_drop(&Act::Click {
            slot: 12,
            button: 1,
            mode: 4
        }));
        assert!(is_drop(&Act::Click {
            slot: crate::OUTSIDE,
            button: 0,
            mode: 0
        }));
        assert!(!is_drop(&Act::Click {
            slot: 12,
            button: 0,
            mode: 0
        }));
        assert!(!is_drop(&Act::DropOne));
    }

    /// The press goes on past one stack of furnaces (docs/problems/full-pack.md wall 2): a stack
    /// begun takes any eight stone; a new stack wants a full stack of stone over the keep; four
    /// stacks at most.
    #[test]
    fn the_press_goes_past_one_stack_of_furnaces() {
        let goals: crate::make::Goals =
            toml::from_str(include_str!("../../../config/goals.toml")).unwrap();
        let t = crate::make::Table::new(&goals).unwrap();
        let keep = crate::stone_over_keep(&World::new(), &t.survival);
        let mut w = World::new();
        let held = |w: &mut World, furnaces: i32, stone: i32| {
            w.inventory.slots.clear();
            let mut slot = 9;
            for (k, mut n) in [
                (ItemKind::Furnace, furnaces),
                (ItemKind::CobbledDeepslate, stone),
            ] {
                while n > 0 {
                    w.inventory.slots.insert(slot, (k, n.min(64)));
                    n -= 64;
                    slot += 1;
                }
            }
        };
        // The old bound: 64 furnaces and 400 stone loose, no press. Now: a second stack.
        held(&mut w, 64, 400);
        assert!(crate::press_recipe(&w, &t.survival).is_some());
        // A stack begun takes eight over the keep.
        held(&mut w, 65, -keep + 8);
        assert!(crate::press_recipe(&w, &t.survival).is_some());
        // A full stack of furnaces and fewer than PRESS_AT over: no new slot spent.
        held(&mut w, 128, -keep + 40);
        assert!(crate::press_recipe(&w, &t.survival).is_none());
        // Four stacks: done.
        held(&mut w, 256, 400);
        assert!(crate::press_recipe(&w, &t.survival).is_none());
    }
}
