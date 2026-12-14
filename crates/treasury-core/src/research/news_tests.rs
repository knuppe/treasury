use super::*;
use crate::research::net::FetchResult;

/// Made-up feed in the format of portals (WordPress) and of an aggregator (with `<source>`).
const PORTAL: &str = r#"<?xml version="1.0"?><rss><channel><title>Portal</title>
<item><title><![CDATA[Exemplo Energia (EXEN3) anuncia dividendos]]></title>
<link>https://portal.exemplo.invalid/noticia-1</link>
<pubDate>Mon, 26 Oct 2026 18:30:00 -0300</pubDate>
<description><![CDATA[A companhia aprovou &amp; pagará…]]></description></item>
<item><title>Ibovespa fecha em alta</title><link>https://portal.exemplo.invalid/noticia-2</link>
<pubDate>Tue, 27 Oct 2026 10:00:00 -0300</pubDate>
<description>Destaque para a EXEMPLOENERGIA no fim do pregão.</description></item>
<item><title>Dólar cai</title><link>https://portal.exemplo.invalid/noticia-3</link></item>
</channel></rss>"#;
const AGGREGATOR: &str = r#"<rss><channel><item><title>EXEN3 sobe 5% - Jornal Exemplo</title>
<link>https://agregador.exemplo.invalid/abc</link><pubDate>Wed, 28 Oct 2026 09:00:00 GMT</pubDate>
<source url="https://jornal.exemplo.invalid">Jornal Exemplo</source></item></channel></rss>"#;

struct Fake;
impl Fetcher for Fake {
    fn get(&self, url: &str, _: Option<&super::super::net::FileMeta>, _: &str) -> FetchResult {
        assert!(
            !url.contains("google"),
            "the app does not query Google: {url}"
        );
        let body = if url.contains("infomoney") {
            PORTAL
        } else {
            return Err("fora do ar".into());
        };
        Ok(Fetched::Body {
            bytes: body.as_bytes().to_vec(),
            meta: Default::default(),
        })
    }
}

#[test]
fn parses_rss_and_filters_on_this_computer() {
    let items = parse_rss(PORTAL, "Portal");
    assert_eq!(items.len(), 3);
    assert_eq!(
        items[0].0.title,
        "Exemplo Energia (EXEN3) anuncia dividendos"
    );
    assert_eq!(items[0].0.date.as_deref(), Some("2026-10-26"));
    assert_eq!(items[0].1, "A companhia aprovou & pagará…");
    let t = terms(Some("EXEN3"), &["EXEMPLOENERGIA", "Exemplo Energia S.A."]);
    assert_eq!(t, vec!["exen3", "exemploenergia", "exemplo"]);
    assert!(mentions(&items[0].0.title, &items[0].1, &t));
    assert!(mentions(&items[1].0.title, &items[1].1, &t));
    assert!(!mentions(&items[2].0.title, &items[2].1, &t));
    let g = parse_rss(AGGREGATOR, "Agregador");
    assert_eq!(g[0].0.title, "EXEN3 sobe 5%");
    assert_eq!(g[0].0.source, "Jornal Exemplo");
}

#[test]
fn collects_from_the_sources_turned_on() {
    clear_cache();
    let v = collect(&Fake, Some("EXEN3"), &["EXEMPLOENERGIA"], true);
    assert_eq!(v.items.len(), 2);
    // Newest first.
    assert_eq!(v.items[0].date.as_deref(), Some("2026-10-27"));
    assert!(v.sources.iter().any(|s| s.source == "InfoMoney" && s.ok));
    assert!(
        v.sources
            .iter()
            .any(|s| !s.ok && s.error.as_deref() == Some("fora do ar"))
    );
    // The Google search goes only as a browser address, with the ticker and nothing else.
    assert_eq!(
        v.search_url.as_deref(),
        Some("https://news.google.com/search?q=EXEN3&hl=pt-BR&gl=BR&ceid=BR:pt-419")
    );
    // With the feeds off, no request.
    let v = collect(&Fake, Some("EXEN3"), &[], false);
    assert!(v.items.is_empty() && v.sources.is_empty() && !v.feeds_enabled);
    assert!(
        collect(&Fake, None, &["Exemplo"], false)
            .search_url
            .is_none()
    );
}
