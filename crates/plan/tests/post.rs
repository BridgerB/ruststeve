//! The built fight post (config/post.toml, plan::post): the switch and the open side.

use plan::post::{PostRules, open_side, open_side_of};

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

/// The firing run 50465009195: feet (314, 57, -131), the spawner at (315, 57, -132), and the
/// cell east of the feet a brick of the deck. The side left open is one that is open.
#[test]
fn the_open_side_is_a_side_that_is_open() {
    let (feet, sp) = ((314, 57, -131), (315, 57, -132));
    // All open: toward the spawner, x on the tie.
    assert_eq!(open_side_of(|_| true, feet, sp), (1, 0));
    // East shut at the feet: toward the spawner on the other axis.
    assert_eq!(open_side_of(|c| c != (315, 57, -131), feet, sp), (0, -1));
    // East shut at the head only: the same.
    assert_eq!(open_side_of(|c| c != (315, 58, -131), feet, sp), (0, -1));
    // East and north shut: away from the spawner, the second axis first.
    let shut = [(315, 57, -131), (314, 57, -132)];
    assert_eq!(open_side_of(|c| !shut.contains(&c), feet, sp), (0, 1));
    // Nothing open: the side toward the spawner, as before.
    assert_eq!(open_side_of(|_| false, feet, sp), (1, 0));
}

#[test]
fn the_heal_pocket_in_the_fight_ships_off_with_its_line_and_count() {
    let r = PostRules::parse(plan::post::POST_TOML).unwrap();
    assert!(
        !r.heal_fight,
        "off until a paired race from a spawner snapshot"
    );
    assert!(
        r.heal_below > 8,
        "over the rods-held line: the fight ends higher"
    );
    assert!(
        r.heal_below < r.heal_until,
        "it rests to above where it began"
    );
    assert!(
        r.heal_until >= 18,
        "at the engage line or over: a healed bot fights"
    );
    assert!(r.heal_pockets >= 3);
}

#[test]
fn a_pocket_begun_under_a_defend_ends_the_defend() {
    use plan::heal_pocket::defend_ends;
    use plan::make::Always;
    // Race 50477236282: a pocket begun inside a defend left the defend in hand with no row.
    assert!(defend_ends(true, Some(Always::Defend)));
    assert!(!defend_ends(false, Some(Always::Defend)));
    assert!(!defend_ends(true, Some(Always::Eat)));
    assert!(!defend_ends(true, Some(Always::Hunt)));
    assert!(!defend_ends(true, None));
}
