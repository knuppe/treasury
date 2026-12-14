use super::*;

#[test]
fn cleans_filenames_and_mime() {
    assert_eq!(
        clean_filename("../../etc/recibo.pdf").unwrap(),
        "recibo.pdf"
    );
    assert_eq!(clean_filename("C:\\x\\nota.jpg").unwrap(), "nota.jpg");
    assert!(clean_filename("pasta/").is_err());
    assert_eq!(clean_mime("").unwrap(), "application/octet-stream");
    assert_eq!(clean_mime("Image/JPEG").unwrap(), "image/jpeg");
    assert_eq!(
        clean_mime("text/plain; charset=utf-8").unwrap(),
        "text/plain; charset=utf-8"
    );
    assert!(clean_mime("nada").is_err());
    assert!(clean_mime("a/b c").is_err());
}
