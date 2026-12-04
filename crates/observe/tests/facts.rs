//! Issue 16e: the facts the ledger is made of, from packets as a server sends them.

use data::{BlockKind, EntityKind, ItemKind};
use observe::{CLICK_SETTLE, Fact, Touch, diff, senses, snapshot};
use protocol::S2c;
use protocol::metadata::MetaValue;
use protocol::slot::{Slot, Wear};
use world::{Event, PendingClick, World};

fn worn(item: ItemKind, damage: i32) -> Slot {
    Slot::Item {
        item: item.id(),
        count: 1,
        wear: Wear {
            damage: Some(damage),
            max_damage: None,
        },
    }
}

fn put(w: &mut World, slot: i32, item: Slot) {
    w.step(&Event::Packet(S2c::SetPlayerInventory { slot, item }));
}

/// Blaze wall 7: a stone pickaxe wearing down is noted as it falls under a share of its uses, and
/// its breaking is a fact of its own (before, only "items lost" at the end said it).
#[test]
fn a_pickaxe_wearing_out_and_breaking_is_in_the_ledger() {
    let mut w = World::new();
    put(&mut w, 0, worn(ItemKind::StonePickaxe, 60));
    let a = snapshot(&w);
    put(&mut w, 0, worn(ItemKind::StonePickaxe, 70));
    let mut b = snapshot(&w);
    let facts: Vec<Fact> = diff(&a, &mut b, &w).into_iter().map(|s| s.fact).collect();
    assert!(
        facts.iter().any(
            |f| matches!(f, Fact::ToolWorn { item, uses_left: 61 } if item == "stone_pickaxe")
        ),
        "{facts:?}"
    );
    // Its last use (131 uses, 130 spent), then the slot is empty: it broke.
    put(&mut w, 0, worn(ItemKind::StonePickaxe, 130));
    let c = snapshot(&w);
    put(&mut w, 0, Slot::Empty);
    let mut d = snapshot(&w);
    let facts: Vec<Fact> = diff(&c, &mut d, &w).into_iter().map(|s| s.fact).collect();
    assert!(
        facts
            .iter()
            .any(|f| matches!(f, Fact::ToolBroke { item } if item == "stone_pickaxe")),
        "{facts:?}"
    );
    assert!(
        facts
            .iter()
            .any(|f| matches!(f, Fact::Item { item, from: 1, to: 0 } if item == "stone_pickaxe"))
    );
}

/// Three early endings in race 44970722653 were creepers: a creeper starting its fuse near the
/// bot is a fact, and shows in the senses row.
#[test]
fn a_creeper_fusing_is_a_sign_and_in_the_senses_row() {
    let mut w = World::new();
    w.step(&Event::Packet(S2c::AddEntity {
        id: 9,
        uuid: [0; 16],
        kind: EntityKind::Creeper.id(),
        x: 3.0,
        y: 0.0,
        z: 0.0,
        velocity: [0.0; 3],
    }));
    w.player.pos = Some([0.0, 0.0, 0.0]);
    let a = snapshot(&w);
    w.step(&Event::Packet(S2c::SetEntityData {
        id: 9,
        entries: vec![(16, MetaValue::Int(1))],
    }));
    let mut b = snapshot(&w);
    let facts: Vec<Fact> = diff(&a, &mut b, &w).into_iter().map(|s| s.fact).collect();
    assert!(
        facts.iter().any(
            |f| matches!(f, Fact::Sign { sign, kind: EntityKind::Creeper, .. } if sign == "fuse")
        ),
        "{facts:?}"
    );
    let row = senses(&w, "stairs", "toward the log", Some(120));
    assert_eq!(row.hostiles.len(), 1);
    assert!(row.hostiles[0].signs.fuse);
    assert_eq!(row.task, "stairs");
}

/// Issue 16 (blaze rods): a fireball's closest pass is kept while it flies and told when it is
/// gone (clojurecraft's 24 of 212 that hit all passed within 1.4 blocks).
#[test]
fn a_fireballs_closest_pass_is_told_when_it_goes() {
    let mut w = World::new();
    w.player.pos = Some([0.0, 0.0, 0.0]);
    let at = |w: &mut World, x: f64| {
        w.step(&Event::Packet(S2c::AddEntity {
            id: 5,
            uuid: [0; 16],
            kind: EntityKind::SmallFireball.id(),
            x,
            y: 0.0,
            z: 0.0,
            velocity: [0.0; 3],
        }));
    };
    at(&mut w, 6.0);
    let mut a = snapshot(&w);
    at(&mut w, 1.2);
    let mut b = snapshot(&w);
    diff(&a, &mut b, &w);
    a = b;
    at(&mut w, 4.0);
    let mut c = snapshot(&w);
    diff(&a, &mut c, &w);
    w.step(&Event::Packet(S2c::RemoveEntities { ids: vec![5] }));
    let mut d = snapshot(&w);
    let facts: Vec<Fact> = diff(&c, &mut d, &w).into_iter().map(|s| s.fact).collect();
    assert!(
        facts.iter().any(|f| matches!(
            f,
            Fact::Shot { kind: EntityKind::SmallFireball, closest } if (*closest - 1.2).abs() < 1e-9
        )),
        "{facts:?}"
    );
}

fn facts_between(a: &observe::Snapshot, w: &World) -> (observe::Snapshot, Vec<Fact>) {
    let mut b = snapshot(w);
    let facts = diff(a, &mut b, w).into_iter().map(|s| s.fact).collect();
    (b, facts)
}

fn cursor(w: &mut World, item: Slot) {
    w.step(&Event::Packet(S2c::SetCursorItem { item }));
}

/// Observability gaps, wall 2: a pickaxe on its last use picked up onto the cursor and put down
/// in another slot is held throughout. The ledger read "item stone_pickaxe 1 -> 0" and "tool
/// broke" for it (the counts left the cursor out); now the only facts are the cursor's.
#[test]
fn a_pickaxe_moved_over_the_cursor_is_neither_lost_nor_broken() {
    let mut w = World::new();
    // Hotbar slot 0 is menu slot 36; main slot 9 is menu slot 9.
    put(&mut w, 0, worn(ItemKind::StonePickaxe, 130));
    let a = snapshot(&w);
    assert_eq!(a.items.get("stone_pickaxe"), Some(&1));
    // Picked up: the slot empties and the cursor holds it.
    put(&mut w, 0, Slot::Empty);
    cursor(&mut w, worn(ItemKind::StonePickaxe, 130));
    let (b, facts) = facts_between(&a, &w);
    assert_eq!(b.items.get("stone_pickaxe"), Some(&1), "{facts:?}");
    assert_eq!(
        facts,
        vec![Fact::Cursor {
            item: Some("stone_pickaxe".to_owned()),
            count: 1
        }]
    );
    assert_eq!(facts[0].line(), "on cursor: stone_pickaxe 1");
    let row = senses(&w, "craft", "", None);
    assert_eq!(row.cursor, Some(("stone_pickaxe".to_owned(), 1)));
    // Put down in a main slot: the cursor empties.
    cursor(&mut w, Slot::Empty);
    put(&mut w, 9, worn(ItemKind::StonePickaxe, 130));
    let (c, facts) = facts_between(&b, &w);
    assert_eq!(c.items.get("stone_pickaxe"), Some(&1));
    assert_eq!(
        facts,
        vec![Fact::Cursor {
            item: None,
            count: 0
        }]
    );
    assert_eq!(facts[0].line(), "cursor empty");
}

/// Wall 2: the world forgets the cursor as it clicks, so between a click and the server's answer
/// the stack is in no slot and not on the cursor. The holdings are read as they last settled
/// until the answer (or `CLICK_SETTLE` ticks), so nothing dips and comes back.
#[test]
fn holdings_wait_for_a_clicks_answer() {
    let mut w = World::new();
    put(&mut w, 0, worn(ItemKind::StonePickaxe, 10));
    put(&mut w, 0, Slot::Empty);
    cursor(&mut w, worn(ItemKind::StonePickaxe, 10));
    let a = snapshot(&w);
    assert_eq!(a.items.get("stone_pickaxe"), Some(&1));
    // The put-down click: the cursor is forgotten, the slot not yet filled.
    w.ticks = 100;
    w.click = Some(PendingClick {
        window: 0,
        slot: 9,
        state_id: 0,
        at_tick: 100,
    });
    w.inventory.carried = None;
    w.ticks = 102;
    let (b, facts) = facts_between(&a, &w);
    assert!(facts.is_empty(), "{facts:?}");
    assert_eq!(b.items.get("stone_pickaxe"), Some(&1));
    // The answer: the slot filled, the click answered.
    put(&mut w, 9, worn(ItemKind::StonePickaxe, 10));
    w.click = None;
    w.ticks = 104;
    let (c, facts) = facts_between(&b, &w);
    assert_eq!(
        facts,
        vec![Fact::Cursor {
            item: None,
            count: 0
        }]
    );
    assert_eq!(c.items.get("stone_pickaxe"), Some(&1));
    // A click never answered does not hold the holdings for ever.
    put(&mut w, 9, Slot::Empty);
    w.click = Some(PendingClick {
        window: 0,
        slot: 9,
        state_id: 0,
        at_tick: 104,
    });
    w.ticks = 104 + CLICK_SETTLE;
    let (d, facts) = facts_between(&c, &w);
    assert!(facts.is_empty(), "{facts:?}");
    w.ticks = 105 + CLICK_SETTLE;
    let (_, facts) = facts_between(&d, &w);
    assert!(
        facts
            .iter()
            .any(|f| matches!(f, Fact::Item { item, from: 1, to: 0 } if item == "stone_pickaxe")),
        "{facts:?}"
    );
}

/// Wall 2: a tool gone with uses left is said as gone, never as broken; one whose uses run out
/// in its slot is broken.
#[test]
fn a_tool_gone_with_uses_left_is_not_a_break() {
    let mut w = World::new();
    put(&mut w, 0, worn(ItemKind::StonePickaxe, 91));
    let a = snapshot(&w);
    put(&mut w, 0, Slot::Empty);
    let (_, facts) = facts_between(&a, &w);
    assert!(
        facts.iter().any(
            |f| matches!(f, Fact::ToolGone { item, uses_left: 40 } if item == "stone_pickaxe")
        ),
        "{facts:?}"
    );
    assert!(
        !facts.iter().any(|f| matches!(f, Fact::ToolBroke { .. })),
        "{facts:?}"
    );
    let gone = facts
        .iter()
        .find(|f| matches!(f, Fact::ToolGone { .. }))
        .map(Fact::line);
    assert_eq!(
        gone.as_deref(),
        Some("tool gone: stone_pickaxe with 40 uses left (dropped or lost, not broken)")
    );
    // Two pickaxes: one swapped out of its slot for the other is no loss at all.
    let mut w = World::new();
    put(&mut w, 0, worn(ItemKind::StonePickaxe, 130));
    put(&mut w, 1, worn(ItemKind::StonePickaxe, 5));
    let a = snapshot(&w);
    put(&mut w, 0, worn(ItemKind::StonePickaxe, 5));
    put(&mut w, 1, worn(ItemKind::StonePickaxe, 130));
    let (_, facts) = facts_between(&a, &w);
    assert!(
        !facts.iter().any(|f| matches!(
            f,
            Fact::ToolBroke { .. } | Fact::ToolGone { .. } | Fact::Item { .. }
        )),
        "{facts:?}"
    );
    // Uses run out in the slot (a stack the server leaves at its limit): broken.
    let mut w = World::new();
    put(&mut w, 0, worn(ItemKind::StonePickaxe, 130));
    let a = snapshot(&w);
    put(&mut w, 0, worn(ItemKind::StonePickaxe, 131));
    let (_, facts) = facts_between(&a, &w);
    assert!(
        facts.iter().any(|f| matches!(f, Fact::ToolBroke { .. })),
        "{facts:?}"
    );
}

fn block(w: &mut World, pos: (i32, i32, i32), kind: BlockKind) {
    let state = kind.info().map_or(0, |i| i.default_state);
    w.step(&Event::Packet(S2c::BlockUpdate { pos, state }));
}

/// Wall 1 (race 45204423376, lane 3): the bot at (30.5, 31.0, -18.3) was printed "30,31,-18"
/// and its blocks were read one cell off: its feet cell is (30, 31, -19), as the planner floors
/// it. The row now carries that cell, the block under it and the lava against the body.
#[test]
fn a_senses_row_carries_the_feet_cell_what_it_stands_on_and_lava_beside() {
    let mut w = World::new();
    w.player.pos = Some([30.499, 31.0, -18.3]);
    for dx in -1..=1 {
        for dz in -1..=1 {
            block(&mut w, (30 + dx, 31, -19 + dz), BlockKind::Air);
            block(&mut w, (30 + dx, 32, -19 + dz), BlockKind::Air);
        }
    }
    block(&mut w, (30, 33, -19), BlockKind::Air);
    block(&mut w, (30, 30, -19), BlockKind::Netherrack);
    let row = senses(&w, "idle", "", None);
    assert_eq!(row.cell, Some([30, 31, -19]));
    assert_eq!(row.under.as_deref(), Some("netherrack"));
    assert_eq!(row.lava, Touch::No);
    assert_eq!(row.standing(), "cell 30,31,-19 on netherrack");
    // Lava one cell north at head height: beside.
    block(&mut w, (30, 32, -20), BlockKind::Lava);
    let row = senses(&w, "idle", "", None);
    assert_eq!(row.lava, Touch::Beside);
    assert_eq!(row.standing(), "cell 30,31,-19 on netherrack, lava beside");
    // Lava in the feet's own cell: in it.
    block(&mut w, (30, 31, -19), BlockKind::Lava);
    let row = senses(&w, "idle", "", None);
    assert_eq!(row.lava, Touch::In);
    assert_eq!(row.standing(), "cell 30,31,-19 in lava over netherrack");
    // Nothing under the cell (a jump, a fall, or the box resting on the block beside).
    block(&mut w, (30, 31, -19), BlockKind::Air);
    block(&mut w, (30, 30, -19), BlockKind::Air);
    let row = senses(&w, "idle", "", None);
    assert_eq!(
        row.standing(),
        "cell 30,31,-19 over air (in the air or on an edge), lava beside"
    );
    // On soul sand the feet (y 31.875) are inside the soul sand's own cell: the planner's feet
    // cell is that block, which the row says outright.
    let mut w = World::new();
    w.player.pos = Some([0.5, 31.875, 0.5]);
    block(&mut w, (0, 31, 0), BlockKind::SoulSand);
    block(&mut w, (0, 30, 0), BlockKind::Netherrack);
    block(&mut w, (0, 32, 0), BlockKind::Water);
    let row = senses(&w, "idle", "", None);
    assert_eq!(
        row.standing(),
        "cell 0,31,0 in soul_sand over netherrack, in water"
    );
    // A row from before the cell was kept: the position floored, and nothing claimed about the
    // blocks.
    let old = observe::Senses {
        cell: None,
        feet_block: None,
        under: None,
        pos: Some([30.499, 31.0, -18.3]),
        water: Touch::No,
        ..row
    };
    assert_eq!(old.feet(), Some([30, 31, -19]));
    assert_eq!(old.standing(), "cell 30,31,-19");
}

fn health(w: &mut World, health: f32) {
    w.step(&Event::Packet(S2c::SetHealth {
        health,
        food: 20,
        saturation: 5.0,
    }));
}

fn damage(w: &mut World) {
    w.step(&Event::Packet(S2c::DamageEvent {
        entity_id: 1,
        source_type: 0,
        cause: None,
        direct: None,
    }));
}

/// Race 45335627948 (lanes 1 and 2): health fell by 5 with no hit in the ledger. A fall with a
/// damage event of its own is a hit; one without is a fact of its own, with what was nearest
/// and whether the bot burned; a second fall does not borrow the first one's event.
#[test]
fn a_fall_in_health_with_no_damage_event_is_a_fact_of_its_own() {
    let mut w = World::new();
    w.player.entity_id = Some(1);
    w.player.pos = Some([0.0, 0.0, 0.0]);
    w.step(&Event::Packet(S2c::AddEntity {
        id: 9,
        uuid: [0; 16],
        kind: EntityKind::Blaze.id(),
        x: 2.0,
        y: 0.0,
        z: 0.0,
        velocity: [0.0; 3],
    }));
    health(&mut w, 20.0);
    let a = snapshot(&w);
    // A blow with its event: a hit, and no silent fall.
    w.ticks = 10;
    damage(&mut w);
    health(&mut w, 17.0);
    let (b, facts) = facts_between(&a, &w);
    assert!(
        facts.iter().any(|f| matches!(f, Fact::Hit { .. })),
        "{facts:?}"
    );
    assert!(
        !facts.iter().any(|f| matches!(f, Fact::HealthDrop { .. })),
        "{facts:?}"
    );
    // Health falls again a tick later with no event: told, with the blaze beside.
    w.ticks = 11;
    health(&mut w, 12.0);
    let (c, facts) = facts_between(&b, &w);
    let drop = facts
        .iter()
        .find(|f| matches!(f, Fact::HealthDrop { .. }))
        .map(Fact::line);
    assert_eq!(
        drop.as_deref(),
        Some(
            "health dropped 5.0 to 12.0 with no damage event; nearest hostile blaze at 2.0; on fire no"
        ),
        "{facts:?}"
    );
    // The event a tick before its health (two packets, two ticks) still answers it.
    w.ticks = 40;
    damage(&mut w);
    let (d, facts) = facts_between(&c, &w);
    assert!(facts.iter().any(|f| matches!(f, Fact::Hit { .. })));
    w.ticks = 41;
    health(&mut w, 9.0);
    let (_, facts) = facts_between(&d, &w);
    assert!(
        !facts.iter().any(|f| matches!(f, Fact::HealthDrop { .. })),
        "{facts:?}"
    );
}

/// The world prunes its list of blows as it grows: in a long fight the list's length stands
/// still, and a blow told by the length alone went unseen. Each new blow is a fact.
#[test]
fn a_blow_is_seen_when_the_list_of_blows_does_not_grow() {
    let mut w = World::new();
    w.player.entity_id = Some(1);
    damage(&mut w);
    let a = snapshot(&w);
    // The old blow pruned and a new one pushed in one tick: one in the list before and after.
    w.hits.clear();
    w.session.server_ticks += 20;
    damage(&mut w);
    assert_eq!(w.hits.len(), 1);
    let (b, facts) = facts_between(&a, &w);
    assert_eq!(
        facts
            .iter()
            .filter(|f| matches!(f, Fact::Hit { .. }))
            .count(),
        1,
        "{facts:?}"
    );
    // Nothing new: nothing told twice.
    let (_, facts) = facts_between(&b, &w);
    assert!(facts.is_empty(), "{facts:?}");
}

fn nether_bot_at(x: f64, z: f64) -> World {
    let mut w = World::new();
    w.step(&Event::Packet(S2c::Login {
        entity_id: 7,
        view_distance: 8,
        simulation_distance: 3,
        dimension_type: 3,
        dimension: "minecraft:the_nether".to_owned(),
        game_type: 0,
    }));
    w.step(&Event::Packet(S2c::PlayerPosition {
        teleport_id: 1,
        x,
        y: 64.0,
        z,
        yaw: 0.0,
        pitch: 0.0,
        flags: 0,
    }));
    w
}

/// A Nether column of one biome everywhere (sections of air).
fn column_of(biome: &str) -> std::sync::Arc<protocol::chunk::Column> {
    use protocol::chunk::{Column, Paletted, Section};
    let id = data::generated::registries::BIOME
        .iter()
        .position(|b| *b == biome)
        .unwrap() as u32;
    let section = Section {
        block_count: 0,
        fluid_count: 0,
        blocks: Paletted::Single(0),
        biomes: Paletted::Single(id),
    };
    std::sync::Arc::new(Column {
        min_y: 0,
        sections: vec![section; 16],
    })
}

/// Issue 17b: the feet biome is a fact when it changes, and the senses row carries it.
#[test]
fn a_new_feet_biome_is_a_fact() {
    let mut w = nether_bot_at(8.5, 8.5);
    w.columns.insert(
        world::ChunkPos { x: 0, z: 0 },
        column_of("soul_sand_valley"),
    );
    w.columns
        .insert(world::ChunkPos { x: 1, z: 0 }, column_of("warped_forest"));
    assert_eq!(w.feet_biome(), Some("soul_sand_valley"));
    let a = snapshot(&w);
    w.body.as_mut().unwrap().pos[0] = 20.5;
    assert_eq!(w.feet_biome(), Some("warped_forest"));
    let mut b = snapshot(&w);
    let facts: Vec<Fact> = diff(&a, &mut b, &w).into_iter().map(|s| s.fact).collect();
    assert!(
        facts
            .iter()
            .any(|f| matches!(f, Fact::Biome { name } if name == "warped_forest")),
        "{facts:?}"
    );
    let row = senses(&w, "t", "w", None);
    assert_eq!(row.biome.as_deref(), Some("warped_forest"));
    assert!(row.travel().contains("biome warped_forest"));
}

/// Issue 17b: an enderman first seen is a fact with whether it ticks; walking near enough
/// makes it tick (a fact again); one that ticks and stands still for `STILL_TICKS` is noted.
#[test]
fn an_enderman_seen_and_ticking_is_in_the_ledger() {
    let mut w = nether_bot_at(0.5, 0.5);
    w.step(&Event::Packet(S2c::AddEntity {
        id: 11,
        uuid: [1; 16],
        kind: EntityKind::Enderman.id(),
        x: 70.0,
        y: 64.0,
        z: 0.5,
        velocity: [0.0; 3],
    }));
    let a = snapshot(&w);
    let mut b = snapshot(&w);
    let none = observe::Snapshot {
        endermen: Default::default(),
        ..a.clone()
    };
    let facts: Vec<Fact> = diff(&none, &mut b, &w)
        .into_iter()
        .map(|s| s.fact)
        .collect();
    assert!(
        facts.iter().any(|f| matches!(
            f,
            Fact::Enderman {
                id: 11,
                ticking: false,
                ..
            }
        )),
        "chunk 4 is beyond 3: frozen; {facts:?}"
    );
    let row = senses(&w, "t", "w", None);
    assert_eq!(row.enderman_ticking, None);
    assert!(row.enderman_frozen.is_some());
    // The bot walks 20 east: the enderman's chunk is 3 from the bot's now.
    w.body.as_mut().unwrap().pos[0] = 20.5;
    let mut c = snapshot(&w);
    let facts: Vec<Fact> = diff(&b, &mut c, &w).into_iter().map(|s| s.fact).collect();
    assert!(
        facts.iter().any(|f| matches!(
            f,
            Fact::Enderman {
                id: 11,
                ticking: true,
                ..
            }
        )),
        "{facts:?}"
    );
    // It ticks and never moves: one note once STILL_TICKS have passed, and only one.
    let mut prev = c;
    let mut still = 0;
    for _ in 0..40 {
        w.session.server_ticks += 20;
        let mut next = snapshot(&w);
        still += diff(&prev, &mut next, &w)
            .iter()
            .filter(|s| matches!(s.fact, Fact::EndermanStill { id: 11, .. }))
            .count();
        prev = next;
    }
    assert_eq!(still, 1);
}

/// Issue 18b: a provoke, the blows and the kill of one enderman, its pearl dropping beside the
/// body and picked up, each a fact; the senses row counts the angry one, the kill and the pearl.
#[test]
fn an_enderman_angered_struck_killed_and_its_pearl_picked_are_in_the_ledger() {
    let mut w = nether_bot_at(0.5, 0.5);
    w.step(&Event::Packet(S2c::AddEntity {
        id: 21,
        uuid: [2; 16],
        kind: EntityKind::Enderman.id(),
        x: 2.5,
        y: 64.0,
        z: 0.5,
        velocity: [0.0; 3],
    }));
    w.step(&Event::Packet(S2c::SetEntityData {
        id: 21,
        entries: vec![(9, MetaValue::Float(40.0)), (17, MetaValue::Bool(false))],
    }));
    let mut a = snapshot(&w);
    w.step(&Event::Packet(S2c::SetEntityData {
        id: 21,
        entries: vec![(17, MetaValue::Bool(true))],
    }));
    let (b, facts) = facts_between(&a, &w);
    assert!(
        facts.iter().any(|f| matches!(
            f,
            Fact::EndermanAngry {
                id: 21,
                ticking: true,
                ..
            }
        )),
        "{facts:?}"
    );
    let row = senses(&w, "t", "w", None);
    assert_eq!((row.angry_ticking, row.angry_frozen), (Some(1), Some(0)));
    // Angry still: told once.
    let (b, facts) = facts_between(&b, &w);
    assert!(
        !facts
            .iter()
            .any(|f| matches!(f, Fact::EndermanAngry { .. })),
        "{facts:?}"
    );
    w.entities.get_mut(&21).unwrap().struck = true;
    w.step(&Event::Packet(S2c::SetEntityData {
        id: 21,
        entries: vec![(9, MetaValue::Float(34.0))],
    }));
    let (b, facts) = facts_between(&b, &w);
    assert!(
        facts.iter().any(|f| matches!(
            f,
            Fact::EndermanHit {
                id: 21,
                before: 40.0,
                after: 34.0
            }
        )),
        "{facts:?}"
    );
    w.step(&Event::Packet(S2c::EntityEvent { id: 21, status: 3 }));
    let (b, facts) = facts_between(&b, &w);
    assert!(
        facts.iter().any(|f| matches!(
            f,
            Fact::EndermanKilled {
                id: 21,
                by_bot: true
            }
        )),
        "{facts:?}"
    );
    assert_eq!(b.deaths.len(), 1);
    // The drop: an item entity whose data says ender pearl, a block from the body.
    w.step(&Event::Packet(S2c::AddEntity {
        id: 30,
        uuid: [3; 16],
        kind: EntityKind::Item.id(),
        x: 3.0,
        y: 64.0,
        z: 1.0,
        velocity: [0.0; 3],
    }));
    w.step(&Event::Packet(S2c::SetEntityData {
        id: 30,
        entries: vec![(
            8,
            MetaValue::Item(protocol::slot::Slot::item(ItemKind::EnderPearl.id(), 1)),
        )],
    }));
    w.step(&Event::Packet(S2c::RemoveEntities { ids: vec![21] }));
    let (b, facts) = facts_between(&b, &w);
    assert!(
        facts
            .iter()
            .any(|f| matches!(f, Fact::PearlDropped { id: 30, .. })),
        "{facts:?}"
    );
    w.step(&Event::Packet(S2c::TakeItemEntity {
        item: 30,
        collector: 7,
        amount: 1,
    }));
    w.step(&Event::Packet(S2c::RemoveEntities { ids: vec![30] }));
    put(
        &mut w,
        36,
        protocol::slot::Slot::item(ItemKind::EnderPearl.id(), 1),
    );
    let (_, facts) = facts_between(&b, &w);
    assert!(
        facts
            .iter()
            .any(|f| matches!(f, Fact::PearlPicked { id: 30, amount: 1 })),
        "{facts:?}"
    );
    let row = senses(&w, "t", "w", None);
    assert_eq!(row.pearls, Some(1));
    assert_eq!(row.kills, Some(1));
    assert!(row.hunt().contains("pearls 1 kills 1"), "{}", row.hunt());
    // A pearl lying far from any death is no drop of a kill.
    a.deaths.clear();
    a.pearl_items.clear();
    w.step(&Event::Packet(S2c::AddEntity {
        id: 31,
        uuid: [4; 16],
        kind: EntityKind::Item.id(),
        x: 20.0,
        y: 64.0,
        z: 20.0,
        velocity: [0.0; 3],
    }));
    w.step(&Event::Packet(S2c::SetEntityData {
        id: 31,
        entries: vec![(
            8,
            MetaValue::Item(protocol::slot::Slot::item(ItemKind::EnderPearl.id(), 1)),
        )],
    }));
    let (_, facts) = facts_between(&a, &w);
    assert!(
        !facts
            .iter()
            .any(|f| matches!(f, Fact::PearlDropped { id: 31, .. })),
        "{facts:?}"
    );
}

fn overworld_bot() -> World {
    let mut w = World::new();
    w.step(&Event::Packet(S2c::Login {
        entity_id: 7,
        view_distance: 8,
        simulation_distance: 3,
        dimension_type: 0,
        dimension: "minecraft:overworld".to_owned(),
        game_type: 0,
    }));
    w.step(&Event::Packet(S2c::PlayerPosition {
        teleport_id: 1,
        x: 0.5,
        y: 64.0,
        z: 0.5,
        yaw: 0.0,
        pitch: 0.0,
        flags: 0,
    }));
    w
}

fn add(w: &mut World, id: i32, kind: EntityKind, pos: [f64; 3], velocity: [f64; 3]) {
    w.step(&Event::Packet(S2c::AddEntity {
        id,
        uuid: [id as u8; 16],
        kind: kind.id(),
        x: pos[0],
        y: pos[1],
        z: pos[2],
        velocity,
    }));
}

/// Issue 19b: an eye thrown east from the bot (its spawn velocity's heading), its flight, its
/// end as a dropped item and the pickup are each a fact; one that leaves no item shattered.
#[test]
fn an_eye_thrown_flown_dropped_and_picked_is_in_the_ledger() {
    let mut w = overworld_bot();
    let a = snapshot(&w);
    add(
        &mut w,
        40,
        EntityKind::EyeOfEnder,
        [0.5, 65.6, 0.5],
        [0.3, 0.1, 0.0],
    );
    let (b, facts) = facts_between(&a, &w);
    let yaw = facts.iter().find_map(|f| match f {
        Fact::EyeThrown { id: 40, yaw, .. } => *yaw,
        _ => None,
    });
    assert!(yaw.is_some_and(|y| (y + 90.0).abs() < 0.5), "{facts:?}");
    w.step(&Event::Packet(S2c::EntityPositionSync {
        id: 40,
        x: 10.5,
        y: 70.0,
        z: 0.5,
    }));
    let (c, _) = facts_between(&b, &w);
    w.step(&Event::Packet(S2c::RemoveEntities { ids: vec![40] }));
    let (d, facts) = facts_between(&c, &w);
    assert!(
        facts.iter().any(|f| matches!(
            f,
            Fact::EyeFlight { id: 40, samples: 2, heading: Some(h), .. } if (h + 90.0).abs() < 0.5
        )),
        "{facts:?}"
    );
    assert!(
        !facts.iter().any(|f| matches!(f, Fact::EyeEnded { .. })),
        "waits for its drop"
    );
    assert_eq!(d.eyes_gone.len(), 1);
    add(&mut w, 41, EntityKind::Item, [10.5, 70.0, 0.5], [0.0; 3]);
    w.step(&Event::Packet(S2c::SetEntityData {
        id: 41,
        entries: vec![(8, MetaValue::Item(Slot::item(ItemKind::EnderEye.id(), 1)))],
    }));
    let (e, facts) = facts_between(&d, &w);
    assert!(
        facts.iter().any(|f| matches!(
            f,
            Fact::EyeEnded {
                id: 40,
                dropped: true,
                ..
            }
        )),
        "{facts:?}"
    );
    w.step(&Event::Packet(S2c::TakeItemEntity {
        item: 41,
        collector: 7,
        amount: 1,
    }));
    w.step(&Event::Packet(S2c::RemoveEntities { ids: vec![41] }));
    put(&mut w, 36, Slot::item(ItemKind::EnderEye.id(), 1));
    let (mut f, facts) = facts_between(&e, &w);
    assert!(
        facts
            .iter()
            .any(|x| matches!(x, Fact::EyePicked { id: 41, amount: 1 })),
        "{facts:?}"
    );
    let row = senses(&w, "t", "w", None);
    assert_eq!(row.eyes, Some(1));
    assert!(row.eyes().contains("overworld eyes 1"), "{}", row.eyes());
    // A second eye with no item after it: shattered once the wait is over.
    add(
        &mut w,
        42,
        EntityKind::EyeOfEnder,
        [0.5, 65.6, 0.5],
        [0.0; 3],
    );
    let (g, _) = facts_between(&f, &w);
    w.step(&Event::Packet(S2c::RemoveEntities { ids: vec![42] }));
    let (mut h, _) = facts_between(&g, &w);
    h.at += observe::EYE_DROP_TICKS;
    let mut i = snapshot(&w);
    i.at = h.at + 1;
    let facts: Vec<Fact> = diff(&h, &mut i, &w).into_iter().map(|s| s.fact).collect();
    assert!(
        facts.iter().any(|x| matches!(
            x,
            Fact::EyeEnded {
                id: 42,
                dropped: false,
                ..
            }
        )),
        "{facts:?}"
    );
    // A silverfish within 16 is woken; the dimension fact names where the bot came from.
    add(
        &mut w,
        50,
        EntityKind::Silverfish,
        [3.5, 64.0, 0.5],
        [0.0; 3],
    );
    f.dimension = Some("minecraft:the_nether".to_owned());
    let (_, facts) = facts_between(&f, &w);
    assert!(
        facts
            .iter()
            .any(|x| matches!(x, Fact::SilverfishWoken { id: 50, .. })),
        "{facts:?}"
    );
    assert!(
        facts.iter().any(|x| matches!(
            x,
            Fact::Dimension { to, from: Some(from) }
                if to == "minecraft:overworld" && from == "minecraft:the_nether"
        )),
        "{facts:?}"
    );
}

/// Issue 19b: an end portal frame seen exposed within 128 is a fact, once.
#[test]
fn a_frame_seen_is_in_the_ledger_once() {
    use protocol::chunk::{Column, Paletted, Section};
    let mut w = overworld_bot();
    let air = Section {
        block_count: 0,
        fluid_count: 0,
        blocks: Paletted::Single(0),
        biomes: Paletted::Single(0),
    };
    w.step(&Event::Packet(S2c::LevelChunkWithLight {
        x: 0,
        z: 0,
        column: std::sync::Arc::new(Column {
            min_y: 0,
            sections: vec![air; 16],
        }),
    }));
    let a = snapshot(&w);
    let frame = BlockKind::EndPortalFrame.info().unwrap().default_state;
    w.step(&Event::Packet(S2c::BlockUpdate {
        pos: (5, 30, 5),
        state: frame,
    }));
    let (b, facts) = facts_between(&a, &w);
    assert!(
        facts
            .iter()
            .any(|x| matches!(x, Fact::FrameSeen { cell: [5, 30, 5] })),
        "{facts:?}"
    );
    let (_, facts) = facts_between(&b, &w);
    assert!(!facts.iter().any(|x| matches!(x, Fact::FrameSeen { .. })));
    assert_eq!(senses(&w, "t", "w", None).frames, Some(1));
}

// >>> E1: issue 20b, the End's facts.

fn end_bot() -> World {
    let mut w = World::new();
    w.step(&Event::Packet(S2c::Login {
        entity_id: 7,
        view_distance: 8,
        simulation_distance: 3,
        dimension_type: 0,
        dimension: "minecraft:the_end".to_owned(),
        game_type: 0,
    }));
    w.step(&Event::Packet(S2c::PlayerPosition {
        teleport_id: 1,
        x: 40.5,
        y: 80.0,
        z: 0.5,
        yaw: 0.0,
        pitch: 0.0,
        flags: 0,
    }));
    w
}

/// A crystal seen, struck (the bot's attack on it), gone as `struck`; a second removed far off is
/// `far`. The strike names its target and the eye's reach to the crystal's box.
#[test]
fn a_crystal_seen_struck_and_gone_is_in_the_ledger() {
    let mut w = end_bot();
    let a = snapshot(&w);
    add(
        &mut w,
        30,
        EntityKind::EndCrystal,
        [42.5, 83.0, 0.5],
        [0.0; 3],
    );
    add(
        &mut w,
        31,
        EntityKind::EndCrystal,
        [-41.5, 89.0, -0.5],
        [0.0; 3],
    );
    let (b, facts) = facts_between(&a, &w);
    assert!(
        facts
            .iter()
            .any(|x| matches!(x, Fact::CrystalSeen { id: 30, .. })),
        "{facts:?}"
    );
    w.step(&Event::Act(world::Act::Attack { entity: 30 }));
    w.step(&Event::Packet(S2c::RemoveEntities { ids: vec![30, 31] }));
    let (_, facts) = facts_between(&b, &w);
    let reach = facts.iter().find_map(|x| match x {
        Fact::Strike {
            target,
            id: 30,
            reach,
        } if target == "end_crystal" => *reach,
        _ => None,
    });
    // The eye (40.5, 81.62, 0.5) to the box x 41.5..43.5, y 83..85: 1.0 across, 1.38 up.
    assert!(
        reach.is_some_and(|r| (r - 1.0f64.hypot(1.38)).abs() < 1e-6),
        "{facts:?}"
    );
    assert!(
        facts
            .iter()
            .any(|x| matches!(x, Fact::CrystalGone { id: 30, how, .. } if how == "struck")),
        "{facts:?}"
    );
    assert!(
        facts.iter().any(
            |x| matches!(x, Fact::CrystalGone { id: 31, how, .. } if how == "gone" || how == "far")
        ),
        "{facts:?}"
    );
}

/// The dragon's phase, a blow landed on it (struck at its head part's id), the dragon dead, and
/// the credits are each a fact; the senses row carries its health and phase in the End.
#[test]
fn the_dragon_and_the_credits_are_in_the_ledger() {
    let mut w = end_bot();
    add(
        &mut w,
        60,
        EntityKind::EnderDragon,
        [0.5, 70.0, 0.5],
        [0.0; 3],
    );
    w.step(&Event::Packet(S2c::SetEntityData {
        id: 60,
        entries: vec![(16, MetaValue::Int(0)), (9, MetaValue::Float(200.0))],
    }));
    let a = snapshot(&w);
    w.step(&Event::Packet(S2c::SetEntityData {
        id: 60,
        entries: vec![(16, MetaValue::Int(6))],
    }));
    let (b, facts) = facts_between(&a, &w);
    assert!(
        facts.iter().any(|x| matches!(
            x,
            Fact::DragonPhase {
                from: Some(0),
                to: 6
            }
        )),
        "{facts:?}"
    );
    // Struck at the head (id 61), and the server says the dragon took the bot's blow.
    w.step(&Event::Act(world::Act::Attack { entity: 61 }));
    w.step(&Event::Packet(S2c::DamageEvent {
        entity_id: 60,
        source_type: 0,
        cause: Some(7),
        direct: Some(7),
    }));
    w.step(&Event::Packet(S2c::SetEntityData {
        id: 60,
        entries: vec![(9, MetaValue::Float(191.0))],
    }));
    let (_, facts) = facts_between(&b, &w);
    assert!(
        facts.iter().any(
            |x| matches!(x, Fact::Strike { target, id: 61, .. } if target == "ender_dragon:head")
        ),
        "{facts:?}"
    );
    assert!(
        facts.iter().any(|x| matches!(
            x,
            Fact::DragonHit { part: Some(p), health: Some(h) } if p == "head" && (*h - 191.0).abs() < 1e-6
        )),
        "{facts:?}"
    );
    // The head strikes back: a blow on the bot caused by the dragon, 6 health lost.
    health(&mut w, 20.0);
    let c = snapshot(&w);
    w.step(&Event::Packet(S2c::DamageEvent {
        entity_id: 7,
        source_type: 0,
        cause: Some(60),
        direct: Some(60),
    }));
    health(&mut w, 14.0);
    let (c, facts) = facts_between(&c, &w);
    assert!(
        facts
            .iter()
            .any(|x| matches!(x, Fact::DragonBlow { lost, .. } if (*lost - 6.0).abs() < 1e-6)),
        "{facts:?}"
    );
    let row = senses(&w, "t", "w", None);
    assert_eq!(row.dragon_phase, Some(6));
    assert!(row.end().contains("dragon 191.0 p6"), "{}", row.end());
    w.step(&Event::Packet(S2c::EntityEvent { id: 60, status: 3 }));
    w.step(&Event::Packet(S2c::GameEvent {
        event: 4,
        param: 0.0,
    }));
    let (_, facts) = facts_between(&c, &w);
    assert!(
        facts.iter().any(|x| matches!(x, Fact::DragonDead)),
        "{facts:?}"
    );
    assert!(
        facts.iter().any(|x| matches!(
            x,
            Fact::Credits {
                dragon_dead: Some(_)
            }
        )),
        "{facts:?}"
    );
}

/// A climb on a pillar in the End: told up once its top holds `PILLAR_SETTLE` ticks, and down
/// when back near the ground; the senses row says the feet over the ground.
#[test]
fn a_pillar_up_and_down_is_in_the_ledger() {
    use protocol::chunk::{Column, Paletted, Section};
    let mut w = end_bot();
    let air = Section {
        block_count: 0,
        fluid_count: 0,
        blocks: Paletted::Single(0),
        biomes: Paletted::Single(0),
    };
    let stone = Section {
        block_count: 4096,
        fluid_count: 0,
        blocks: Paletted::Single(BlockKind::EndStone.info().unwrap().default_state),
        biomes: Paletted::Single(0),
    };
    // Ground: end stone y 0 to 63 (the top at 63, the feet's ground level 64).
    let mut sections = vec![stone; 4];
    sections.extend(vec![air; 12]);
    for (x, z) in [(2, 0), (2, -1), (3, 0), (3, -1)] {
        w.step(&Event::Packet(S2c::LevelChunkWithLight {
            x,
            z,
            column: std::sync::Arc::new(Column {
                min_y: 0,
                sections: sections.clone(),
            }),
        }));
    }
    let at = |w: &mut World, y: f64| {
        w.step(&Event::Packet(S2c::PlayerPosition {
            teleport_id: 2,
            x: 40.5,
            y,
            z: 0.5,
            yaw: 0.0,
            pitch: 0.0,
            flags: 0,
        }));
    };
    at(&mut w, 84.0);
    let mut a = snapshot(&w);
    assert_eq!(a.over, Some(20));
    a.climb = None;
    let (mut b, facts) = facts_between(&a, &w);
    assert!(!facts.iter().any(|x| matches!(x, Fact::PillarUp { .. })));
    // The top holds: told once.
    b.at += observe::PILLAR_SETTLE;
    let mut c = snapshot(&w);
    c.at = b.at;
    let facts: Vec<Fact> = diff(&b, &mut c, &w).into_iter().map(|s| s.fact).collect();
    assert!(
        facts
            .iter()
            .any(|x| matches!(x, Fact::PillarUp { height: 20, .. })),
        "{facts:?}"
    );
    assert!(senses(&w, "t", "w", None).end().contains("over 20"));
    at(&mut w, 64.0);
    let mut d = snapshot(&w);
    d.at = c.at + 1;
    let facts: Vec<Fact> = diff(&c, &mut d, &w).into_iter().map(|s| s.fact).collect();
    assert!(
        facts
            .iter()
            .any(|x| matches!(x, Fact::PillarDown { height: 20 })),
        "{facts:?}"
    );
}

/// A look near an enderman's eyes is a near miss; one inside the stare's cone says so.
#[test]
fn a_look_near_an_endermans_eyes_is_in_the_ledger() {
    let mut w = end_bot();
    // An enderman 20 south (+z) whose eyes (2.55 over its feet) are 1.5 over the bot's (1.62).
    add(
        &mut w,
        70,
        EntityKind::Enderman,
        [40.5, 80.57, 20.5],
        [0.0; 3],
    );
    let mut a = snapshot(&w);
    a.gazes.clear();
    // Looking south and level: 4.3 degrees off its eyes, inside 4 tolerances (5.7 degrees at
    // 20) and outside one (2.9).
    w.sent_look = Some((0.0, 0.0));
    let (b, facts) = facts_between(&a, &w);
    assert!(
        facts.iter().any(|x| matches!(
            x,
            Fact::GazeNearMiss {
                id: 70,
                stare: false,
                ..
            }
        )),
        "{facts:?}"
    );
    // Straight at the eyes: a stare.
    let pitch = -(1.5f64 / 20.0).atan().to_degrees() as f32;
    w.sent_look = Some((0.0, pitch));
    let (_, facts) = facts_between(&b, &w);
    assert!(
        facts.iter().any(|x| matches!(
            x,
            Fact::GazeNearMiss {
                id: 70,
                stare: true,
                ..
            }
        )),
        "{facts:?}"
    );
}

/// An eye placed in a frame on record, and the End entered, are facts.
#[test]
fn an_eye_placed_and_the_end_entered_are_in_the_ledger() {
    use protocol::chunk::{Column, Paletted, Section};
    let mut w = overworld_bot();
    let air = Section {
        block_count: 0,
        fluid_count: 0,
        blocks: Paletted::Single(0),
        biomes: Paletted::Single(0),
    };
    w.step(&Event::Packet(S2c::LevelChunkWithLight {
        x: 0,
        z: 0,
        column: std::sync::Arc::new(Column {
            min_y: 0,
            sections: vec![air; 16],
        }),
    }));
    w.step(&Event::Packet(S2c::BlockUpdate {
        pos: (5, 30, 5),
        state: 9473,
    }));
    let a = snapshot(&w);
    w.step(&Event::Packet(S2c::BlockUpdate {
        pos: (5, 30, 5),
        state: 9469,
    }));
    let (mut b, facts) = facts_between(&a, &w);
    assert!(
        facts
            .iter()
            .any(|x| matches!(x, Fact::EyePlaced { cell: [5, 30, 5] })),
        "{facts:?}"
    );
    let w = end_bot();
    b.dimension = Some("minecraft:overworld".to_owned());
    let (_, facts) = facts_between(&b, &w);
    assert!(
        facts.iter().any(
            |x| matches!(x, Fact::PortalEntered { from: Some(f), .. } if f == "minecraft:overworld")
        ),
        "{facts:?}"
    );
}
// <<< E1

/// Issue 56: the server's sprint flag for the bot (data index 0, bit 0x08) is server truth in
/// the world and a fact when it changes; its first word that the bot walks is none.
#[test]
fn the_servers_sprint_flag_is_a_fact_when_it_changes() {
    let mut w = World::new();
    w.player.entity_id = Some(5);
    let flags = |w: &mut World, b: u8| {
        w.step(&Event::Packet(S2c::SetEntityData {
            id: 5,
            entries: vec![(0, MetaValue::Byte(b))],
        }));
    };
    let a = snapshot(&w);
    flags(&mut w, 0);
    assert_eq!(w.player.sprinting, Some(false));
    let (b, facts) = facts_between(&a, &w);
    assert!(
        !facts.iter().any(|f| matches!(f, Fact::SprintServer { .. })),
        "{facts:?}"
    );
    // On fire and sprinting: both bits read.
    flags(&mut w, 0x08 | 0x01);
    assert_eq!(w.player.sprinting, Some(true));
    assert!(w.player.on_fire);
    let (c, facts) = facts_between(&b, &w);
    assert!(
        facts.contains(&Fact::SprintServer { on: true }),
        "{facts:?}"
    );
    flags(&mut w, 0);
    let (_, facts) = facts_between(&c, &w);
    assert!(
        facts.contains(&Fact::SprintServer { on: false }),
        "{facts:?}"
    );
    assert_eq!(
        Fact::SprintServer { on: false }.line(),
        "server: sprint off"
    );
}

/// Issue 56: each sprint reported is a fact with the rule that explains it.
#[test]
fn a_sprint_reported_is_a_fact_with_its_reason() {
    let mut w = World::new();
    let a = snapshot(&w);
    w.sent_sprinting = true;
    w.controls.sprint = true;
    w.controls.forward = true;
    let (b, facts) = facts_between(&a, &w);
    assert!(
        facts.contains(&Fact::Sprint {
            on: true,
            why: "asked".to_owned()
        }),
        "{facts:?}"
    );
    // Still held, the food fell to 6: the sprint stopped for food.
    w.sent_sprinting = false;
    w.player.food = Some(6);
    let (c, facts) = facts_between(&b, &w);
    let off = Fact::Sprint {
        on: false,
        why: "food 6".to_owned(),
    };
    assert!(facts.contains(&off), "{facts:?}");
    assert_eq!(off.line(), "sprint off (food 6)");
    let (_, facts) = facts_between(&c, &w);
    assert!(
        !facts.iter().any(|f| matches!(f, Fact::Sprint { .. })),
        "{facts:?}"
    );
    w.controls.sprint = false;
    assert_eq!(observe::sprint_why(&w), "released");
}

/// Bow-mobs wall 14: the world keeps the newest 64 sounds, and the ledger diffed that list's
/// length, so after a bot's 64th sound it logged none (no hostile mob sound in any Dec 3 race).
#[test]
fn sounds_past_the_kept_64_still_reach_the_ledger() {
    let hear = |w: &mut World| {
        w.step(&Event::Packet(S2c::Sound {
            sound: protocol::SoundRef::Registry(1),
            source: 0,
            pos: [0.0; 3],
            volume: 1.0,
            pitch: 1.0,
        }));
    };
    let mut w = World::new();
    for _ in 0..70 {
        hear(&mut w);
    }
    let a = snapshot(&w);
    hear(&mut w);
    let mut b = snapshot(&w);
    let facts: Vec<Fact> = diff(&a, &mut b, &w).into_iter().map(|s| s.fact).collect();
    assert_eq!(
        facts
            .iter()
            .filter(|f| matches!(f, Fact::Sound { .. }))
            .count(),
        1,
        "{facts:?}"
    );
}
