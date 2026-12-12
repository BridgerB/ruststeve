//! fx-stall (#342): a stairs task with a window left open closes it first (race 48629294167's
//! rs-l00-b00: the smelt's furnace window, id 10, menu 14, stayed open and no stair block showed).

use world::World;

fn world() -> World {
    let mut w = World::new();
    w.body = Some(physics::Body {
        pos: [0.5, 64.0, 0.5],
        on_ground: true,
        ..physics::Body::default()
    });
    w
}

#[test]
fn a_stairs_closes_a_window_left_open_and_says_so() {
    let mut w = world();
    w.window = Some(world::Window {
        id: 10,
        menu: 14,
        size: 39,
        ..world::Window::default()
    });
    let mut p = plan::Plan::new(plan::Aim::Table);
    p.task = plan::Task::Stairs(Box::new(plan::stairs::Stairs::up((1, 0), 0)));
    w.ticks = 100;
    let _ = p.step(&w);
    let acts = p.take_acts();
    assert!(acts.contains(&world::Act::CloseWindow), "{acts:?}");
    assert!(
        p.events
            .iter()
            .any(|e| e.what == "stairs: a window left open closed"),
        "{:#?}",
        p.events
    );
    // The window gone: no close, the stairs goes on.
    w.window = None;
    w.ticks = 101;
    let _ = p.step(&w);
    assert!(
        !p.take_acts().contains(&world::Act::CloseWindow),
        "closed only while one is open"
    );
}
