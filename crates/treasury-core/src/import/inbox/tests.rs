use super::*;

fn conn() -> (tempfile::TempDir, crate::storage::Db) {
    let dir = tempfile::tempdir().unwrap();
    let db =
        crate::storage::Db::create(&dir.path().join("t.db"), "s", crate::vault::KDF_TEST).unwrap();
    (dir, db)
}

const OFX: &str = "OFXHEADER:100\nDATA:OFXSGML\n<OFX><BANKMSGSRSV1><STMTTRNRS><STMTRS><CURDEF>BRL\
        <BANKACCTFROM><BANKID>0260<ACCTID>12345</BANKACCTFROM><BANKTRANLIST>\
        <STMTTRN><TRNTYPE>DEBIT<DTPOSTED>20261001<TRNAMT>-10.00<FITID>A1<MEMO>PADARIA EXEMPLO\
        </STMTTRN></BANKTRANLIST></STMTRS></STMTTRNRS></BANKMSGSRSV1></OFX>";

#[test]
fn files_in_the_folder_become_items_once_and_leave_the_folder() {
    let (_d, db) = conn();
    let inbox = tempfile::tempdir().unwrap();
    let later = SystemTime::now() + Duration::from_secs(10);
    std::fs::write(inbox.path().join("extrato.ofx"), OFX).unwrap();
    std::fs::write(inbox.path().join("copia.ofx"), OFX).unwrap();
    std::fs::write(inbox.path().join("lista.bin"), b"\x00\x01\x02 nada").unwrap();
    std::fs::write(inbox.path().join("baixando.pdf.crdownload"), b"%PDF").unwrap();
    std::fs::write(inbox.path().join(".oculto"), b"x").unwrap();
    let r = scan_folder(db.conn(), inbox.path(), later).unwrap();
    // The same content twice becomes a single item.
    assert_eq!((r.added.len(), r.duplicates), (2, 1));
    let ofx = r.added.iter().find(|i| i.filename == "copia.ofx").unwrap();
    assert_eq!(
        (ofx.detected_kind, ofx.status),
        (FileKind::Statement, InboxStatus::Pending)
    );
    // Unknown type: stored as unrecognized, without breaking the read.
    let bin = r.added.iter().find(|i| i.filename == "lista.bin").unwrap();
    assert_eq!(bin.status, InboxStatus::Unrecognized);
    // The ones read left the folder; the partial and the hidden ones stayed.
    let mut left: Vec<String> = std::fs::read_dir(inbox.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
        .collect();
    left.sort();
    assert_eq!(left, [".oculto", "baixando.pdf.crdownload"]);
    // The stored content is the same as the file's.
    let f = file(db.conn(), &ofx.id).unwrap();
    let back = base64::engine::general_purpose::STANDARD
        .decode(f.content_base64)
        .unwrap();
    assert_eq!(back, OFX.as_bytes());
    // Copied again later: does not create another item.
    std::fs::write(inbox.path().join("de-novo.ofx"), OFX).unwrap();
    let r = scan_folder(db.conn(), inbox.path(), later).unwrap();
    assert_eq!((r.added.len(), r.duplicates), (0, 1));
    assert_eq!(list(db.conn(), &InboxListArgs::default()).unwrap().len(), 2);
    set_status(db.conn(), &ofx.id, InboxStatus::Imported).unwrap();
    assert_eq!(list(db.conn(), &InboxListArgs::default()).unwrap().len(), 1);
}

#[test]
fn cloud_placeholders_wait_for_the_next_read() {
    let (_d, db) = conn();
    let inbox = tempfile::tempdir().unwrap();
    let later = SystemTime::now() + Duration::from_secs(10);
    // iCloud stubs (hidden or not) and an empty file still syncing.
    std::fs::write(inbox.path().join(".gastos.txt.icloud"), b"bplist00").unwrap();
    std::fs::write(inbox.path().join("gastos.txt.icloud"), b"bplist00").unwrap();
    std::fs::write(inbox.path().join("foto.jpg"), b"").unwrap();
    let r = scan_folder(db.conn(), inbox.path(), later).unwrap();
    assert!(r.added.is_empty() && r.too_large.is_empty());
    assert_eq!(std::fs::read_dir(inbox.path()).unwrap().count(), 3);
    assert!(
        list(
            db.conn(),
            &InboxListArgs {
                include_done: Some(true)
            }
        )
        .unwrap()
        .is_empty()
    );
    // Once downloaded, the note enters and leaves the folder.
    std::fs::write(inbox.path().join("foto.jpg"), b"").unwrap();
    std::fs::write(inbox.path().join("gastos.txt"), "12,50 padaria\n").unwrap();
    let r = scan_folder(db.conn(), inbox.path(), later).unwrap();
    assert_eq!(r.added.len(), 1);
    assert_eq!(r.added[0].detected_kind, FileKind::QuickNote);
    assert!(!inbox.path().join("gastos.txt").exists());
}

#[test]
fn a_file_still_being_written_waits() {
    let (_d, db) = conn();
    let inbox = tempfile::tempdir().unwrap();
    std::fs::write(inbox.path().join("extrato.ofx"), OFX).unwrap();
    let r = scan_folder(db.conn(), inbox.path(), SystemTime::now()).unwrap();
    assert!(r.added.is_empty());
    assert!(inbox.path().join("extrato.ofx").exists());
    // A folder that does not exist is created.
    let fresh = inbox.path().join("nova");
    scan_folder(db.conn(), &fresh, SystemTime::now()).unwrap();
    assert!(fresh.is_dir());
}
