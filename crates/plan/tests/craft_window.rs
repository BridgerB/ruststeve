//! A craft in the hands with a window left open closes it first (the three-arm armour race, arm
//! C: runs 51017267567's rs-l03-b00 and 51020823148's rs-l00-b00 ended "stuck" on 12 crafts of
//! planks, "TooManyClicks", begun the tick a smelt stalled). The stairs' close (#342), for a craft.

use std::sync::Arc;

use world::World;

fn goal_table() -> Arc<plan::make::Table> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let goals: plan::make::Goals = toml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    Arc::new(plan::make::Table::new(&goals).unwrap())
}

fn world() -> World {
    let mut w = World::new();
    w.body = Some(physics::Body {
        pos: [0.5, 64.0, 0.5],
        on_ground: true,
        ..physics::Body::default()
    });
    w
}

fn furnace() -> world::Window {
    world::Window {
        id: 10,
        menu: 14,
        size: 39,
        ..world::Window::default()
    }
}

#[test]
fn a_hand_craft_closes_a_window_left_open_and_says_so() {
    let mut w = world();
    w.window = Some(furnace());
    let recipe = plan::barter::recipe("oak_planks").unwrap();
    let mut p = plan::Plan::with_table(plan::Aim::Race, goal_table());
    p.task = plan::Task::Craft(plan::craft::Craft::new(recipe, 0));
    w.ticks = 100;
    let _ = p.step(&w);
    let acts = p.take_acts();
    assert!(acts.contains(&world::Act::CloseWindow), "{acts:?}");
    assert!(
        p.events
            .iter()
            .any(|e| e.what == "craft: a window left open closed"),
        "{:#?}",
        p.events
    );
}

#[test]
fn a_craft_at_a_table_keeps_its_window() {
    let mut w = world();
    w.window = Some(furnace());
    let recipe = plan::barter::recipe("oak_planks").unwrap();
    let mut p = plan::Plan::with_table(plan::Aim::Race, goal_table());
    p.task = plan::Task::Craft(plan::craft::Craft::at_table(recipe, (1, 64, 0), 0));
    w.ticks = 100;
    let _ = p.step(&w);
    assert!(
        !p.events
            .iter()
            .any(|e| e.what == "craft: a window left open closed"),
        "{:#?}",
        p.events
    );
}
