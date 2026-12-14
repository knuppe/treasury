use super::*;

fn seen(name: &str, size: u64, t: u64) -> Seen {
    Seen {
        name: name.into(),
        size,
        modified: Some(SystemTime::UNIX_EPOCH + Duration::from_secs(t)),
    }
}

fn names(v: Vec<Seen>) -> Vec<String> {
    v.into_iter().map(|s| s.name).collect()
}

#[test]
fn candidates_skip_partial_hidden_and_other_formats() {
    for ok in [
        "extrato.ofx",
        "Fatura.QFX",
        "nubank.csv",
        "nota 123.pdf",
        "export.txt",
        "negociacao.xlsx",
        "foto.jpg",
        "comprovante.PNG",
        "IMG_0001.HEIC",
    ] {
        assert!(candidate(ok), "{ok}");
    }
    for no in [
        "extrato.ofx.crdownload",
        "nota.pdf.part",
        "nota.pdf.download",
        "x.opdownload",
        ".DS_Store",
        ".extrato.ofx",
        "~$planilha.xlsx",
        "foto.jpg.crdownload",
        "setup.dmg",
        "semextensao",
        ".ofx",
    ] {
        assert!(!candidate(no), "{no}");
    }
}

#[test]
fn only_new_files_after_the_size_settles() {
    let mut w = Watcher::default();
    // What was already in the folder never becomes a notice.
    assert!(w.observe(vec![seen("antigo.ofx", 10, 1)]).is_empty());
    assert!(w.observe(vec![seen("antigo.ofx", 10, 1)]).is_empty());
    // Download in progress: it grows, then stays the same for two reads.
    let mut listing = vec![seen("antigo.ofx", 10, 1), seen("novo.ofx", 100, 2)];
    assert!(w.observe(listing.clone()).is_empty(), "first read");
    listing[1] = seen("novo.ofx", 200, 3);
    assert!(w.observe(listing.clone()).is_empty(), "still growing");
    assert_eq!(names(w.observe(listing.clone())), ["novo.ofx"]);
    // Notified only once.
    assert!(w.observe(listing.clone()).is_empty());
    // Deleted and downloaded again: notified again.
    assert!(w.observe(vec![seen("antigo.ofx", 10, 1)]).is_empty());
    assert!(w.observe(listing.clone()).is_empty());
    assert_eq!(names(w.observe(listing)), ["novo.ofx"]);
}

#[test]
fn ignores_empty_huge_and_partial_files() {
    let mut w = Watcher::default();
    w.observe(vec![]);
    let listing = vec![
        seen("vazio.csv", 0, 1),
        seen("enorme.pdf", MAX_BYTES + 1, 1),
        seen("nota.pdf.crdownload", 50, 1),
        seen(".oculto.ofx", 50, 1),
    ];
    for _ in 0..4 {
        assert!(w.observe(listing.clone()).is_empty());
    }
    // The partial file becomes the final file (renamed by the browser): now it counts.
    let done = vec![seen("nota.pdf", 50, 2)];
    assert!(w.observe(done.clone()).is_empty());
    assert_eq!(names(w.observe(done)), ["nota.pdf"]);
}

#[test]
fn several_files_together() {
    let mut w = Watcher::default();
    w.observe(vec![]);
    let listing = vec![seen("a.ofx", 5, 1), seen("b.csv", 6, 1)];
    assert!(w.observe(listing.clone()).is_empty());
    let mut got = names(w.observe(listing));
    got.sort();
    assert_eq!(got, ["a.ofx", "b.csv"]);
}

#[test]
fn read_only_inside_the_watched_folder() {
    let base = std::env::temp_dir().join(format!(
        "treasury-downloads-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let dir = base.join("Downloads");
    let sub = dir.join("pasta");
    std::fs::create_dir_all(&sub).unwrap();
    std::fs::write(dir.join("extrato.ofx"), b"OFX").unwrap();
    std::fs::write(dir.join("setup.dmg"), b"DMG").unwrap();
    std::fs::write(sub.join("dentro.ofx"), b"OFX").unwrap();
    std::fs::write(base.join("fora.ofx"), b"OFX").unwrap();
    let canon = dir.canonicalize().unwrap();
    assert!(validate(&canon, &dir.join("extrato.ofx")).is_ok());
    let no = |p: PathBuf| validate(&canon, &p).unwrap_err().code;
    assert_eq!(no(dir.join("setup.dmg")), "forbidden");
    assert_eq!(no(sub.join("dentro.ofx")), "forbidden");
    assert_eq!(no(dir.join("..").join("fora.ofx")), "forbidden");
    assert_eq!(no(dir.join("nao-existe.ofx")), "not_found");
    #[cfg(unix)]
    {
        // Shortcut inside Downloads pointing outside: refused.
        std::os::unix::fs::symlink(base.join("fora.ofx"), dir.join("atalho.ofx")).unwrap();
        assert_eq!(no(dir.join("atalho.ofx")), "forbidden");
    }
    let _ = std::fs::remove_dir_all(&base);
}
