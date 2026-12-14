use super::checked_target;

#[test]
fn only_the_interface_languages_are_targets() {
    for ok in ["pt-BR", "pt-PT", "es"] {
        assert!(checked_target(ok).is_ok(), "{ok}");
    }
    for bad in ["en", "pt", "fr", "", "pt-BR\0"] {
        assert!(checked_target(bad).is_err(), "{bad}");
    }
}
