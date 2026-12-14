use super::*;

#[test]
fn any_two_of_three_rebuild_the_secret() {
    let secret: Vec<u8> = (0..32).map(|i| (i * 7 + 3) as u8).collect();
    let parts = split(&secret, 2, 3).unwrap();
    assert_eq!(parts.len(), 3);
    assert!(parts.iter().all(|p| p.starts_with("TRSP-")));
    for (a, b) in [(0, 1), (0, 2), (1, 2), (2, 0)] {
        let got = combine(&[parts[a].clone(), parts[b].clone()]).unwrap();
        assert_eq!(got.as_slice(), secret.as_slice());
    }
    assert_eq!(combine(&parts).unwrap().as_slice(), secret.as_slice());
    // Lowercase and without hyphens also work.
    let loose = parts[1].to_lowercase().replace('-', " ");
    assert_eq!(
        combine(&[parts[0].clone(), loose]).unwrap().as_slice(),
        secret.as_slice()
    );
}

#[test]
fn one_part_or_mixed_sets_are_refused() {
    let s1 = [1u8; 32];
    let s2 = [2u8; 32];
    let a = split(&s1, 2, 3).unwrap();
    let b = split(&s2, 2, 3).unwrap();
    assert!(combine(&[a[0].clone()]).is_err());
    assert!(combine(&[a[0].clone(), a[0].clone()]).is_err());
    assert!(combine(&[a[0].clone(), b[1].clone()]).is_err());
    // One changed character is detected.
    let mut bad: Vec<char> = a[1].chars().collect();
    let i = bad.len() - 9;
    bad[i] = if bad[i] == 'A' { 'B' } else { 'A' };
    assert!(combine(&[a[0].clone(), bad.into_iter().collect()]).is_err());
}

#[test]
fn three_of_five_also_works() {
    let secret = [9u8; 32];
    let p = split(&secret, 3, 5).unwrap();
    assert!(combine(&p[..2]).is_err());
    assert_eq!(combine(&p[1..4]).unwrap().as_slice(), &secret);
}
