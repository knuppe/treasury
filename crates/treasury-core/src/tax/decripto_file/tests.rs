//! The DeCripto file against lines written by hand from the field tables of the Receita's
//! layout manual (version 1.01), and against the manual's own examples where the app writes the
//! same fields.

use rusqlite::params;

use super::*;
use crate::changes::{Author, record};
use crate::storage::Db;
use crate::vault::KDF_TEST;

const EXCHANGE: &str = "Exchange Lá Fora Ltd|https://www.exchangelafora.example|KY";
const PLATFORM: &str = "8|BR||||Troca Livre DEX";
const BROKER: &str = "2|BR|11222333000181||Corretora Brasil S.A.|";

/// A vault with a Brazilian exchange with CNPJ (`br`), a Brazilian account with no institution
/// (`nocnpj`), an exchange abroad in dollars (`ex`), two own wallets (`wallet`, with a
/// decentralized platform recorded, and `cold`, with none), bitcoin, ether and a dollar
/// stablecoin quoted in dollars, and the dollar at R$ 5.00 in July and August 2026.
fn db() -> (tempfile::TempDir, Db) {
    let dir = tempfile::tempdir().unwrap();
    let mut db = Db::create(&dir.path().join("t.db"), "s", KDF_TEST).unwrap();
    record(db.conn_mut(), &Author::system("t"), "seed", |tx| {
        crate::household::seed(tx, "Família", "BRL", &["Ana".into()])?;
        tx.execute(
            "INSERT INTO institution (id, name, kind, cnpj, website, created_at, updated_at)
             VALUES ('ibr', 'Corretora Brasil S.A.', 'broker', '11.222.333/0001-81', NULL, 'x', 'x'),
                    ('iex', 'Exchange Lá Fora Ltd', 'broker', NULL,
                     'https://www.exchangelafora.example', 'x', 'x')",
            [],
        )?;
        for (id, name, currency, institution) in [
            ("br", "Conta Brasil", "BRL", Some("ibr")),
            ("nocnpj", "Conta sem instituição", "BRL", None),
            ("ex", "Conta Exterior", "USD", Some("iex")),
            ("wallet", "Carteira própria", "USD", None),
            ("cold", "Carteira fria", "USD", None),
        ] {
            tx.execute(
                "INSERT INTO account (id, name, kind, currency, institution_id, opening_date,
                                      created_at, updated_at)
                 VALUES (?1, ?2, 'brokerage', ?3, ?4, '2024-01-01', 'x', 'x')",
                params![id, name, currency, institution],
            )?;
        }
        for (id, ticker) in [("btc", "BTC"), ("eth", "ETH"), ("usdc", "USDC-USD")] {
            tx.execute(
                "INSERT INTO asset (id, ticker, name, class, currency, created_at, updated_at)
                 VALUES (?1, ?2, ?2, 'crypto', 'USD', 'x', 'x')",
                params![id, ticker],
            )?;
        }
        for (i, date) in ["2026-07-01", "2026-08-01"].iter().enumerate() {
            tx.execute(
                "INSERT INTO fx_rate (id, base, quote, date, rate, source, fetched_at, created_at, updated_at)
                 VALUES (?1, 'USD', 'BRL', ?2, '5', 'bcb_ptax_venda', 'x', 'x', 'x')",
                params![format!("fx{i}"), date],
            )?;
        }
        Ok(())
    })
    .unwrap();
    for (account, place) in [
        ("br", CryptoPlace::Brazil),
        ("nocnpj", CryptoPlace::Brazil),
        ("ex", CryptoPlace::Abroad),
        ("wallet", CryptoPlace::SelfCustody),
        ("cold", CryptoPlace::SelfCustody),
    ] {
        engine::set_crypto_custody(db.conn(), account, Some(place)).unwrap();
    }
    set(&db, "ex", None, None, Some("ky"), None);
    set(&db, "wallet", None, None, None, Some("Troca Livre DEX"));
    (dir, db)
}

fn set(
    db: &Db,
    account: &str,
    name: Option<&str>,
    url: Option<&str>,
    country: Option<&str>,
    platform: Option<&str>,
) {
    set_provider(
        db.conn(),
        &SetDecriptoProviderArgs {
            account_id: account.into(),
            name: name.map(String::from),
            url: url.map(String::from),
            country: country.map(String::from),
            platform: platform.map(String::from),
        },
    )
    .unwrap();
}

/// A trade row with its kind and link, written as stored. Rows in the accounts in reais carry
/// their price in reais; the others, in dollars.
#[allow(clippy::too_many_arguments)]
fn trade(
    db: &Db,
    id: &str,
    asset: &str,
    account: &str,
    date: &str,
    side: &str,
    quantity: &str,
    price: &str,
    kind: &str,
    link: Option<&str>,
) {
    let currency = if account == "br" || account == "nocnpj" {
        "BRL"
    } else {
        "USD"
    };
    db.conn()
        .execute(
            "INSERT INTO trade (id, asset_id, account_id, date, side, quantity, price, fees, currency,
                                kind, link_id, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 0, ?8, ?9, ?10, ?1, 'x')",
            params![id, asset, account, date, side, quantity, price, currency, kind, link],
        )
        .unwrap();
}

fn fees(db: &Db, id: &str, cents: i64) {
    db.conn()
        .execute(
            "UPDATE trade SET fees = ?2 WHERE id = ?1",
            params![id, cents],
        )
        .unwrap();
}

fn file(files: &DecriptoFiles, layout: DecriptoLayout) -> Vec<&str> {
    files
        .files
        .iter()
        .find(|f| f.layout == layout)
        .map(|f| f.content.split_terminator("\r\n").collect())
        .unwrap_or_default()
}

fn reasons(files: &DecriptoFiles) -> Vec<(&str, DecriptoSkipReason)> {
    files
        .skipped
        .iter()
        .map(|s| (s.trade_id.as_str(), s.reason))
        .collect()
}

#[test]
fn fields_follow_the_manual_formats() {
    // Section 2.3.4: DDMMAAAA, no separators.
    assert_eq!(date_field("2026-07-29"), "29072026");
    // Section 2.3.3: comma for the decimals, no thousands separator, two decimals in money.
    assert_eq!(money_field(50_087_415, VALUE_MAX).unwrap(), "500874,15");
    assert_eq!(money_field(3_000, VALUE_MAX).unwrap(), "30,00");
    assert_eq!(money_field(5, FEES_MAX).unwrap(), "0,05");
    // The size counts the comma: 15 characters fit, 16 do not.
    assert_eq!(
        money_field(99_999_999_999_999, VALUE_MAX).unwrap(),
        "999999999999,99"
    );
    assert_eq!(
        money_field(999_999_999_999_999, VALUE_MAX),
        Err(DecriptoSkipReason::TooLong)
    );
    assert_eq!(
        money_field(10_000_000_000, FEES_MAX),
        Err(DecriptoSkipReason::TooLong)
    );
    // Quantities as in the manual's examples: the decimals that exist, at least two, at most
    // ten.
    for (stored, field) in [
        ("90503.5498632", "90503,5498632"),
        ("2000.38725641", "2000,38725641"),
        ("145000", "145000,00"),
        ("7000.0", "7000,00"),
        ("0.5", "0,50"),
        ("2.1234567890", "2,123456789"),
        ("0.00000000015", "0,0000000002"),
        ("100000000.859742031", "100000000,859742031"),
    ] {
        assert_eq!(quantity_field(stored).unwrap(), field, "{stored}");
    }
    assert_eq!(quantity_field("0"), Err(DecriptoSkipReason::NoValue));
    assert_eq!(
        quantity_field("1234567890123456789.1234567891"),
        Err(DecriptoSkipReason::TooLong)
    );
    // The symbol is the ticker without the quote currency, in upper case, up to ten characters.
    assert_eq!(symbol_field(Some("usdc-usd")).unwrap(), "USDC");
    assert_eq!(symbol_field(Some("BTC/BRL")).unwrap(), "BTC");
    assert_eq!(symbol_field(None), Err(DecriptoSkipReason::NoSymbol));
    assert_eq!(
        symbol_field(Some("ABCDEFGHIJK")),
        Err(DecriptoSkipReason::TooLong)
    );
    // Text never carries the separator or control characters; names are cut to the field.
    assert_eq!(
        clean(" Corretora | do\tExterior \n"),
        "Corretora do Exterior"
    );
    assert_eq!(cut(&"x".repeat(70), PROVIDER_NAME_MAX).len(), 60);
}

fn operation(
    kind: DecriptoKind,
    place: CryptoPlace,
    date: &str,
    ticker: &str,
    quantity: &str,
    value: i64,
    fees: i64,
) -> DecriptoOperation {
    DecriptoOperation {
        trade_id: "t".into(),
        date: date.into(),
        kind,
        kind_label: String::new(),
        account_id: "acc".into(),
        account: "Conta".into(),
        place,
        asset_id: "a".into(),
        ticker: Some(ticker.into()),
        asset_name: ticker.into(),
        quantity: quantity.into(),
        received_ticker: None,
        received_asset_name: None,
        received_quantity: None,
        counterpart: None,
        value,
        fees,
        missing_value: false,
    }
}

fn context(place: CryptoPlace, name: &str, url: &str, country: &str, platform: &str) -> Context {
    let provider = DecriptoProvider {
        account_id: "acc".into(),
        account: "Conta".into(),
        place,
        name: name.into(),
        url: Some(url.into()).filter(|u: &String| !u.is_empty()),
        country: Some(country.into()).filter(|c: &String| !c.is_empty()),
        platform: Some(platform.into()).filter(|p: &String| !p.is_empty()),
        ready: true,
    };
    Context {
        places: [("acc".to_string(), place)].into_iter().collect(),
        providers: [("acc".to_string(), provider)].into_iter().collect(),
    }
}

/// The examples of section 5 of the manual (operations through a provider abroad).
#[test]
fn the_manual_examples_of_a_provider_abroad_come_out_the_same() {
    use DecriptoKind as K;
    let abroad = CryptoPlace::Abroad;
    let line = |cx: &Context, op: &DecriptoOperation| {
        provider_record(cx, op)
            .unwrap()
            .line()
            .trim_end()
            .to_string()
    };
    // 5.2, record 0110.
    let cx = context(
        abroad,
        "PengujianCrypton Exchange",
        "http://www.pengujiancrypton.com.id",
        "ID",
        "",
    );
    let op = operation(
        K::Purchase,
        abroad,
        "2026-07-29",
        "TUSD",
        "90503.5498632",
        50_087_415,
        42_378,
    );
    assert_eq!(
        line(&cx, &op),
        "0110|29072026|I|500874,15|423,78|TUSD|90503,5498632|PengujianCrypton Exchange|http://www.pengujiancrypton.com.id|ID"
    );
    // 5.4, record 0210: the crypto received comes before the one given.
    let mut swap = operation(
        K::Swap,
        abroad,
        "2026-07-03",
        "SOYCOIN",
        "505.36",
        8_024_623,
        8_025,
    );
    swap.received_ticker = Some("FLATCOIN".into());
    swap.received_quantity = Some("2.897301".into());
    assert_eq!(
        line(&cx, &swap),
        "0210|03072026|II|80246,23|80,25|FLATCOIN|2,897301|SOYCOIN|505,36||PengujianCrypton Exchange|http://www.pengujiancrypton.com.id|ID"
    );
    // 5.3, record 0120.
    let cx = context(
        abroad,
        "TestareCrypton Exchange",
        "http://www.testarecrypton.com.ro",
        "RO",
        "",
    );
    let op = operation(
        K::Sale,
        abroad,
        "2026-07-29",
        "UNI",
        "2000.38725641",
        6_001_589,
        19_870,
    );
    assert_eq!(
        line(&cx, &op),
        "0120|29072026|I|60015,89|198,70|UNI|2000,38725641|TestareCrypton Exchange|http://www.testarecrypton.com.ro|RO"
    );
    // 5.8, record 0650. The manual's example leaves the valuation criterion empty; the app
    // says the value came from a quote (code 2 of TipoAvaliacaoAlternativa).
    let cx = context(
        abroad,
        "Testcrypton Exchange",
        "http://www.testcrypton.com.tr",
        "TR",
        "",
    );
    let op = operation(
        K::TransferToOwnWallet,
        abroad,
        "2026-07-31",
        "SOL",
        "200.15673492",
        14_005_886,
        58_090,
    );
    assert_eq!(
        line(&cx, &op),
        "0650|31072026|VI|140058,86|580,90|SOL|200,15673492|2|Testcrypton Exchange|http://www.testcrypton.com.tr|TR"
    );
    // 5.5 and 5.6, records 0350 and 0450: same fields as the examples, with the app's own
    // transfer types (5 from a provider, 1 to a provider).
    let cx = context(
        abroad,
        "EnsayoCrypton Exchange",
        "http://www.ensayocrypton.com.mx",
        "MX",
        "",
    );
    let op = operation(
        K::TransferFromProvider,
        abroad,
        "2026-07-27",
        "LINK",
        "2500.23645870",
        25_000_056,
        12_182,
    );
    assert_eq!(
        line(&cx, &op),
        "0350|27072026|III|5|250000,56|121,82|LINK|2500,2364587|2|EnsayoCrypton Exchange|http://www.ensayocrypton.com.mx|MX"
    );
    let op = operation(
        K::TransferToProvider,
        abroad,
        "2026-07-29",
        "DOGE",
        "40423.4176852",
        4_086_327,
        33_379,
    );
    assert_eq!(
        line(&cx, &op),
        "0450|29072026|IV|1|40863,27|333,79|DOGE|40423,4176852|2|EnsayoCrypton Exchange|http://www.ensayocrypton.com.mx|MX"
    );
}

/// The examples of section 6 of the manual (no provider), in the cases the app can write: a
/// decentralized platform and a company identified by CNPJ.
#[test]
fn the_manual_examples_with_no_provider_come_out_the_same() {
    use DecriptoKind as K;
    let own = CryptoPlace::SelfCustody;
    let cx = context(own, "", "", "", "Commodity Swap DeFi");
    // 6.4, record 0210 with a decentralized platform (TipoNI 8, country BR, only the platform's
    // name). The example's valuation criterion (4) is not one the app uses in a swap.
    let mut swap = operation(
        K::Swap,
        own,
        "2026-07-12",
        "COCOACOIN",
        "2.123456789",
        3_889_531,
        14_791,
    );
    swap.received_ticker = Some("USDT".into());
    swap.received_quantity = Some("7000".into());
    assert_eq!(
        wallet_record(&cx, &swap, None).unwrap().line(),
        "0210|12072026|II|38895,31|147,91|USDT|7000,00|COCOACOIN|2,123456789||8|BR||||Commodity Swap DeFi\r\n"
    );
    // 6.6, record 0450 to a company with CNPJ (the manual's example, with the transfer type
    // 1, to a service provider).
    let other = Other {
        account_id: "broker".into(),
        party: AccountParty {
            name: "Conta".into(),
            institution: Some("Lojas Wavelet Stablecoin Ltda".into()),
            cnpj: Some("11111111000100".into()),
            website: None,
        },
    };
    let op = operation(
        K::TransferToProvider,
        own,
        "2026-07-22",
        "DAI",
        "24125.35",
        13_056_457,
        19_538,
    );
    assert_eq!(
        wallet_record(&cx, &op, Some(&other)).unwrap().line(),
        "0450|22072026|IV|1|130564,57|195,38|DAI|24125,35|2|2|BR|11111111000100||Lojas Wavelet Stablecoin Ltda|\r\n"
    );
    // 6.2, record 0110: a purchase through the platform ends with an empty name and the
    // platform (thirteen fields).
    let op = operation(
        K::Purchase,
        own,
        "2026-07-01",
        "USDC",
        "145000",
        78_058_064,
        108_987,
    );
    let line = wallet_record(&cx, &op, None).unwrap().line();
    assert_eq!(
        line,
        "0110|01072026|I|780580,64|1089,87|USDC|145000,00|8|BR||||Commodity Swap DeFi\r\n"
    );
    assert_eq!(line.trim_end().split('|').count(), 13);
}

#[test]
fn a_month_at_a_provider_abroad_becomes_the_section_5_file() {
    let (_d, db) = db();
    trade(
        &db,
        "t1",
        "btc",
        "ex",
        "2026-08-04",
        "buy",
        "0.04",
        "100000",
        "trade",
        None,
    );
    fees(&db, "t1", 1_000);
    trade(
        &db,
        "t2",
        "eth",
        "ex",
        "2026-08-05",
        "sell",
        "0.5",
        "4000",
        "trade",
        None,
    );
    // Swap: 0.01 BTC (US$ 1,000) for 0.25 ETH.
    trade(
        &db,
        "s1",
        "btc",
        "ex",
        "2026-08-06",
        "sell",
        "0.01",
        "100000",
        "swap",
        Some("L1"),
    );
    trade(
        &db,
        "s2",
        "eth",
        "ex",
        "2026-08-06",
        "buy",
        "0.25",
        "4000",
        "swap",
        Some("L1"),
    );
    trade(
        &db,
        "r1",
        "eth",
        "ex",
        "2026-08-07",
        "buy",
        "0.002",
        "4000",
        "staking",
        None,
    );
    // To the own wallet, from the Brazilian exchange and back to it.
    trade(
        &db,
        "x1",
        "btc",
        "ex",
        "2026-08-08",
        "sell",
        "0.01",
        "90000",
        "transfer",
        Some("L2"),
    );
    trade(
        &db,
        "x2",
        "btc",
        "wallet",
        "2026-08-08",
        "buy",
        "0.01",
        "90000",
        "transfer",
        Some("L2"),
    );
    trade(
        &db,
        "y1",
        "btc",
        "br",
        "2026-08-09",
        "sell",
        "0.02",
        "450000",
        "transfer",
        Some("L3"),
    );
    trade(
        &db,
        "y2",
        "btc",
        "ex",
        "2026-08-09",
        "buy",
        "0.02",
        "90000",
        "transfer",
        Some("L3"),
    );
    trade(
        &db,
        "z1",
        "btc",
        "ex",
        "2026-08-10",
        "sell",
        "0.03",
        "90000",
        "transfer",
        Some("L4"),
    );
    trade(
        &db,
        "z2",
        "btc",
        "br",
        "2026-08-10",
        "buy",
        "0.03",
        "450000",
        "transfer",
        Some("L4"),
    );

    let files = build(db.conn(), None, "2026-08").unwrap();
    assert_eq!(files.layout_version, "1.01");
    assert_eq!(files.skipped, vec![]);
    assert_eq!(files.files.len(), 1);
    let f = &files.files[0];
    assert_eq!(f.layout, DecriptoLayout::ProviderAbroad);
    assert_eq!(f.file_name, "decripto-2026-08-prestadora-exterior.txt");
    assert_eq!(f.lines, 7);
    assert!(f.content.ends_with("\r\n"));
    assert_eq!(f.content.matches("\r\n").count(), 7);
    assert_eq!(f.content.matches('\n').count(), 7, "no bare line feed");
    // Records by type, as in the manual's table, each type by date.
    assert_eq!(
        file(&files, DecriptoLayout::ProviderAbroad),
        vec![
            format!("0110|04082026|I|20000,00|50,00|BTC|0,04|{EXCHANGE}"),
            format!("0120|05082026|I|10000,00||ETH|0,50|{EXCHANGE}"),
            format!("0210|06082026|II|5000,00||ETH|0,25|BTC|0,01||{EXCHANGE}"),
            format!("0350|07082026|III|2|40,00||ETH|0,002|2|{EXCHANGE}"),
            format!("0350|09082026|III|5|9000,00||BTC|0,02|2|{EXCHANGE}"),
            format!("0450|10082026|IV|1|13500,00||BTC|0,03|2|{EXCHANGE}"),
            format!("0650|08082026|VI|4500,00||BTC|0,01|2|{EXCHANGE}"),
        ]
    );
}

#[test]
fn a_month_in_an_own_wallet_becomes_the_section_6_file() {
    let (_d, db) = db();
    trade(
        &db,
        "w1",
        "eth",
        "wallet",
        "2026-07-02",
        "buy",
        "2",
        "3000",
        "trade",
        None,
    );
    trade(
        &db,
        "w2",
        "eth",
        "wallet",
        "2026-07-03",
        "sell",
        "1",
        "3200",
        "trade",
        None,
    );
    fees(&db, "w2", 500);
    // Swap: 0.5 ETH (US$ 1,500) for 1,500 USDC.
    trade(
        &db,
        "w3",
        "eth",
        "wallet",
        "2026-07-04",
        "sell",
        "0.5",
        "3000",
        "swap",
        Some("L1"),
    );
    trade(
        &db,
        "w4",
        "usdc",
        "wallet",
        "2026-07-04",
        "buy",
        "1500",
        "1",
        "swap",
        Some("L1"),
    );
    trade(
        &db,
        "w5",
        "usdc",
        "wallet",
        "2026-07-05",
        "buy",
        "100",
        "1",
        "airdrop",
        None,
    );
    // To the Brazilian exchange and back from it: the other party is the exchange, by CNPJ.
    trade(
        &db,
        "w6",
        "btc",
        "wallet",
        "2026-07-06",
        "sell",
        "0.1",
        "100000",
        "transfer",
        Some("L2"),
    );
    trade(
        &db,
        "w7",
        "btc",
        "br",
        "2026-07-06",
        "buy",
        "0.1",
        "500000",
        "transfer",
        Some("L2"),
    );
    trade(
        &db,
        "w8",
        "btc",
        "br",
        "2026-07-07",
        "sell",
        "0.05",
        "500000",
        "transfer",
        Some("L3"),
    );
    trade(
        &db,
        "w9",
        "btc",
        "wallet",
        "2026-07-07",
        "buy",
        "0.05",
        "100000",
        "transfer",
        Some("L3"),
    );

    let files = build(db.conn(), None, "2026-07").unwrap();
    assert_eq!(files.skipped, vec![]);
    assert_eq!(files.files.len(), 1);
    assert_eq!(
        files.files[0].file_name,
        "decripto-2026-07-sem-prestadora.txt"
    );
    assert_eq!(
        file(&files, DecriptoLayout::NoProvider),
        vec![
            format!("0110|02072026|I|30000,00||ETH|2,00|{PLATFORM}"),
            format!("0120|03072026|I|16000,00|25,00|ETH|1,00|{PLATFORM}"),
            format!("0210|04072026|II|7500,00||USDC|1500,00|ETH|0,50||{PLATFORM}"),
            format!("0350|05072026|III|1|500,00||USDC|100,00|2|{PLATFORM}"),
            format!("0350|07072026|III|5|25000,00||BTC|0,05|2|{BROKER}"),
            format!("0450|06072026|IV|1|50000,00||BTC|0,10|2|{BROKER}"),
        ]
    );
}

#[test]
fn what_cannot_be_written_is_left_out_with_the_reason() {
    use DecriptoSkipReason as R;
    let (_d, db) = db();
    // Own wallet with no platform recorded: the other party is not known.
    trade(
        &db,
        "c1",
        "eth",
        "cold",
        "2026-08-03",
        "buy",
        "1",
        "3000",
        "trade",
        None,
    );
    // Between two own wallets: the record would need the holder's CPF.
    trade(
        &db,
        "o1",
        "btc",
        "wallet",
        "2026-08-04",
        "sell",
        "0.1",
        "100000",
        "transfer",
        Some("L1"),
    );
    trade(
        &db,
        "o2",
        "btc",
        "cold",
        "2026-08-04",
        "buy",
        "0.1",
        "100000",
        "transfer",
        Some("L1"),
    );
    // Transfers with no other side recorded.
    trade(
        &db,
        "u1",
        "btc",
        "wallet",
        "2026-08-05",
        "sell",
        "0.1",
        "100000",
        "transfer",
        None,
    );
    trade(
        &db,
        "u2",
        "btc",
        "wallet",
        "2026-08-06",
        "buy",
        "0.1",
        "100000",
        "transfer",
        None,
    );
    // To a Brazilian account whose institution has no CNPJ.
    trade(
        &db,
        "n1",
        "btc",
        "wallet",
        "2026-08-07",
        "sell",
        "0.1",
        "100000",
        "transfer",
        Some("L2"),
    );
    trade(
        &db,
        "n2",
        "btc",
        "nocnpj",
        "2026-08-07",
        "buy",
        "0.1",
        "500000",
        "transfer",
        Some("L2"),
    );
    // An asset with no ticker, at the exchange abroad.
    db.conn()
        .execute(
            "INSERT INTO asset (id, ticker, name, class, currency, created_at, updated_at)
             VALUES ('nameless', NULL, 'Token sem ticker', 'crypto', 'USD', 'x', 'x')",
            [],
        )
        .unwrap();
    trade(
        &db,
        "k1",
        "nameless",
        "ex",
        "2026-08-08",
        "buy",
        "10",
        "2",
        "trade",
        None,
    );
    // From the own wallet to the exchange abroad: written as the arrival there (section 5).
    trade(
        &db,
        "a1",
        "btc",
        "wallet",
        "2026-08-09",
        "sell",
        "0.2",
        "100000",
        "transfer",
        Some("L3"),
    );
    trade(
        &db,
        "a2",
        "btc",
        "ex",
        "2026-08-09",
        "buy",
        "0.2",
        "100000",
        "transfer",
        Some("L3"),
    );

    let files = build(db.conn(), None, "2026-08").unwrap();
    assert_eq!(
        reasons(&files),
        [
            ("c1", R::Counterparty),
            ("o1", R::OwnWallets),
            ("u1", R::UnknownParty),
            ("u2", R::UnknownParty),
            ("n1", R::InstitutionCnpj),
            ("k1", R::NoSymbol),
        ]
    );
    let first = &files.skipped[0];
    assert_eq!(
        (
            first.account.as_str(),
            first.asset.as_str(),
            first.date.as_str()
        ),
        ("Carteira fria", "ETH", "2026-08-03")
    );
    assert_eq!(first.kind_label, "Compra");
    assert!(first.reason_label.contains("plataforma descentralizada"));
    assert_eq!(files.files.len(), 1);
    assert_eq!(
        file(&files, DecriptoLayout::ProviderAbroad),
        vec![format!(
            "0350|09082026|III|8|100000,00||BTC|0,20|2|{EXCHANGE}"
        )]
    );

    // Without the country, nothing of the exchange abroad can be written.
    set(&db, "ex", None, None, None, None);
    let files = build(db.conn(), None, "2026-08").unwrap();
    assert!(files.files.is_empty());
    assert!(reasons(&files).contains(&("a1", R::ProviderData)));
    assert!(reasons(&files).contains(&("k1", R::ProviderData)));
}

#[test]
fn an_operation_with_no_exchange_rate_stays_out() {
    let (_d, db) = db();
    db.conn()
        .execute(
            "INSERT INTO account (id, name, kind, currency, opening_date, created_at, updated_at)
             VALUES ('eur', 'Conta em euro', 'brokerage', 'EUR', '2024-01-01', 'x', 'x')",
            [],
        )
        .unwrap();
    engine::set_crypto_custody(db.conn(), "eur", Some(CryptoPlace::Abroad)).unwrap();
    set(
        &db,
        "eur",
        Some("Bolsa Europa"),
        Some("https://bolsa.example"),
        Some("PT"),
        None,
    );
    db.conn()
        .execute(
            "INSERT INTO trade (id, asset_id, account_id, date, side, quantity, price, fees, currency,
                                kind, created_at, updated_at)
             VALUES ('e1', 'btc', 'eur', '2026-08-03', 'buy', '0.1', '90000', 0, 'EUR', 'trade', 'x', 'x')",
            [],
        )
        .unwrap();
    let files = build(db.conn(), None, "2026-08").unwrap();
    assert!(files.files.is_empty());
    assert_eq!(reasons(&files), [("e1", DecriptoSkipReason::NoValue)]);
}

#[test]
fn the_account_data_has_defaults_and_is_checked() {
    let (_d, db) = db();
    trade(
        &db,
        "t1",
        "btc",
        "ex",
        "2026-08-04",
        "buy",
        "0.04",
        "100000",
        "trade",
        None,
    );
    trade(
        &db,
        "t2",
        "btc",
        "wallet",
        "2026-08-04",
        "buy",
        "0.04",
        "100000",
        "trade",
        None,
    );
    trade(
        &db,
        "t3",
        "btc",
        "cold",
        "2026-08-04",
        "buy",
        "0.04",
        "100000",
        "trade",
        None,
    );
    trade(
        &db,
        "t4",
        "btc",
        "br",
        "2026-08-04",
        "buy",
        "0.04",
        "500000",
        "trade",
        None,
    );
    let list = providers(db.conn()).unwrap();
    // Only the accounts with crypto outside a Brazilian provider.
    let ids: Vec<&str> = list.iter().map(|p| p.account_id.as_str()).collect();
    assert_eq!(ids, ["cold", "wallet", "ex"]);
    let of = |list: &[DecriptoProvider], id: &str| {
        list.iter().find(|p| p.account_id == id).unwrap().clone()
    };
    // Name and address come from the account's institution; the country was recorded.
    let ex = of(&list, "ex");
    assert_eq!(ex.name, "Exchange Lá Fora Ltd");
    assert_eq!(
        ex.url.as_deref(),
        Some("https://www.exchangelafora.example")
    );
    assert_eq!(ex.country.as_deref(), Some("KY"));
    assert!(ex.ready);
    let wallet = of(&list, "wallet");
    assert_eq!(wallet.platform.as_deref(), Some("Troca Livre DEX"));
    assert!(wallet.ready);
    // With no institution, the name is the account's, and the wallet has no platform yet.
    let cold = of(&list, "cold");
    assert_eq!((cold.name.as_str(), cold.ready), ("Carteira fria", false));

    // What the person records wins; the separator never gets into a name.
    set(
        &db,
        "ex",
        Some("Bolsa | Global"),
        Some("https://global.example"),
        Some("us"),
        None,
    );
    let ex = of(&providers(db.conn()).unwrap(), "ex");
    assert_eq!(
        (ex.name.as_str(), ex.url.as_deref(), ex.country.as_deref()),
        ("Bolsa Global", Some("https://global.example"), Some("US"))
    );
    // Emptying every field goes back to the defaults (and the country is gone).
    set(&db, "ex", None, None, None, None);
    let ex = of(&providers(db.conn()).unwrap(), "ex");
    assert_eq!(
        (ex.name.as_str(), ex.ready),
        ("Exchange Lá Fora Ltd", false)
    );

    let bad = |url: Option<&str>, country: Option<&str>| {
        set_provider(
            db.conn(),
            &SetDecriptoProviderArgs {
                account_id: "ex".into(),
                name: None,
                url: url.map(String::from),
                country: country.map(String::from),
                platform: None,
            },
        )
    };
    assert!(bad(None, Some("Estados Unidos")).is_err());
    assert!(bad(None, Some("U1")).is_err());
    assert!(bad(Some(&format!("https://{}.example", "x".repeat(80))), None).is_err());
    assert!(bad(Some("https://com espaço.example"), None).is_err());
}

#[test]
fn the_file_only_exists_from_july_2026() {
    let (_d, db) = db();
    assert!(build(db.conn(), None, "2026-06").is_err());
    assert!(build(db.conn(), None, "2026-13").is_err());
    let empty = build(db.conn(), None, "2026-07").unwrap();
    assert!(empty.files.is_empty() && empty.skipped.is_empty());
}

#[test]
fn the_commands_keep_the_account_data_and_save_the_file() {
    use crate::api::Api;
    use crate::paths::TreasuryPaths;
    use serde_json::json;
    let dir = tempfile::tempdir().unwrap();
    let api = Api::new_unlocked_process(TreasuryPaths::with_root(dir.path().join(".t")).unwrap())
        .unwrap();
    api.call(
        "vault.create",
        json!({"password": "senha-mestra-forte", "household_name": "F", "members": ["Ana"]}),
    )
    .unwrap();
    let id = |v: serde_json::Value| v["id"].as_str().unwrap().to_string();
    let acc = id(api
        .call(
            "accounts.create",
            json!({"name": "Corretora de fora", "kind": "brokerage"}),
        )
        .unwrap());
    let btc = id(api
        .call(
            "assets.create",
            json!({"ticker": "BTC", "name": "Bitcoin", "class": "crypto", "currency": "BRL"}),
        )
        .unwrap());
    api.call(
        "portfolio.create_trade",
        json!({"asset_id": btc, "account_id": acc, "date": "2026-08-10", "side": "buy",
               "quantity": "0.1", "price": "400000", "cash_movement": false}),
    )
    .unwrap();
    api.call(
        "tax.set_crypto_custody",
        json!({"account_id": acc, "place": "abroad"}),
    )
    .unwrap();

    // Before the provider's data: the operation is listed as left out.
    let files = api
        .call("tax.decripto_file", json!({"month": "2026-08"}))
        .unwrap();
    assert_eq!(files["files"].as_array().unwrap().len(), 0);
    assert_eq!(files["skipped"][0]["reason"], "provider_data");

    let list = api
        .call(
            "tax.set_decripto_provider",
            json!({"account_id": acc, "url": "https://fora.example", "country": "pt"}),
        )
        .unwrap();
    assert_eq!(list[0]["name"], "Corretora de fora");
    assert_eq!(list[0]["country"], "PT");
    assert_eq!(list[0]["ready"], true);
    assert_eq!(api.call("tax.decripto_providers", json!({})).unwrap(), list);
    assert!(
        api.call(
            "tax.set_decripto_provider",
            json!({"account_id": "nao-existe", "country": "PT"}),
        )
        .is_err()
    );

    let files = api
        .call("tax.decripto_file", json!({"month": "2026-08"}))
        .unwrap();
    let line = "0110|10082026|I|40000,00||BTC|0,10|Corretora de fora|https://fora.example|PT\r\n";
    assert_eq!(files["files"][0]["layout"], "provider_abroad");
    assert_eq!(files["files"][0]["content"], line);
    assert_eq!(files["layout_version"], "1.01");

    // Saved where the person chose, as plain text.
    let out = dir.path().join("decripto.txt");
    let saved = api
        .call(
            "tax.save_decripto_file",
            json!({"month": "2026-08", "layout": "provider_abroad", "path": out}),
        )
        .unwrap();
    assert_eq!(saved["lines"], 1);
    assert_eq!(saved["bytes"], line.len());
    assert_eq!(std::fs::read_to_string(&out).unwrap(), line);
    // No operations in the other layout, a month before the rule and a folder of the app.
    for args in [
        json!({"month": "2026-08", "layout": "no_provider", "path": out}),
        json!({"month": "2026-06", "layout": "provider_abroad", "path": out}),
        json!({"month": "2026-08", "layout": "provider_abroad",
               "path": dir.path().join(".t").join("decripto.txt")}),
    ] {
        assert!(api.call("tax.save_decripto_file", args).is_err());
    }
}
