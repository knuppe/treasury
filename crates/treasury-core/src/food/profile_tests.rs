use super::*;

#[test]
fn profiles_by_country() {
    let br = of("br");
    assert_eq!(
        (br.tax, br.item_tax, br.units),
        (TaxAtTill::Included, ItemTax::Estimated, Units::Metric)
    );
    assert!(br.high_in);
    let us = of("US");
    assert_eq!(
        (us.tax, us.item_tax, us.units),
        (TaxAtTill::Added, ItemTax::Printed, Units::Us)
    );
    assert_eq!(us.words, ["en"]);
    // Canada: tax added at the end, but metric.
    assert_eq!(
        (of("CA").tax, of("CA").units),
        (TaxAtTill::Added, Units::Metric)
    );
    // Country not in the list: the generic one.
    let jp = of("JP");
    assert_eq!((jp.tax, jp.item_tax), (TaxAtTill::Included, ItemTax::None));
    assert!(jp.official_series.is_empty() && jp.reader.is_none());
}
