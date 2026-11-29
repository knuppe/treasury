//! CSV of investment trades (`import::trade_csv`), through the dispatcher: detect → preview →
//! commit → undo, with made-up files in the shapes exchanges and brokers export.

use base64::Engine as _;
use serde_json::{Value, json};

use crate::api::Api;
use crate::paths::TreasuryPaths;

struct Env {
    _dir: tempfile::TempDir,
    api: Api,
    account: String,
}

fn setup() -> Env {
    let dir = tempfile::tempdir().unwrap();
    let paths = TreasuryPaths::with_root(dir.path().join(".treasury")).unwrap();
    let api = Api::new_unlocked_process(paths).unwrap();
    api.call(
        "vault.create",
        json!({"password": "senha-mestra-forte", "household_name": "Família", "members": ["Ana"]}),
    )
    .unwrap();
    let account = api
        .call(
            "accounts.create",
            json!({"name": "Corretora de cripto (exemplo)", "kind": "brokerage", "opening_date": "2026-01-01"}),
        )
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    Env {
        _dir: dir,
        api,
        account,
    }
}

fn file(name: &str, text: &str) -> Value {
    json!({
        "filename": name,
        "content_base64": base64::engine::general_purpose::STANDARD.encode(text.as_bytes()),
    })
}

impl Env {
    fn detect(&self, f: &Value) -> Value {
        self.api
            .call(
                "trade_csv.detect",
                json!({"file": f, "account_id": self.account, "country": "BR"}),
            )
            .unwrap()
    }

    fn args(&self, f: &Value) -> Value {
        json!({"file": f, "account_id": self.account, "mapping": self.detect(f)["mapping"]})
    }

    fn preview(&self, f: &Value) -> Value {
        self.api.call("trade_csv.preview", self.args(f)).unwrap()
    }

    fn commit(&self, f: &Value) -> Value {
        self.api.call("trade_csv.commit", self.args(f)).unwrap()
    }

    fn count(&self, sql: &str) -> i64 {
        self.api
            .with_session(|s, _| Ok(s.db.conn().query_row(sql, [], |r| r.get::<_, i64>(0))?))
            .unwrap()
    }

    fn text(&self, sql: &str) -> String {
        self.api
            .with_session(|s, _| Ok(s.db.conn().query_row(sql, [], |r| r.get::<_, String>(0))?))
            .unwrap()
    }

    fn sql(&self, sql: &str) {
        self.api
            .with_session(|s, _| Ok(s.db.conn().execute_batch(sql)?))
            .unwrap();
    }

    /// A daily close of an asset already registered, by its ticker.
    fn price(&self, ticker: &str, date: &str, close: &str) {
        let id = self.text(&format!("SELECT id FROM asset WHERE ticker = '{ticker}'"));
        self.sql(&format!(
            "INSERT INTO price (asset_id, date, close, source, fetched_at)
             VALUES ('{id}', '{date}', '{close}', 'manual', 'x')"
        ));
    }
}

fn row(preview: &Value, index: usize) -> &Value {
    preview["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["index"] == index)
        .unwrap()
}

/// A pair column, the unit glued to the numbers, fees in the crypto and in money.
const PAIRS: &str = "\
Date(UTC),Pair,Side,Price,Executed,Amount,Fee
2026-07-01 10:00:00,BTCBRL,BUY,300000,0.01BTC,3000BRL,0.00001BTC
2026-07-02 11:00:00,USDTBRL,BUY,5.50,1000USDT,5500BRL,5.5BRL
2026-07-03 12:00:00,ETHUSDT,BUY,2000,0.25ETH,500USDT,0.00025ETH
2026-07-04 09:30:00,BTCBRL,SELL,320000,0.005BTC,1600BRL,1.6BRL
";

#[test]
fn a_pair_file_becomes_purchases_sales_and_a_swap_once_there_is_a_quote() {
    let e = setup();
    let f = file("historico-de-ordens.csv", PAIRS);
    let d = e.detect(&f);
    assert_eq!(d["confidence"], "high", "{d}");
    assert_eq!(d["looks_like_trades"], true);
    let m = &d["mapping"];
    assert_eq!(
        (
            &m["date_column"],
            &m["pair_column"],
            &m["side_column"],
            &m["price_column"]
        ),
        (&json!("0"), &json!("1"), &json!("2"), &json!("3"))
    );
    // "Executed" is the quantity, so "Amount" is the total.
    assert_eq!(
        (&m["quantity_column"], &m["total_column"], &m["fee_column"]),
        (&json!("4"), &json!("5"), &json!("6"))
    );
    assert_eq!(m["assume_crypto"], true);
    assert_eq!(m["decimal_comma"], false);

    let p = e.preview(&f);
    // The purchase with the fee in the crypto: less quantity for the same money.
    let btc = row(&p, 0);
    assert_eq!(
        (&btc["action"], &btc["status"], &btc["creates_asset"]),
        (&json!("buy"), &json!("new"), &json!(true))
    );
    assert_eq!(btc["quantity"], "0.00999");
    assert_eq!(
        (&btc["total"], &btc["currency"]),
        (&json!(300_000), &json!("BRL"))
    );
    assert_eq!(btc["fees"], 0);
    // The fee in money is the trade's fee.
    let usdt = row(&p, 1);
    assert_eq!(
        (&usdt["quantity"], &usdt["fees"]),
        (&json!("1000"), &json!(550))
    );
    // A crypto quote is a swap, and with no quote in the app it waits.
    let swap = row(&p, 2);
    assert_eq!(
        (&swap["action"], &swap["status"]),
        (&json!("swap"), &json!("left_out"))
    );
    assert!(
        swap["reason"].as_str().unwrap().contains("cotação"),
        "{swap}"
    );
    let sale = row(&p, 3);
    assert_eq!(
        (&sale["action"], &sale["fees"]),
        (&json!("sell"), &json!(160))
    );
    assert_eq!(
        p["counts"],
        json!({"rows": 4, "new": 3, "duplicate": 0, "left_out": 1, "assets_created": 3})
    );
    assert_eq!(p["warnings"].as_array().unwrap().len(), 1);
    // The preview wrote nothing.
    assert_eq!(e.count("SELECT count(*) FROM trade"), 0);
    assert_eq!(e.count("SELECT count(*) FROM asset"), 0);

    let r = e.commit(&f);
    assert_eq!(r["counts"]["new"], 3);
    assert_eq!(e.count("SELECT count(*) FROM trade"), 3);
    // The three assets are registered as crypto, the swap's too (for the quotes).
    assert_eq!(
        e.count("SELECT count(*) FROM asset WHERE class = 'crypto' AND currency = 'BRL'"),
        3
    );
    assert_eq!(
        e.count("SELECT count(*) FROM trade t JOIN import_batch b ON b.id = t.import_id"),
        3
    );
    assert_eq!(e.count("SELECT count(*) FROM txn"), 0, "no cash by default");

    // With the quote of the day, the same file writes only the swap.
    e.price("USDT", "2026-07-03", "5.5");
    let p = e.preview(&f);
    assert_eq!(p["already_imported"], true);
    assert_eq!(
        p["counts"],
        json!({"rows": 4, "new": 1, "duplicate": 3, "left_out": 0, "assets_created": 0})
    );
    let swap = row(&p, 2);
    // 500 USDT given, the ether received less the fee charged in it, at 500 × R$ 5.50.
    assert_eq!(
        (&swap["asset"], &swap["quantity"]),
        (&json!("USDT"), &json!("500"))
    );
    assert_eq!(
        (&swap["counter_asset"], &swap["counter_quantity"]),
        (&json!("ETH"), &json!("0.24975"))
    );
    assert_eq!(
        (&swap["total"], &swap["currency"]),
        (&json!(275_000), &json!("BRL"))
    );
    e.commit(&f);
    assert_eq!(
        e.count("SELECT count(*) FROM trade WHERE kind = 'swap' AND link_id IS NOT NULL AND import_id IS NOT NULL"),
        2
    );
    // And a third import finds everything recorded: nothing written, no batch, no change set.
    assert_eq!(e.preview(&f)["counts"]["duplicate"], 4);
    let r = e.commit(&f);
    assert_eq!(
        (&r["change_set_id"], &r["batch_id"]),
        (&Value::Null, &Value::Null)
    );
    assert_eq!(e.count("SELECT count(*) FROM import_batch"), 2);
}

#[test]
fn a_market_column_of_plain_symbols_is_the_asset() {
    let e = setup();
    let f = file(
        "ordens.csv",
        "Date,Market,Side,Quantity,Price\n2026-07-01,BTC,buy,0.01,300000\n2026-07-01,BTC,buy,0.01,300000\n",
    );
    let d = e.detect(&f);
    assert_eq!(d["confidence"], "high", "{d}");
    let m = &d["mapping"];
    assert_eq!(
        (&m["asset_column"], &m["pair_column"]),
        (&json!("1"), &Value::Null)
    );
    // BTC is a symbol the app knows as crypto, so it is created without the switch.
    assert_eq!(m["assume_crypto"], false);
    let p = e.preview(&f);
    assert_eq!(p["counts"]["new"], 2);
    assert_eq!(row(&p, 0)["creates_asset"], true);
    assert_eq!(row(&p, 1)["creates_asset"], false);
}

/// Separate columns in Portuguese, `;`, decimal comma and an operation id.
const PORTUGUESE: &str = "\
Extrato de negociações;;;;;;;
Data;Operação;Ativo;Quantidade;Preço unitário;Valor total;Taxa;ID da ordem
01/07/2026;Compra;BTC;0,01000000;300.000,00;3.000,00;7,50;A-1
15/07/2026;Venda;BTC;0,00400000;310.000,00;1.240,00;3,10;A-2
";

#[test]
fn a_portuguese_file_with_comma_decimals_and_ids_imports_and_does_not_duplicate() {
    let e = setup();
    let f = file("negociacoes.csv", PORTUGUESE);
    let d = e.detect(&f);
    assert_eq!(d["confidence"], "high", "{d}");
    let m = &d["mapping"];
    assert_eq!(m["delimiter"], ";");
    assert_eq!(
        (&m["skip_rows"], &m["decimal_comma"]),
        (&json!(1), &json!(true))
    );
    assert_eq!(m["date_format"], "%d/%m/%Y");
    assert_eq!(
        (&m["asset_column"], &m["id_column"]),
        (&json!("2"), &json!("7"))
    );
    assert_eq!(d["remembered"], false);

    let p = e.preview(&f);
    let (buy, sale) = (row(&p, 0), row(&p, 1));
    assert_eq!(
        (&buy["date"], &buy["line"]),
        (&json!("2026-07-01"), &json!(3))
    );
    assert_eq!(
        (&buy["quantity"], &buy["price"]),
        (&json!("0.01"), &json!("300000"))
    );
    assert_eq!(
        (&buy["fees"], &buy["external_id"]),
        (&json!(750), &json!("A-1"))
    );
    assert_eq!(
        (&sale["action"], &sale["total"]),
        (&json!("sell"), &json!(124_000))
    );
    e.commit(&f);
    assert_eq!(
        e.count("SELECT count(*) FROM trade WHERE external_id IN ('A-1', 'A-2')"),
        2
    );

    // The same ids again are duplicates, and the mapping confirmed comes back for the account.
    assert_eq!(e.preview(&f)["counts"]["duplicate"], 2);
    let d = e.detect(&f);
    assert_eq!(
        (&d["remembered"], &d["confidence"]),
        (&json!(true), &json!("high"))
    );
    assert_eq!(d["mapping"]["asset_column"], "2");

    // Undoing the import takes the trades, the asset and the batch back.
    let change = e
        .api
        .call("changes.list", json!({"author_kind": "import"}))
        .unwrap();
    let id = change[0]["id"].as_str().unwrap().to_string();
    e.api.call("changes.undo", json!({"id": id})).unwrap();
    assert_eq!(e.count("SELECT count(*) FROM trade"), 0);
    assert_eq!(e.count("SELECT count(*) FROM asset"), 0);
    assert_eq!(e.count("SELECT count(*) FROM import_batch"), 0);
}

/// Deposits, withdrawals and received quantities in a "type" column.
const KINDS: &str = "\
Date,Type,Asset,Amount,Price,Total
2026-07-01,Deposit,BRL,1000,,
2026-07-02,Buy,BTC,0.01,300000,3000
2026-07-05,Staking reward,BTC,0.0001,,
2026-07-06,Withdraw,BTC,0.005,,
2026-07-07,Airdrop,BTC,0.0002,,60 BRL
2026-07-08,Convert,BTC,0.001,,
";

#[test]
fn deposits_and_withdrawals_are_left_out_and_rewards_enter_at_the_market_value() {
    let e = setup();
    e.api
        .call(
            "assets.create",
            json!({"ticker": "BTC", "name": "Bitcoin", "class": "crypto", "currency": "BRL"}),
        )
        .unwrap();
    e.price("BTC", "2026-07-04", "310000");
    let f = file("extrato.csv", KINDS);
    let d = e.detect(&f);
    assert_eq!(d["confidence"], "high", "{d}");
    // "Amount" is the quantity when no other column is.
    assert_eq!(d["mapping"]["quantity_column"], "3");
    let p = e.preview(&f);
    let reason = |i: usize| {
        row(&p, i)["reason"]
            .as_str()
            .unwrap_or_default()
            .to_string()
    };
    assert_eq!(row(&p, 0)["status"], "left_out");
    assert!(reason(0).contains("dinheiro"), "{}", reason(0));
    assert_eq!(row(&p, 1)["status"], "new");
    // The staking yield at the app's quote (R$ 310,000 the day before).
    let staking = row(&p, 2);
    assert_eq!(
        (
            &staking["action"],
            &staking["reward_kind"],
            &staking["total"]
        ),
        (&json!("reward"), &json!("staking"), &json!(3_100))
    );
    assert!(reason(3).contains("transferência"), "{}", reason(3));
    // The airdrop at the value the file gives.
    let airdrop = row(&p, 4);
    assert_eq!(
        (&airdrop["reward_kind"], &airdrop["total"]),
        (&json!("airdrop"), &json!(6_000))
    );
    assert!(reason(5).contains("não reconhecido"), "{}", reason(5));
    assert_eq!(p["counts"]["new"], 3);
    e.commit(&f);
    assert_eq!(
        e.count("SELECT count(*) FROM trade WHERE kind IN ('staking', 'airdrop') AND import_id IS NOT NULL"),
        2
    );
    assert_eq!(
        e.count("SELECT count(*) FROM income_event WHERE source = 'reward'"),
        2
    );
    assert_eq!(e.preview(&f)["counts"]["duplicate"], 3);
}

/// A broker's file: no pair, no crypto.
const STOCKS: &str = "\
Data,C/V,Código,Quantidade,Preço
03/08/2026,C,PETR4,100,\"38,50\"
03/08/2026,C,PETR4,100,\"38,50\"
04/08/2026,V,PETR4,40,\"39,10\"
05/08/2026,C,XPTO,10,\"1,00\"
";

#[test]
fn a_file_of_stock_trades_imports_as_ordinary_trades() {
    let e = setup();
    let f = file("ordens-executadas.csv", STOCKS);
    let d = e.detect(&f);
    assert_eq!(d["confidence"], "high", "{d}");
    assert_eq!(d["mapping"]["assume_crypto"], false);
    let p = e.preview(&f);
    let first = row(&p, 0);
    assert_eq!(
        (&first["action"], &first["total"]),
        (&json!("buy"), &json!(385_000))
    );
    assert!(
        first["reason"].as_str().unwrap().contains("confira"),
        "{first}"
    );
    // Two equal fills of a day are two operations.
    assert_eq!(row(&p, 1)["status"], "new");
    // An unknown code that is not a B3 code is not presumed to be anything.
    let unknown = row(&p, 3);
    assert_eq!(unknown["status"], "left_out");
    assert!(
        unknown["reason"].as_str().unwrap().contains("XPTO"),
        "{unknown}"
    );
    e.commit(&f);
    assert_eq!(
        e.text("SELECT class FROM asset WHERE ticker = 'PETR4'"),
        "stock_br"
    );
    assert_eq!(
        e.count("SELECT count(*) FROM trade WHERE kind = 'trade' AND side = 'buy'"),
        2
    );
    assert_eq!(e.count("SELECT count(*) FROM trade WHERE side = 'sell'"), 1);
    // The second import sees the two equal fills as recorded, not one.
    let again = e.preview(&f);
    assert_eq!(again["counts"]["duplicate"], 3);
    assert_eq!(again["counts"]["new"], 0);
}

#[test]
fn a_row_priced_in_reais_for_an_asset_quoted_in_dollars_keeps_its_value() {
    let e = setup();
    e.api
        .call(
            "assets.create",
            json!({"ticker": "BTC", "name": "Bitcoin", "class": "crypto", "currency": "USD"}),
        )
        .unwrap();
    let f = file(
        "ordens.csv",
        "Date,Pair,Side,Executed,Amount\n2026-07-01,BTC/BRL,buy,0.01,3000\n",
    );
    // Without the dollar of the day the row waits, with the reason.
    let p = e.preview(&f);
    assert_eq!(row(&p, 0)["status"], "left_out");
    assert!(
        row(&p, 0)["reason"].as_str().unwrap().contains("câmbio"),
        "{p}"
    );
    e.sql(
        "INSERT INTO fx_rate (id, date, base, quote, rate, source, fetched_at, created_at, updated_at)
         VALUES ('fx1', '2026-01-02', 'USD', 'BRL', '5', 'manual', 'x', 'x', 'x')",
    );
    let p = e.preview(&f);
    let r = row(&p, 0);
    // R$ 3,000 at R$ 5 per dollar: US$ 60,000 a coin, US$ 600 in all.
    assert_eq!(
        (&r["price"], &r["total"], &r["currency"]),
        (&json!("60000"), &json!(60_000), &json!("USD"))
    );
    e.commit(&f);
    assert_eq!(e.text("SELECT fx_rate FROM trade"), "5");
}

#[test]
fn a_file_with_no_recognizable_columns_asks_for_them() {
    let e = setup();
    let f = file("qualquer.csv", "a,b,c\n2026-07-01,x,1\n2026-07-02,y,2\n");
    let d = e.detect(&f);
    assert_eq!(d["confidence"], "low");
    assert_eq!(d["looks_like_trades"], false);
    assert!(
        d["missing"]
            .as_array()
            .unwrap()
            .iter()
            .any(|m| m == "quantity")
    );
    let err = e
        .api
        .call(
            "trade_csv.preview",
            json!({"file": f, "account_id": e.account, "mapping": {"has_header": true, "decimal_comma": true}}),
        )
        .unwrap_err();
    assert!(err.message().contains("data"), "{}", err.message());
}

#[test]
fn the_import_window_tells_a_trades_file_from_a_bank_statement() {
    let sniff = |name: &str, bytes: &[u8]| {
        super::sniff::sniff(&super::sniff::SniffArgs {
            filename: name.into(),
            content_base64: base64::engine::general_purpose::STANDARD.encode(bytes),
        })
        .unwrap()
    };
    // (A file with the B3 report's own headers, like `STOCKS`, goes to the B3 importer.)
    let broker = "Date,Side,Ticker,Quantity,Price\n2026-08-03,buy,XPTO,100,38.50\n";
    for text in [PAIRS, PORTUGUESE, KINDS, broker] {
        let s = sniff("arquivo.csv", text.as_bytes());
        assert_eq!(s.kind, super::sniff::FileKind::TradesCsv, "{text}");
        assert_eq!(s.format.as_deref(), Some("csv"));
    }
    for bank in [
        &include_bytes!("fixtures/nubank_conta.csv")[..],
        &include_bytes!("fixtures/inter.csv")[..],
        &include_bytes!("fixtures/c6.csv")[..],
        &include_bytes!("fixtures/itau_latin1.csv")[..],
        &include_bytes!("fixtures/nubank_cartao.csv")[..],
    ] {
        assert_eq!(
            sniff("extrato.csv", bank).kind,
            super::sniff::FileKind::Statement
        );
    }
}
