use super::*;
use crate::i18n::{Locale, has_key, set_current};

#[test]
fn class_labels_and_errors_follow_the_locale() {
    for c in AssetClass::ALL {
        let key = format!("carteira-classe-{}", c.as_str().replace('_', "-"));
        for l in [Locale::PtBr, Locale::En, Locale::Es] {
            assert!(has_key(l, &key), "{l:?}: {key}");
        }
    }
    assert_eq!(AssetClass::StockUs.label(), "Ações nos EUA");
    set_current(Locale::En);
    assert_eq!(AssetClass::StockBr.label(), "Stocks");
    let e = AssetClass::parse("xyz").unwrap_err();
    assert_eq!(e.message(), "invalid asset class: xyz");
    set_current(Locale::PtBr);
}
