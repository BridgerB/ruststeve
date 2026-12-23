//! Where the portal is cast, as a pure choice (config/cast_site.toml).
//!
//! `choose_cast_site(view, rules)` prices every option from what memory has seen: each lava pool
//! that holds a whole frame's sources, by the walk and the stairs to it, and the blind descent to
//! the lava sea, by its stairs and the search at depth. The cheapest wins. The old gate in
//! `cast_task` cut stairs down to the sea before it looked at any pool deeper than
//! `DESCENT_WALK` under the feet, however near: the bots of sprint 49131515250 spent about
//! 30,000 ticks on stairs and tunnels after the kit.
//!
//! What the bot knows (`view`), what it decides (`choose_cast_site`) and what it does (the hunt
//! and the stairs in `cast_task`) are kept apart: the choice is a value, logged as a
//! `cast-site` note.

use serde::Deserialize;
use world::World;

use crate::cast;
use crate::path::Cell;

/// The rules, compiled in (an edit needs a rebuild).
pub const CAST_SITE_TOML: &str = include_str!("../../../config/cast_site.toml");

/// config/cast_site.toml: each number with its source there.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct CastSiteRules {
    pub enabled: bool,
    pub frame_sources: usize,
    pub walk_ticks_per_block: f64,
    pub rise_ticks_per_block: f64,
    pub stair_ticks_per_block: f64,
    pub sea_feet: i32,
    pub search_ticks: u64,
    #[serde(default)]
    pub unseen_sources: usize,
    /// Failed casts beside one lava before it is given up whole (0: the first gives it up).
    #[serde(default)]
    pub cast_retries: usize,
    /// Blocks round a failed cast's origin no frame is chosen in while its lava is kept.
    #[serde(default)]
    pub cast_retry_radius: f64,
}

impl CastSiteRules {
    pub fn parse(text: &str) -> Result<Self, String> {
        toml::from_str(text).map_err(|e| format!("config/cast_site.toml: {e}"))
    }

    /// The compiled-in rules.
    pub fn compiled() -> Result<Self, String> {
        Self::parse(CAST_SITE_TOML)
    }
}

/// A lava source memory saw exposed, and the sources seen in its pool (`cast::POOL_RADIUS`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LavaSeen {
    pub at: Cell,
    pub pool: usize,
}

/// What the choice sees: the feet and the lava sources seen past the site choice's own radius
/// and not given up.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CastView {
    pub feet: Cell,
    pub lava: Vec<LavaSeen>,
}

/// The option chosen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CastSite {
    /// Head for this seen source, its pool big enough for a frame.
    Seen { at: Cell, pool: usize },
    /// Down by the own stairs to the lava sea, and search there.
    Descend,
}

/// The choice and its estimate, with the descent's for the note.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CastChoice {
    pub site: CastSite,
    pub ticks: u64,
    pub descent_ticks: u64,
}

impl CastChoice {
    /// The ledger line: `cast-site <kind> <ticks>`.
    pub fn text(&self) -> String {
        match self.site {
            CastSite::Seen { at, pool } => format!(
                "cast-site seen {} (lava {at:?}, pool {pool}, descent {})",
                self.ticks, self.descent_ticks
            ),
            CastSite::Descend => format!("cast-site descend {}", self.ticks),
        }
    }
}

/// Whether a pool with `seen` sources seen, taken to hold `unseen` more, is short of the
/// `left` frame cells still to cast (`cast::spent`, with `unseen` 0).
pub fn pool_short(seen: usize, left: usize, unseen: usize) -> bool {
    seen.saturating_add(unseen) < left
}

/// Ticks of the blind descent from `feet`: its stairs to the sea, then the search.
pub fn descent_ticks(feet: Cell, r: &CastSiteRules) -> u64 {
    let blocks = f64::from((feet.1 - r.sea_feet).max(0));
    to_ticks(blocks * r.stair_ticks_per_block).saturating_add(r.search_ticks)
}

/// Ticks to reach seen lava at `at` from `feet`: the walk on the plane, the stairs down to its
/// height or the walk up.
pub fn seen_ticks(feet: Cell, at: Cell, r: &CastSiteRules) -> u64 {
    let plane = f64::from((at.0 - feet.0).pow(2) + (at.2 - feet.2).pow(2)).sqrt();
    let dy = at.1 - feet.1;
    let vertical = if dy < 0 {
        f64::from(-dy) * r.stair_ticks_per_block
    } else {
        f64::from(dy) * r.rise_ticks_per_block
    };
    to_ticks(plane * r.walk_ticks_per_block + vertical)
}

fn to_ticks(t: f64) -> u64 {
    if t.is_finite() && t > 0.0 {
        // Saturates at u64::MAX; a fraction rounds up.
        t.ceil() as u64
    } else {
        0
    }
}

/// The cheapest option: a seen pool of at least `frame_sources`, or the descent. A tie goes to
/// the seen lava (it is seen; the descent's search is a guess), then to the lower cell.
pub fn choose_cast_site(view: &CastView, r: &CastSiteRules) -> CastChoice {
    let descent = descent_ticks(view.feet, r);
    let best = view
        .lava
        .iter()
        .filter(|l| l.pool >= r.frame_sources)
        .map(|l| (seen_ticks(view.feet, l.at, r), *l))
        .min_by(|a, b| a.0.cmp(&b.0).then(a.1.at.cmp(&b.1.at)));
    match best {
        Some((ticks, l)) if ticks <= descent => CastChoice {
            site: CastSite::Seen {
                at: l.at,
                pool: l.pool,
            },
            ticks,
            descent_ticks: descent,
        },
        Some(_) | None => CastChoice {
            site: CastSite::Descend,
            ticks: descent,
            descent_ticks: descent,
        },
    }
}

/// The view from memory: the feet, and every lava source seen exposed within `cast::FAR_RADIUS`
/// and past `cast::LAVA_RADIUS` (nearer lava has been through the site choice: wall 15), not
/// within `cast::GIVE_UP_RADIUS` of a given-up site, with its pool's count.
pub fn view(w: &World, given_up: &[Cell]) -> Option<CastView> {
    let body = w.body?;
    let feet = crate::path::feet_cell(body.pos);
    let all = cast::lava_within(w, cast::FAR_RADIUS);
    let lava = all
        .iter()
        .filter(|c| dist(feet, **c) > cast::LAVA_RADIUS)
        .filter(|c| {
            !given_up
                .iter()
                .any(|g| dist(*g, **c) <= cast::GIVE_UP_RADIUS)
        })
        .map(|c| LavaSeen {
            at: *c,
            pool: all
                .iter()
                .filter(|o| dist(**o, *c) <= cast::POOL_RADIUS)
                .count(),
        })
        .collect();
    Some(CastView { feet, lava })
}

fn dist(a: Cell, b: Cell) -> f64 {
    f64::from((a.0 - b.0).pow(2) + (a.1 - b.1).pow(2) + (a.2 - b.2).pow(2)).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules() -> CastSiteRules {
        CastSiteRules::compiled().unwrap()
    }

    fn pool(at: Cell, pool: usize) -> LavaSeen {
        LavaSeen { at, pool }
    }

    #[test]
    fn compiled_rules_parse_and_are_on() {
        let r = rules();
        assert!(r.enabled);
        assert_eq!(r.frame_sources, crate::build::FRAME_CELLS.len());
        assert_eq!(r.sea_feet, crate::SEA_FEET);
    }

    #[test]
    fn a_pool_seen_short_passes_with_its_unseen_depth() {
        let r = rules();
        assert!(pool_short(3, 10, 0));
        assert!(!pool_short(10, 10, 0));
        assert!(!pool_short(3, 10, 7));
        assert!(pool_short(2, 10, 7));
        assert!(!pool_short(3, 10, r.unseen_sources) || r.unseen_sources < 7);
    }

    #[test]
    fn nothing_seen_descends() {
        let r = rules();
        let c = choose_cast_site(
            &CastView {
                feet: (0, 64, 0),
                lava: vec![],
            },
            &r,
        );
        assert_eq!(c.site, CastSite::Descend);
        assert_eq!(c.ticks, descent_ticks((0, 64, 0), &r));
        assert!(c.text().starts_with("cast-site descend "));
    }

    #[test]
    fn near_surface_pool_beats_the_descent() {
        let r = rules();
        let c = choose_cast_site(
            &CastView {
                feet: (0, 64, 0),
                lava: vec![pool((50, 63, 10), 14)],
            },
            &r,
        );
        assert_eq!(
            c.site,
            CastSite::Seen {
                at: (50, 63, 10),
                pool: 14
            }
        );
        assert!(c.ticks < c.descent_ticks);
        assert!(c.text().starts_with("cast-site seen "));
    }

    #[test]
    fn deep_seen_pool_beats_the_descent_the_old_gate_took() {
        // 30 under the feet: the old gate (DESCENT_WALK 8) cut stairs to the sea first.
        let r = rules();
        let c = choose_cast_site(
            &CastView {
                feet: (0, 64, 0),
                lava: vec![pool((40, 34, -30), 12)],
            },
            &r,
        );
        assert!(matches!(c.site, CastSite::Seen { .. }));
    }

    #[test]
    fn far_seen_pool_wins_only_when_its_walk_is_cheaper() {
        // A short search at depth: 14 blocks over the sea the descent costs 840 + 100.
        let r = CastSiteRules {
            search_ticks: 100,
            ..rules()
        };
        let feet = (0, -40, 0);
        // 150 off on the plane is 1,050 ticks of walk: dearer, so down.
        let far = pool((150, -40, 0), 20);
        let c = choose_cast_site(
            &CastView {
                feet,
                lava: vec![far],
            },
            &r,
        );
        assert_eq!(c.site, CastSite::Descend);
        // 60 off is 420: cheaper.
        let near = pool((60, -40, 0), 20);
        let c = choose_cast_site(
            &CastView {
                feet,
                lava: vec![far, near],
            },
            &r,
        );
        assert_eq!(
            c.site,
            CastSite::Seen {
                at: near.at,
                pool: 20
            }
        );
    }

    #[test]
    fn a_walk_dearer_than_the_descent_descends() {
        let r = CastSiteRules {
            search_ticks: 0,
            ..rules()
        };
        // At the sea with nothing to search: any walk is dearer.
        let c = choose_cast_site(
            &CastView {
                feet: (0, r.sea_feet, 0),
                lava: vec![pool((100, r.sea_feet, 0), 20)],
            },
            &r,
        );
        assert_eq!(c.site, CastSite::Descend);
        assert_eq!(c.ticks, 0);
    }

    #[test]
    fn a_pool_too_small_for_a_frame_is_not_an_option() {
        let r = rules();
        let c = choose_cast_site(
            &CastView {
                feet: (0, 64, 0),
                lava: vec![pool((50, 63, 0), r.frame_sources - 1)],
            },
            &r,
        );
        assert_eq!(c.site, CastSite::Descend);
    }

    #[test]
    fn the_cheapest_of_several_pools_wins() {
        let r = rules();
        let c = choose_cast_site(
            &CastView {
                feet: (0, 64, 0),
                lava: vec![
                    pool((100, 60, 0), 10),
                    pool((60, 20, 0), 10),
                    pool((70, 64, 0), 10),
                ],
            },
            &r,
        );
        assert_eq!(
            c.site,
            CastSite::Seen {
                at: (70, 64, 0),
                pool: 10
            }
        );
    }

    #[test]
    fn lava_over_the_feet_costs_its_rise() {
        let r = rules();
        let up = seen_ticks((0, 0, 0), (0, 10, 0), &r);
        let down = seen_ticks((0, 0, 0), (0, -10, 0), &r);
        assert_eq!(up, (10.0 * r.rise_ticks_per_block).ceil() as u64);
        assert_eq!(down, (10.0 * r.stair_ticks_per_block).ceil() as u64);
    }
}
