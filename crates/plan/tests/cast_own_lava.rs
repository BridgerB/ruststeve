//! The cast's own lava is no breach (docs/problems/lean-gate.md wall 12): `cast::breach` over
//! the lava seen in a cast's footprint. The shape is rs-l03-b10's of race 51204588125 at tick
//! 43,280: out of water 92 ops in, back with a bucket, its last pour still a source in the
//! frame cell (28, -52, 92) and flowing over the room's cells beside and under it.

use plan::cast::breach;

const OWN: [(i32, i32, i32); 2] = [(28, -52, 92), (28, -51, 92)];

#[test]
fn lava_flowing_from_the_own_unquenched_pour_is_no_breach() {
    let lava = [
        ((28, -52, 92), true),
        ((27, -52, 92), false),
        ((27, -53, 92), false),
        ((27, -54, 92), false),
        ((26, -54, 93), false),
    ];
    assert!(!breach(&lava, &OWN));
}

#[test]
fn lava_in_the_room_with_no_own_pour_is_a_breach() {
    // A dig let lava in: it flows in the room and no own cell holds a source.
    assert!(breach(&[((27, -53, 92), false)], &OWN));
    // The own cell holds only a flow (the pour is spent): still a breach.
    assert!(breach(
        &[((28, -52, 92), false), ((27, -53, 92), false)],
        &OWN
    ));
}

#[test]
fn a_source_outside_the_own_cells_is_a_breach_whatever_is_poured() {
    let lava = [((28, -52, 92), true), ((27, -53, 93), true)];
    assert!(breach(&lava, &OWN));
}

#[test]
fn lava_only_in_the_own_cells_or_none_is_no_breach() {
    assert!(!breach(&[((28, -52, 92), true)], &OWN));
    assert!(!breach(&[], &OWN));
}

#[test]
fn what_flowed_from_the_own_pour_is_let_be_after_its_source_is_gone() {
    use plan::cast::breach_at;
    // The source quenched: the flows it left are in cells seen as its spread, and die away.
    let spread = [(27, -52, 92), (27, -53, 92)];
    let left = [((27, -52, 92), false), ((27, -53, 92), false)];
    assert_eq!(breach_at(&left, &OWN, &spread), None);
    // Lava in a cell never seen as the spread is a breach, and is named.
    let more = [((27, -53, 92), false), ((26, -54, 95), false)];
    assert_eq!(breach_at(&more, &OWN, &spread), Some((26, -54, 95)));
    // A source in a spread cell is a breach: the own pour never leaves a source there.
    assert_eq!(
        breach_at(&[((27, -53, 92), true)], &OWN, &spread),
        Some((27, -53, 92))
    );
}
