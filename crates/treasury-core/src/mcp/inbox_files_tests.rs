use super::*;

#[test]
fn only_paths_inside_the_allowed_folders() {
    let root = tempfile::tempdir().unwrap();
    let ok_dir = root.path().join("Inbox");
    std::fs::create_dir_all(&ok_dir).unwrap();
    std::fs::write(ok_dir.join("a.pdf"), b"%PDF").unwrap();
    std::fs::write(root.path().join("fora.pdf"), b"%PDF").unwrap();
    let roots = vec![ok_dir.clone()];
    assert!(allowed(&ok_dir.join("a.pdf"), &roots));
    assert!(!allowed(&root.path().join("fora.pdf"), &roots));
    // `..` does not escape the folder.
    assert!(!allowed(&ok_dir.join("../fora.pdf"), &roots));
    // The folder itself and what does not exist: no.
    assert!(!allowed(&ok_dir, &roots));
    assert!(!allowed(&ok_dir.join("nada.pdf"), &roots));
}
