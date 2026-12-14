use std::io::Write;

use super::*;

fn xlsx_with(sheet: &str) -> Vec<u8> {
    let mut buf = Cursor::new(Vec::new());
    {
        let mut z = zip::ZipWriter::new(&mut buf);
        let o = zip::write::SimpleFileOptions::default();
        z.start_file("xl/worksheets/sheet1.xml", o).unwrap();
        z.write_all(sheet.as_bytes()).unwrap();
        z.finish().unwrap();
    }
    buf.into_inner()
}

#[test]
fn giant_sparse_sheets_are_refused_before_parsing() {
    let bomb = xlsx_with(
        r#"<sheetData><row r="1"><c r="A1"/></row><row r="1048576"><c r="XFD1048576"/></row></sheetData>"#,
    );
    let e = check_size(&bomb, "x.xlsx").unwrap_err().to_string();
    assert!(e.contains("grande demais"), "{e}");
    let ok = xlsx_with(r#"<sheetData><row r="1"><c r="A1"/><c r="T5000"/></row></sheetData>"#);
    assert!(check_size(&ok, "y.xlsx").is_ok());
}
