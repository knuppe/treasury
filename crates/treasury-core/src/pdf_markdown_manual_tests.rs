#[test]
#[ignore]
fn converts_the_pdfs_of_a_folder() {
    let Ok(dir) = std::env::var("PDF_MD_DIR") else {
        return;
    };
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.extension().and_then(|x| x.to_str()) != Some("pdf") {
            continue;
        }
        let bytes = std::fs::read(&p).unwrap();
        let t = std::time::Instant::now();
        let d = super::markdown(&bytes, None).unwrap();
        let md = d.markdown();
        println!(
            "{} · {:?} · {} chars · {:?} · texto corrido em {:?}",
            p.display(),
            d.engine,
            md.len(),
            t.elapsed(),
            d.plain_pages
        );
        std::fs::write(p.with_extension("treasury.md"), md).unwrap();
    }
}
