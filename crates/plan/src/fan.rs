//! fx-gear (docs/problems/gear-smelt.md): one batch over several furnaces at hand. A furnace
//! cooks an item in 200 ticks, one at a time; a bot gearing up smelts 22 raw iron, and before the
//! fan it stood at one furnace for every one of them: 4,400 to 5,500 ticks of the stone pickaxe
//! to gear leg's median 27,420 in wide race 47722087854, while most bots held 4 to 64 furnaces
//! pressed from junk stone and 4 to 7 coal. The planner's smelt step (`make::Act::Smelt`) now
//! places up to `FAN_MAX - 1` more furnaces from the pack beside the one at hand and splits the
//! batch into shares of `FAN_MIN_SHARE` or more, when the fuel held loads every share without a
//! refuel. Every fan, place and part is a ledger note ("fan: ...").

use data::{BlockKind, ItemKind};
use world::World;

use crate::path::Cell;
use crate::smelt;
use crate::{TABLE_AT_HAND, Task, craft};

/// The fan's place attempts for the smelt in hand, and the counts the ledger and results read.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct FanState {
    /// Furnaces the fan tried to place for the smelt in hand; reset when a smelt begins.
    pub places: u32,
    /// Batches still in furnaces after a fan was cut, collected after `Plan::batch`.
    pub left: Vec<(Cell, ItemKind, i32)>,
    /// Fans begun, and furnaces they loaded in all.
    pub fans: u64,
    pub parts: u64,
}

/// From the eye to a block's centre.
fn eye_distance(feet: [f64; 3], c: Cell) -> f64 {
    let eye = [feet[0], feet[1] + physics::EYE_HEIGHT, feet[2]];
    let t = [
        f64::from(c.0) + 0.5,
        f64::from(c.1) + 0.5,
        f64::from(c.2) + 0.5,
    ];
    (0..3).map(|i| (eye[i] - t[i]).powi(2)).sum::<f64>().sqrt()
}

impl crate::Plan {
    /// Every furnace remembered at hand, `first` (the planner's own pick) first, then nearest.
    fn furnaces_at_hand(&self, w: &World, first: Cell, tick: u64) -> Vec<Cell> {
        let Some(body) = w.body else {
            return Vec::new();
        };
        let Some(dim) = w.dimension.as_ref().map(|d| d.name.clone()) else {
            return Vec::new();
        };
        let (cx, cz) = (
            (body.pos[0].floor() as i32) >> 4,
            (body.pos[2].floor() as i32) >> 4,
        );
        let mut v: Vec<(i64, Cell)> = Vec::new();
        for dx in -1..=1 {
            for dz in -1..=1 {
                for s in w.memory.in_column(&dim, cx + dx, cz + dz) {
                    let refused = self
                        .refused
                        .get(&s.pos)
                        .is_some_and(|(until, _)| tick < *until);
                    if data::block_of_state(s.state) != Some(BlockKind::Furnace)
                        || refused
                        || s.pos == first
                    {
                        continue;
                    }
                    let d = eye_distance(body.pos, s.pos);
                    if d <= TABLE_AT_HAND {
                        v.push(((d * 1000.0) as i64, s.pos));
                    }
                }
            }
        }
        v.sort();
        std::iter::once(first)
            .chain(v.into_iter().map(|(_, c)| c))
            .collect()
    }

    /// The fan for a smelt of `count` at `f`, or `None` for a smelt in one furnace: a place of
    /// one more furnace first when the pack holds one and fewer are at hand than the batch is
    /// worth.
    pub(crate) fn fan_smelt(
        &mut self,
        w: &World,
        f: Cell,
        r: &data::types::Smelt,
        count: i32,
        goal: &str,
        tick: u64,
    ) -> Option<Task> {
        let places = std::mem::take(&mut self.fan.places);
        let width = smelt::fan_width(count);
        if width < 2
            || w.body
                .is_none_or(|b| eye_distance(b.pos, f) > TABLE_AT_HAND)
        {
            return None;
        }
        let fuels: Vec<(ItemKind, u32, i32)> = smelt::fuels_held(w)
            .into_iter()
            .map(|(k, t)| {
                let spare = if k == ItemKind::Stick {
                    crate::make::STICK_RESERVE
                } else {
                    0
                };
                (k, t, craft::count(w, k) - spare)
            })
            .collect();
        // The widest fan the fuel loads with no refuel.
        let width = (2..=width)
            .rev()
            .find(|k| smelt::fuel_covers(&fuels, &smelt::shares(count, *k), r.ticks))?;
        let at_hand = self.furnaces_at_hand(w, f, tick);
        let short = usize::try_from(width)
            .unwrap_or(0)
            .saturating_sub(at_hand.len());
        if short > 0
            && craft::count(w, ItemKind::Furnace) > 0
            && places < u32::try_from(width - 1).unwrap_or(0)
            && let Some(p) = crate::place::Place::new(BlockKind::Furnace, tick)
        {
            self.fan.places = places + 1;
            self.note(
                tick,
                format!(
                    "fan: place a furnace ({} at hand, {width} wanted)",
                    at_hand.len()
                ),
                format!("smelt {count} for {} toward {goal}", r.id),
            );
            return Some(Task::Place(p));
        }
        let k = width.min(i32::try_from(at_hand.len()).unwrap_or(1));
        if k < 2 {
            return None;
        }
        let shares = smelt::shares(count, k);
        let furnaces: Vec<Cell> = at_hand.into_iter().take(shares.len()).collect();
        let sm = smelt::Smelt::fanned(w, &furnaces, r, &shares, tick)?;
        self.fan.fans += 1;
        self.fan.parts += u64::try_from(shares.len()).unwrap_or(0);
        self.note(
            tick,
            format!("fan: smelt {count} for {} in {k} furnaces {shares:?}", r.id),
            format!(
                "toward {goal}: the wait {} ticks, not {}; at {furnaces:?}; fan {} in the run",
                i64::from(r.ticks) * i64::from(shares[0]),
                i64::from(r.ticks) * i64::from(count),
                self.fan.fans
            ),
        );
        Some(Task::Smelt(Box::new(sm)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shares_are_even_and_whole() {
        assert_eq!(smelt::shares(8, 3), vec![3, 3, 2]);
        assert_eq!(smelt::shares(12, 3), vec![4, 4, 4]);
        assert_eq!(smelt::shares(7, 2), vec![4, 3]);
        assert_eq!(smelt::fan_width(5), 1);
        assert_eq!(smelt::fan_width(6), 2);
        assert_eq!(smelt::fan_width(22), 3);
    }

    #[test]
    fn fuel_covers_each_share_without_a_refuel() {
        // A coal burns 1,600 ticks: eight items.
        let coal = |n| vec![(ItemKind::Coal, 1600, n)];
        assert!(smelt::fuel_covers(&coal(3), &[3, 3, 2], 200));
        assert!(!smelt::fuel_covers(&coal(2), &[3, 3, 2], 200));
        // A plank burns 300: two for a share of three, then the coal runs out into planks.
        let mixed = vec![(ItemKind::Coal, 1600, 1), (ItemKind::OakPlanks, 300, 4)];
        assert!(smelt::fuel_covers(&mixed, &[3, 3, 2], 200));
        assert!(!smelt::fuel_covers(&mixed, &[4, 4, 4], 200));
    }
}
