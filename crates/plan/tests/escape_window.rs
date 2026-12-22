//! An escape closes a window the task it cut left open (arm E's run 51096476077 rs-l00-b00: a
//! smelt cut in a pool, the furnace's window open, and 15 escapes whose notch dig never began
//! because every tool hold waits while a window is open). `escape::stray_window` says which.

use plan::escape::stray_window;
use world::World;

fn furnace() -> world::Window {
    world::Window {
        id: 17,
        menu: 14,
        size: 39,
        ..world::Window::default()
    }
}

#[test]
fn a_window_left_open_is_closed_on_a_quiet_tick() {
    let mut w = World::new();
    w.window = Some(furnace());
    assert_eq!(
        stray_window(&w, true, false).as_deref(),
        Some("window 17, menu 14")
    );
}

#[test]
fn not_with_the_switch_off_nor_while_the_escape_acts_nor_with_no_window() {
    let mut w = World::new();
    assert_eq!(stray_window(&w, true, false), None, "no window");
    w.window = Some(furnace());
    assert_eq!(stray_window(&w, false, false), None, "the switch off");
    assert_eq!(stray_window(&w, true, true), None, "the escape's own act");
}

#[test]
fn the_file_has_the_switch_on() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/goals.toml");
    let goals: plan::make::Goals = toml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let table = plan::make::Table::new(&goals).unwrap();
    assert!(table.survival.escape_closes_window);
}
