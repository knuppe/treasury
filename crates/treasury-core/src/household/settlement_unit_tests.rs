use super::*;

#[test]
fn allocation_adds_up_to_the_cent() {
    assert_eq!(allocate(100, &[1, 1]), [50, 50]);
    assert_eq!(allocate(101, &[1, 1]), [51, 50]);
    assert_eq!(allocate(100, &[1, 1, 1]), [34, 33, 33]);
    assert_eq!(allocate(1000, &[70, 30]), [700, 300]);
    assert_eq!(allocate(-101, &[1, 1]), [-51, -50]);
    assert_eq!(allocate(0, &[3, 1]), [0, 0]);
    assert_eq!(allocate(10, &[0, 0]), [0, 0]);
}

#[test]
fn hand_choices_override_the_category() {
    use EntryReason::*;
    assert_eq!(house_reason(true, None, None), Some(Category));
    assert_eq!(house_reason(true, Some("m"), Some("auto")), Some(Category));
    assert_eq!(house_reason(true, Some("m"), Some("manual")), None);
    assert_eq!(house_reason(true, None, Some("manual")), Some(Category));
    assert_eq!(house_reason(false, None, Some("manual")), Some(Family));
    assert_eq!(house_reason(false, None, None), None);
    assert_eq!(house_reason(false, Some("m"), Some("auto")), None);
}

#[test]
fn custom_shares_follow_the_typed_amounts_or_their_proportions() {
    let ps = vec!["a".to_string(), "b".to_string()];
    let typed: BTreeMap<Id, i64> = [("a".to_string(), 50), ("b".to_string(), 150)].into();
    assert_eq!(custom_shares(&typed, &ps, 200), Some(vec![50, 150]));
    // The expense changed since: same proportions, adding up to the cent.
    assert_eq!(custom_shares(&typed, &ps, 101), Some(vec![25, 76]));
    assert_eq!(custom_shares(&typed, &ps, -100), Some(vec![-25, -75]));
    // Someone with a part left the settlement: the month's split applies.
    let gone: BTreeMap<Id, i64> = [("c".to_string(), 200)].into();
    assert_eq!(custom_shares(&gone, &ps, 200), None);
    // Someone who left with nothing does not matter.
    let zero: BTreeMap<Id, i64> = [("a".to_string(), 200), ("c".to_string(), 0)].into();
    assert_eq!(custom_shares(&zero, &ps, 200), Some(vec![200, 0]));
}
