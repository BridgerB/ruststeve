//! The built fight post (config/post.toml, plan::post): the switch and the open side.

use plan::post::{PostRules, open_side};

#[test]
fn the_built_post_ships_off_with_room_for_a_nook() {
    let r = PostRules::parse(plan::post::POST_TOML).unwrap();
    assert!(!r.built, "off until a paired race from a spawner snapshot");
    assert!(
        r.max_blocks >= 7,
        "three sides at the feet and the head and a roof"
    );
}

#[test]
fn the_nook_opens_toward_the_spawner() {
    let sp = (10, 70, 20);
    assert_eq!(open_side((8, 70, 20), sp), (1, 0));
    assert_eq!(open_side((12, 70, 21), sp), (-1, 0));
    assert_eq!(open_side((10, 70, 18), sp), (0, 1));
    assert_eq!(open_side((11, 70, 22), sp), (0, -1));
    // A corner of the deck: x on the tie.
    assert_eq!(open_side((8, 70, 18), sp), (1, 0));
    assert_eq!(open_side((12, 70, 22), sp), (-1, 0));
}
