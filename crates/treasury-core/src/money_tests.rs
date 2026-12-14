use super::*;

#[test]
fn three_decimal_currencies_keep_their_decimals() {
    assert_eq!(parse_amount("1.234", "KWD").unwrap(), 1_234);
    assert_eq!(parse_amount("12.345", "BHD").unwrap(), 12_345);
    // In 2-decimal currencies, "1.234" is still one thousand two hundred and thirty-four.
    assert_eq!(parse_amount("1.234", "BRL").unwrap(), 123_400);
}

#[test]
fn formats_pt_br() {
    assert_eq!(format_brl_style(123456, "BRL"), "R$ 1.234,56");
    assert_eq!(format_brl_style(-5, "BRL"), "−R$ 0,05");
    assert_eq!(format_brl_style(100000000, "USD"), "USD 1.000.000,00");
    assert_eq!(format_brl_style(1500, "JPY"), "JPY 1.500");
}

#[test]
fn parses_common_inputs() {
    assert_eq!(parse_amount("1.234,56", "BRL").unwrap(), 123456);
    assert_eq!(parse_amount("R$ 10", "BRL").unwrap(), 1000);
    assert_eq!(parse_amount("-1234,5", "BRL").unwrap(), -123450);
    assert_eq!(parse_amount("1234.56", "BRL").unwrap(), 123456);
    assert_eq!(parse_amount("1.234", "BRL").unwrap(), 123400);
    assert_eq!(parse_amount("(12,00)", "BRL").unwrap(), -1200);
    assert_eq!(parse_amount("−3,00", "BRL").unwrap(), -300);
    assert_eq!(parse_amount("50,00-", "BRL").unwrap(), -5000);
    assert!(parse_amount("abc", "BRL").is_err());
    assert!(parse_amount("1,234", "BRL").is_err());
    assert!(
        parse_amount("Débito", "BRL").is_err(),
        "non-ASCII text does not panic"
    );
    assert_eq!(parse_amount("USD10", "USD").unwrap(), 1000);
    assert_eq!(parse_amount("-R$ 40,90", "BRL").unwrap(), -4090);
    assert_eq!(parse_amount("R$ 1.365,00", "BRL").unwrap(), 136500);
    assert_eq!(parse_amount("-R$ 0,00", "BRL").unwrap(), 0);
}
