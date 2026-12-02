//! `config/archery.toml` (issue 76, the jar's numbers for shooting mobs) parses, and the values
//! the plan leans on are the ones the jar gave (probes 46171938966 and 46173097642).

#[test]
fn archery_toml_parses_with_the_jar_values() {
    let t: toml::Table = toml::from_str(include_str!("../../../config/archery.toml")).unwrap();
    let f = |table: &str, key: &str| t[table][key].as_float().unwrap();
    let i = |table: &str, key: &str| t[table][key].as_integer().unwrap();
    let b = |table: &str, key: &str| t[table][key].as_bool().unwrap();
    assert_eq!(f("health", "blaze"), 20.0);
    assert_eq!(f("health", "ghast"), 10.0);
    assert_eq!(f("arrow", "base_damage"), 2.0);
    assert_eq!(i("arrow", "damage_at_launch"), 6);
    assert_eq!(i("arrow", "bow_durability"), 384);
    assert!(!b("enderman", "arrows_hurt"));
    assert!(!b("fireball", "arrow_returns_ghast_fireball"));
    assert!(b("fireball", "strike_returns_ghast_fireball"));
    assert_eq!(i("pickup", "despawn_ticks"), 1200);
    assert_eq!(f("loot", "equipment_drop_chance"), 0.085);
    assert!(b("motion", "motion_sent_for_mobs"));
}
