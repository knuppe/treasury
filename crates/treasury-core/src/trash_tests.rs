#[test]
fn moves_and_never_overwrites() {
    let dir = tempfile::tempdir().unwrap();
    let trash = dir.path().join("lixeira");
    for _ in 0..2 {
        let f = dir.path().join("cofre.db");
        std::fs::write(&f, b"x").unwrap();
        super::move_into(&f, &trash).unwrap();
        assert!(!f.exists());
    }
    assert!(trash.join("cofre.db").exists());
    assert!(trash.join("cofre (2).db").exists());
    assert!(super::move_into(&dir.path().join("nada.db"), &trash).is_err());
}
