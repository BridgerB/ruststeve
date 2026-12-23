//! gen-xray, "exposed" means seen (brain/ruststeve/decisions/strict-no-xray.md): `plan::seen` on
//! hand-built worlds. An ore whose only open face is a sealed pocket's air is not exposed and is
//! refused by `exposed_near_seen`; opened to the bot's tunnel it is; a sealed pocket's air is not
//! seen by `cast::seen`; a face round a corner of the bot's own tunnel is seen; a sealed cave
//! bigger than the search's budget is still unseen (a cost cut sees less, never more); a ravine
//! floor open to the sky with no ray to it is unseen; an ore behind one block of rock three off is
//! unseen; a fortress across open air is seen; the two ray traversals agree.

use std::sync::Arc;

use data::BlockKind;
use plan::seen;
use protocol::S2c;
use protocol::chunk::{Column, Paletted, Section};
use world::{Event, World};

fn state(k: BlockKind) -> u32 {
    k.info().map(|i| i.default_state).unwrap_or(0)
}

fn section(k: BlockKind) -> Section {
    Section {
        block_count: if k == BlockKind::Air { 0 } else { 4096 },
        fluid_count: 0,
        blocks: Paletted::Single(state(k)),
        biomes: Paletted::Single(0),
    }
}

/// Stone from y 0 to 63, air over it, 5 by 5 chunk columns round the origin; the feet at
/// (0, 20, 0) in a carved cell two high.
fn world() -> World {
    let mut w = World::new();
    w.step(&Event::Packet(S2c::Login {
        entity_id: 1,
        view_distance: 8,
        simulation_distance: 3,
        dimension_type: 0,
        dimension: "minecraft:overworld".to_owned(),
        game_type: 0,
    }));
    let mut sections = vec![section(BlockKind::Stone); 4];
    sections.extend(std::iter::repeat_n(section(BlockKind::Air), 12));
    let col = Arc::new(Column { min_y: 0, sections });
    for x in -2..=2 {
        for z in -2..=2 {
            w.step(&Event::Packet(S2c::LevelChunkWithLight {
                x,
                z,
                column: Arc::clone(&col),
            }));
        }
    }
    let pos = [0.5, 20.0, 0.5];
    w.body = Some(physics::Body {
        pos,
        on_ground: true,
        ..physics::Body::default()
    });
    w.player.pos = Some(pos);
    set(&mut w, (0, 20, 0), BlockKind::Air);
    set(&mut w, (0, 21, 0), BlockKind::Air);
    w
}

fn set(w: &mut World, c: (i32, i32, i32), k: BlockKind) {
    w.step(&Event::Packet(S2c::BlockUpdate {
        pos: c,
        state: state(k),
    }));
}

/// Iron ore at (5, 20, 0) with a sealed pocket of air east of it, (6..=7, 20..=21, 0).
fn sealed_ore(w: &mut World) {
    set(w, (5, 20, 0), BlockKind::IronOre);
    for x in 6..=7 {
        for y in 20..=21 {
            set(w, (x, y, 0), BlockKind::Air);
        }
    }
}

#[test]
fn ore_facing_only_a_sealed_pocket_is_not_exposed() {
    let mut w = world();
    sealed_ore(&mut w);
    assert!(!seen::exposed(&w, (5, 20, 0)));
    assert_eq!(plan::cast::seen(&w, (5, 20, 0)), None);
    let (near, refused) = plan::exposed_near_seen(&w, &[BlockKind::IronOre]);
    assert!(near.is_empty(), "{near:?}");
    assert_eq!(refused, vec![(5, 20, 0)]);
    assert!(plan::exposed_near(&w, &[BlockKind::IronOre]).is_empty());
}

#[test]
fn ore_opened_to_the_bots_tunnel_is_exposed() {
    let mut w = world();
    sealed_ore(&mut w);
    for x in 1..=4 {
        set(&mut w, (x, 20, 0), BlockKind::Air);
        set(&mut w, (x, 21, 0), BlockKind::Air);
    }
    assert!(seen::exposed(&w, (5, 20, 0)));
    assert_eq!(plan::cast::seen(&w, (5, 20, 0)), Some(BlockKind::IronOre));
    let (near, refused) = plan::exposed_near_seen(&w, &[BlockKind::IronOre]);
    assert_eq!(near, vec![(5, 20, 0)]);
    assert!(refused.is_empty());
}

#[test]
fn a_sealed_pockets_air_is_not_seen() {
    let mut w = world();
    sealed_ore(&mut w);
    assert_eq!(plan::cast::seen(&w, (6, 20, 0)), None);
    // The bot's own cell and the rock round it are seen.
    assert_eq!(plan::cast::seen(&w, (0, 21, 0)), Some(BlockKind::Air));
    assert_eq!(plan::cast::seen(&w, (1, 20, 0)), Some(BlockKind::Stone));
}

#[test]
fn a_face_round_a_corner_of_the_tunnel_is_seen() {
    let mut w = world();
    // East four, then south four: the ore at the end faces the tunnel round the corner.
    for x in 1..=4 {
        set(&mut w, (x, 20, 0), BlockKind::Air);
        set(&mut w, (x, 21, 0), BlockKind::Air);
    }
    for z in 1..=4 {
        set(&mut w, (4, 20, z), BlockKind::Air);
        set(&mut w, (4, 21, z), BlockKind::Air);
    }
    set(&mut w, (4, 20, 5), BlockKind::IronOre);
    assert!(seen::exposed(&w, (4, 20, 5)));
}

#[test]
fn a_sealed_cave_past_the_budget_is_still_unseen() {
    let mut w = world();
    // 12 by 12 by 5 = 720 cells of sealed air, more than the budget; ore in its wall.
    for x in 10..22 {
        for z in 10..22 {
            for y in 20..25 {
                set(&mut w, (x, y, z), BlockKind::Air);
            }
        }
    }
    set(&mut w, (9, 20, 10), BlockKind::IronOre);
    const { assert!(720 > seen::BUDGET) };
    assert!(!seen::exposed(&w, (9, 20, 10)));
}

/// A ravine open to the sky beside the bot's sealed tunnel, an iron ore on its floor: no ray
/// from the eye reaches the floor (rock between), its air is not joined to the eye, and the bot
/// never walked there. Open to the sky is chunk knowledge, not sight: never exposed, refused by
/// `exposed_near` (the director, gen-xray: `seen::sky` was rejected).
#[test]
fn a_ravine_floor_open_to_the_sky_with_no_ray_to_it_is_unseen() {
    let mut w = world();
    for x in 6..=8 {
        for z in -6..=6 {
            for y in 18..=63 {
                set(&mut w, (x, y, z), BlockKind::Air);
            }
        }
    }
    set(&mut w, (7, 17, 0), BlockKind::IronOre);
    assert!(!seen::exposed(&w, (7, 17, 0)));
    assert_eq!(plan::cast::seen(&w, (7, 17, 0)), None);
    let (near, refused) = plan::exposed_near_seen(&w, &[BlockKind::IronOre]);
    assert!(near.is_empty(), "{near:?}");
    assert_eq!(refused, vec![(7, 17, 0)]);
    // The bot cuts through to the ravine: the floor is in a ray now.
    for x in 1..=5 {
        set(&mut w, (x, 20, 0), BlockKind::Air);
        set(&mut w, (x, 21, 0), BlockKind::Air);
    }
    assert!(seen::exposed(&w, (7, 17, 0)));
}

/// Iron ore three blocks from the eye along the bot's tunnel, one block of rock between, a lone
/// cell of sealed air behind it (the old rule took that air for an exposed face): unseen. The
/// rock's own face, in a ray, is seen.
#[test]
fn an_ore_behind_one_block_of_rock_three_off_is_unseen() {
    let mut w = world();
    set(&mut w, (1, 20, 0), BlockKind::Air);
    set(&mut w, (1, 21, 0), BlockKind::Air);
    set(&mut w, (3, 20, 0), BlockKind::IronOre);
    set(&mut w, (4, 20, 0), BlockKind::Air);
    assert!(!seen::exposed(&w, (3, 20, 0)));
    assert_eq!(plan::cast::seen(&w, (3, 20, 0)), None);
    assert_eq!(
        seen::source(&w, (2, 20, 0)),
        Some(memory::sight::Source::Ray)
    );
    let (near, refused) = plan::exposed_near_seen(&w, &[BlockKind::IronOre]);
    assert!(near.is_empty(), "{near:?}");
    assert_eq!(refused, vec![(3, 20, 0)]);
}

/// A fortress's bridge forty blocks off across open air, the bot on the ground: its bricks are in
/// a ray, seen by the plan and, after the world's looks round, on memory's record (far real
/// sight is kept). A brick inside the bridge, with no open face, is not.
#[test]
fn a_fortress_across_open_air_is_seen() {
    let mut w = world();
    let pos = [0.5, 64.0, 0.5];
    w.body = Some(physics::Body {
        pos,
        on_ground: true,
        ..physics::Body::default()
    });
    w.player.pos = Some(pos);
    // A wall of it 25 wide and 9 high: some of a look's 512 rays strike it.
    for x in 40..=44 {
        for z in -12..=12 {
            for y in 66..=74 {
                set(&mut w, (x, y, z), BlockKind::NetherBricks);
            }
        }
    }
    assert_eq!(
        seen::source(&w, (40, 71, 0)),
        Some(memory::sight::Source::Ray)
    );
    assert_eq!(
        plan::cast::seen(&w, (40, 71, 0)),
        Some(BlockKind::NetherBricks)
    );
    assert_eq!(plan::cast::seen(&w, (42, 70, 0)), None);
    for i in 0..4 {
        w.ticks = i * memory::sight::LOOK_EVERY;
        w.look_round();
    }
    assert!(w.memory.has_seen(BlockKind::NetherBricks));
    let a = w.memory.admitted();
    assert!(a.ray > 0, "{a:?}");
}

/// `memory::sight`'s copy of the ray traversal and `plan::scoop`'s agree on the same rays, cell for
/// cell, and on which rays are clear: the two copies cannot drift.
#[test]
fn the_sight_ray_and_the_scoop_ray_agree() {
    let mut w = world();
    for x in -6..=6 {
        for z in -6..=6 {
            for y in 18..=24 {
                if (x * 7 + z * 3 + y) % 4 != 0 {
                    set(&mut w, (x, y, z), BlockKind::Air);
                }
            }
        }
    }
    let at = |c: (i32, i32, i32)| w.state_at(world::BlockPos::new(c.0, c.1, c.2));
    let mut n = 0;
    for i in 0..400u32 {
        let f = |k: u32, m: u32| f64::from((i * k + m) % 1000) / 1000.0;
        let from = [
            -5.0 + 10.0 * f(37, 1),
            18.5 + 5.0 * f(53, 7),
            -5.0 + 10.0 * f(71, 3),
        ];
        let to = [
            -5.0 + 10.0 * f(91, 5),
            18.5 + 5.0 * f(13, 11),
            -5.0 + 10.0 * f(29, 2),
        ];
        let target = (
            to[0].floor() as i32,
            to[1].floor() as i32,
            to[2].floor() as i32,
        );
        assert_eq!(
            memory::sight::ray_cells(from, to, 64),
            plan::scoop::ray_cells(from, to),
            "{from:?} {to:?}"
        );
        let clear = memory::sight::clear(&at, from, to, target, 64);
        assert_eq!(
            clear,
            plan::scoop::exact_ray(&w, from, to, target),
            "{from:?} {to:?}"
        );
        n += usize::from(clear);
    }
    assert!(n > 0 && n < 400, "{n} clear of 400: both kinds tried");
}

/// config/seen.toml holds the seen rule's numbers the code uses.
#[test]
fn the_seen_numbers_are_config_seen_toml() {
    let t: toml::Table = toml::from_str(include_str!("../../../config/seen.toml")).unwrap();
    let get = |table: &str, key: &str| {
        t.get(table)
            .and_then(|v| v.get(key))
            .and_then(|v| v.as_float().or_else(|| v.as_integer().map(|i| i as f64)))
    };
    use memory::sight;
    assert_eq!(get("sight", "range"), Some(sight::RANGE));
    assert_eq!(get("sight", "budget"), Some(sight::BUDGET as f64));
    assert_eq!(get("sight", "rays"), Some(sight::RAYS as f64));
    assert_eq!(
        get("sight", "flood_near"),
        Some(f64::from(sight::FLOOD_NEAR))
    );
    assert_eq!(get("look", "every"), Some(sight::LOOK_EVERY as f64));
    assert_eq!(get("look", "fan"), Some(sight::FAN as f64));
    assert_eq!(get("look", "near"), Some(f64::from(sight::NEAR)));
    assert_eq!(get("look", "load_rays"), Some(sight::LOAD_RAYS as f64));
    assert_eq!(
        get("look", "pending_per_column"),
        Some(sight::PENDING_PER_COLUMN as f64)
    );
    assert_eq!(
        get("look", "pending_per_look"),
        Some(sight::PENDING_PER_LOOK as f64)
    );
    assert_eq!(
        get("look", "pending_floods"),
        Some(sight::PENDING_FLOODS as f64)
    );
    assert_eq!(
        get("look", "signs_pending_per_column"),
        Some(sight::SIGNS_PENDING_PER_COLUMN as f64)
    );
    assert_eq!(
        get("look", "signs_pending_per_look"),
        Some(sight::SIGNS_PENDING_PER_LOOK as f64)
    );
    assert_eq!(
        get("look", "sources_pending_per_look"),
        Some(sight::SOURCES_PENDING_PER_LOOK as f64)
    );
    assert_eq!(
        get("look", "sources_pending_floods"),
        Some(sight::SOURCES_PENDING_FLOODS as f64)
    );
    assert_eq!(get("look", "max_xz"), Some(sight::MAX_XZ));
    assert_eq!(get("look", "max_y"), Some(sight::MAX_Y));
    assert_eq!(
        get("trail", "per_column"),
        Some(sight::TRAIL_PER_COLUMN as f64)
    );
    assert_eq!(get("plan", "searches"), Some(seen::SEARCHES as f64));
    assert_eq!(get("entity", "hearing"), Some(seen::HEARING));
    let see_through: Vec<&str> = t
        .get("sight")
        .and_then(|v| v.get("see_through"))
        .and_then(|v| v.as_array())
        .map(|a| a.iter().filter_map(|v| v.as_str()).collect())
        .unwrap_or_default();
    assert_eq!(see_through, sight::SEE_THROUGH.to_vec());
}

/// The world's waiting list of sources holds only those memory would keep once seen
/// (`memory::source_exposed`, docs/problems/lean-gate.md wall 10): water shut in rock with only
/// water beside it and lava with only lava beside it never wait; a lava source with air beside
/// it in a sealed pocket does, for a later look.
#[test]
fn a_source_memory_could_not_keep_does_not_wait_for_a_look() {
    let mut w = world();
    for x in 10..=12 {
        set(&mut w, (x, 30, 0), BlockKind::Water);
        set(&mut w, (x, 34, 0), BlockKind::Lava);
    }
    let waiting = |w: &World| -> Vec<(i32, i32, i32)> {
        w.sight_pending_sources
            .values()
            .flatten()
            .copied()
            .collect()
    };
    assert!(waiting(&w).is_empty(), "{:?}", waiting(&w));
    set(&mut w, (10, 40, 0), BlockKind::Lava);
    set(&mut w, (11, 40, 0), BlockKind::Air);
    assert_eq!(waiting(&w), vec![(10, 40, 0)]);
}
