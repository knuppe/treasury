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
