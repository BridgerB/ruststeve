//! Issue 78: a fishing bobber's `add_entity` keeps its data, the angler's id; every other type
//! stays `AddEntity`.

use data::EntityKind;
use protocol::{S2c, State, decode};

#[test]
fn a_bobber_keeps_its_angler() {
    let p = S2c::AddFishingHook {
        id: 40,
        uuid: [2; 16],
        x: 1.5,
        y: 64.0,
        z: -2.5,
        velocity: [0.0; 3],
        owner: 7,
    };
    let (id, body) = p.encode().unwrap();
    assert_eq!(decode(State::Play, id, &body).unwrap(), p);
}

#[test]
fn another_type_stays_add_entity() {
    let p = S2c::AddEntity {
        id: 41,
        uuid: [3; 16],
        kind: EntityKind::Cow.id(),
        x: 1.5,
        y: 64.0,
        z: -2.5,
        velocity: [0.0; 3],
    };
    let (id, body) = p.encode().unwrap();
    assert_eq!(decode(State::Play, id, &body).unwrap(), p);
}
