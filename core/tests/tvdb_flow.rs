//! Matching against a mock TheTVDB server. Answers follow the shapes of the public API description.
use mediabot_core::{
    db::Db,
    matcher::{self, Mode, Services},
    model::*,
    provider::{Id, Provider},
    scan::media_file,
    template,
    tmdb::Tmdb,
    tvdb::Tvdb,
    CancellationToken, Error,
};
use serde_json::{json, Value};
use std::{path::Path, sync::Arc};
use wiremock::{
    matchers::{body_json, header, method, path, query_param},
    Mock, MockServer, ResponseTemplate,
};

fn files(n: &[&str]) -> Vec<MediaFile> {
    n.iter().map(|n| media_file(Path::new(n), 1)).collect()
}
async fn at(s: &MockServer, p: &str, q: &[(&str, &str)], v: Value) {
    let mut m = Mock::given(method("GET")).and(path(p)).and(header("authorization", "Bearer tok"));
    for (k, x) in q {
        m = m.and(query_param(*k, *x))
    }
    m.respond_with(ResponseTemplate::new(200).set_body_json(json!({"status": "success", "data": v}))).mount(s).await;
}
async fn login(s: &MockServer, body: Value) {
    Mock::given(method("POST"))
        .and(path("/login"))
        .and(body_json(body))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"status": "success", "data": {"token": "tok"}})))
        .mount(s)
        .await;
}
async fn setup() -> (MockServer, Arc<Db>, Arc<Tvdb>) {
    let s = MockServer::start().await;
    login(&s, json!({"apikey": "key"})).await;
    let db = Arc::new(Db::memory().unwrap());
    let t = Arc::new(Tvdb::new("key", "", db.clone(), Some(&s.uri())).unwrap());
    (s, db, t)
}
async fn run(t: &Arc<Tvdb>, db: &Db, f: &[MediaFile], lang: &str) -> Vec<MatchResult> {
    let get = |s| match s {
        Source::Tvdb => Ok(Provider::Tvdb(t.clone())),
        Source::Tmdb => Err(Error::NotConfigured("TMDB")),
    };
    let by = Services { movie: Source::Tvdb, tv: Source::Tvdb, strict: false, get: &get };
    matcher::match_files(&by, db, f, Mode::Auto, lang, &CancellationToken::new(), |_| {}).await.unwrap()
}
fn episode(season: u32, number: u32, name: &str, aired: &str) -> Value {
    json!({"id": 1, "seasonNumber": season, "number": number, "name": name, "aired": aired, "overview": null})
}
async fn office(s: &MockServer) {
    at(s, "/search", &[("type", "series")], json!([
        {"objectID": "series-73244", "tvdb_id": "73244", "type": "series", "name": "The Office (US)", "year": "2005", "country": "usa",
         "translations": {"hun": "Az Office", "eng": "The Office (US)"}, "aliases": ["The Office"], "image_url": "https://artworks.thetvdb.com/a.jpg"},
        {"objectID": "series-78107", "tvdb_id": "78107", "type": "series", "name": "The Office", "year": "2001", "country": "gbr"}
    ])).await;
    at(s, "/series/73244/extended", &[("meta", "translations")], json!({
        "id": 73244, "name": "The Office (US)", "year": "2005", "averageRuntime": 25, "image": "/banners/x.jpg",
        "genres": [{"name": "Comedy"}], "contentRatings": [{"name": "TV-14", "country": "usa"}],
        "remoteIds": [{"id": "tt0386676", "type": 2, "sourceName": "IMDB"}, {"id": "2316", "type": 12, "sourceName": "TheMovieDB.com"}],
        "translations": {"nameTranslations": [{"language": "hun", "name": "Hivatal", "isAlias": true}, {"language": "hun", "name": "Az Office"}],
                         "overviewTranslations": [{"language": "eng", "overview": "Paper."}]}
    })).await;
    let plain = vec![
        episode(0, 1, "Special", "2006-07-13"),
        episode(1, 1, "Pilot", "2005-03-24"),
        episode(1, 2, "Diversity Day", "2005-03-29"),
        episode(2, 1, "The Dundies", "2005-09-20"),
    ];
    at(s, "/series/73244/episodes/default", &[], json!({"series": {"id": 73244}, "episodes": plain})).await;
    at(s, "/series/73244/episodes/default/hun", &[], json!({"series": {"id": 73244, "episodes": [episode(1, 1, "Kezdet", ""), json!({"seasonNumber": 1, "number": 2, "name": null})]}})).await;
}

#[tokio::test]
async fn series_with_country_translations_and_ids() {
    let (s, db, t) = setup().await;
    office(&s).await;
    let f = files(&[
        "The Office US - 1x01.mkv",
        "The.Office.US.S01E02.mkv",
        "The.Office.US.2005.09.20.mkv",
        "The.Office.US.S09E99.mkv",
    ]);
    let r = run(&t, &db, &f, "hu-HU").await;
    let MatchResult::Matched { info, .. } = &r[0] else { panic!("{r:?}") };
    assert_eq!((info.source, info.id, info.tmdb_id, info.tvdb_id), (Source::Tvdb, 73244, Some(2316), Some(73244)));
    assert_eq!(
        (info.imdb_id.as_deref(), info.certification.as_deref(), info.runtime),
        (Some("tt0386676"), Some("TV-14"), Some(25))
    );
    assert_eq!(info.poster.as_deref(), Some("https://artworks.thetvdb.com/banners/x.jpg"));
    assert_eq!(info.overview, "Paper.", "no Hungarian text: English");
    let name = |i: usize| {
        let MatchResult::Matched { info, .. } = &r[i] else { panic!("{:?}", r[i]) };
        let v = template::vars(&f[i], Some(info), None, 1);
        template::compile("{n} ({y}) {s00e00} {t} {tvdbid} {tmdbid}").unwrap().render(&v).unwrap()
    };
    assert_eq!(name(0), "Az Office (2005) S01E01 Kezdet 73244 2316");
    assert_eq!(name(1), "Az Office (2005) S01E02 Diversity Day 73244 2316", "untranslated titles stay readable");
    assert_eq!(name(2), "Az Office (2005) S02E01 The Dundies 73244 2316");
    assert!(matches!(&r[3], MatchResult::Failed { error, .. } if error.contains("S09E99")));
    // everything is cached, so a second run needs no request at all
    let n = s.received_requests().await.unwrap().len();
    run(&t, &db, &f, "hu-HU").await;
    assert_eq!(s.received_requests().await.unwrap().len(), n);
}

#[tokio::test]
async fn long_series_come_in_pages() {
    let (s, _db, t) = setup().await;
    at(&s, "/series/5/extended", &[], json!({"id": 5, "name": "Long", "year": "1999"})).await;
    for p in 0..3 {
        let e: Vec<_> = (1..=500).map(|n| episode(p + 1, n, "x", "2000-01-01")).collect();
        let next = if p < 2 { json!(format!("?page={}", p + 1)) } else { Value::Null };
        Mock::given(path("/series/5/episodes/default"))
            .and(query_param("page", p.to_string()))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(json!({"data": {"episodes": e}, "links": {"next": next}})),
            )
            .mount(&s)
            .await;
    }
    let show = t.show(5, "en-US").await.unwrap();
    assert_eq!(show.seasons.iter().map(|x| x.0).collect::<Vec<_>>(), [1, 2, 3]);
    assert_eq!(t.season(5, 3, "en-US").await.unwrap().len(), 500, "a missing translation is not an error");
}

#[tokio::test]
async fn movie_without_a_doubled_year() {
    let (s, db, t) = setup().await;
    at(
        &s,
        "/search",
        &[("type", "movie"), ("year", "2010")],
        json!([{"tvdb_id": "113", "name": "Inception", "year": "2010", "translations": {"hun": "Eredet"}}]),
    )
    .await;
    at(&s, "/movies/113/extended", &[], json!({"id": 113, "name": "Inception (2010)", "year": "2010", "runtime": 148,
        "characters": [{"peopleType": "Actor", "personName": "A"}, {"peopleType": "Director", "personName": "Christopher Nolan"}],
        "translations": {"nameTranslations": [{"language": "hun", "name": "Eredet"}]}})).await;
    let r = run(&t, &db, &files(&["Inception.2010.mkv"]), "hu-HU").await;
    let MatchResult::Matched { info, .. } = &r[0] else { panic!("{r:?}") };
    assert_eq!((info.name.as_str(), info.original_name.as_str(), info.year), ("Eredet", "Inception", Some(2010)));
    assert_eq!(info.director.as_deref(), Some("Christopher Nolan"));
}

#[tokio::test]
async fn by_id_address_and_imdb() {
    let (s, _db, t) = setup().await;
    office(&s).await;
    let record = json!({"id": 73244, "name": "The Office (US)", "year": "2005"});
    at(&s, "/search/remoteid/tt0386676", &[], json!([{"episode": {"id": 9}}, {"series": record}])).await;
    at(&s, "/series/slug/the-office-us", &[], record.clone()).await;
    let p = Provider::Tvdb(t);
    for text in ["73244", "tvdb:73244", "tt0386676", "https://thetvdb.com/series/the-office-us"] {
        let r = Id::parse(text, true).unwrap().find(&p, Kind::Episode, "en-US").await.unwrap();
        assert_eq!(
            r.iter().map(|c| (c.source, c.id, c.kind)).collect::<Vec<_>>(),
            [(Source::Tvdb, 73244, Kind::Episode)],
            "{text}"
        );
    }
    assert!(Id::Number(1).find(&p, Kind::Movie, "en-US").await.unwrap().is_empty(), "unknown id: no result, no error");
}

#[tokio::test]
async fn pin_bad_key_and_expired_token() {
    let s = MockServer::start().await;
    login(&s, json!({"apikey": "key", "pin": "PIN"})).await;
    Mock::given(path("/login"))
        .respond_with(ResponseTemplate::new(401).set_body_json(json!({"message": "InvalidAPIKey"})))
        .with_priority(9)
        .mount(&s)
        .await;
    let db = Arc::new(Db::memory().unwrap());
    let new = |k: &str, p: &str| Tvdb::new(k, p, db.clone(), Some(&s.uri())).unwrap();
    assert!(new("key", "PIN").test().await.is_ok());
    assert!(matches!(new("key", "").test().await, Err(Error::Auth { service: "TheTVDB" })));
    assert!(matches!(new("bad", "").search(Kind::Movie, "x", None, "en-US").await, Err(Error::Auth { .. })));
    assert!(matches!(Tvdb::new(" ", "", db.clone(), None), Err(Error::NotConfigured("TheTVDB"))));
    // the first answer says the token is no longer valid: sign in again, once
    Mock::given(path("/search")).respond_with(ResponseTemplate::new(401)).up_to_n_times(1).mount(&s).await;
    at(&s, "/search", &[], json!([])).await;
    assert!(new("key", "PIN").search(Kind::Movie, "x", None, "en-US").await.unwrap().is_empty());
}

#[tokio::test]
async fn remembered_choices_keep_their_service() {
    let (s, db, t) = setup().await;
    office(&s).await;
    at(&s, "/tv/2316", &[], json!(null)).await;
    let tm = MockServer::start().await;
    let ok = |v| ResponseTemplate::new(200).set_body_json(v);
    Mock::given(path("/search/tv")).respond_with(ok(json!({"results": [{"id": 2316, "name": "The Office", "original_name": "The Office", "origin_country": ["US"], "vote_count": 1}]}))).mount(&tm).await;
    Mock::given(path("/tv/2316")).respond_with(ok(json!({"id": 2316, "name": "The Office", "seasons": [{"season_number": 1}], "external_ids": {"tvdb_id": 73244}}))).mount(&tm).await;
    Mock::given(path("/tv/2316/season/1"))
        .respond_with(ok(json!({"episodes": [{"episode_number": 1, "name": "Pilot"}]})))
        .mount(&tm)
        .await;
    let m = Arc::new(Tmdb::new("k", db.clone(), Some(&tm.uri())).unwrap());
    let f = files(&["The.Office.US.S01E01.mkv"]);
    db.confirm(&matcher::confirm_key(Kind::Episode, &f[0].parsed), Source::Tvdb, 73244).unwrap();
    let source = |strict, tvdb| {
        let (db, f, t, m) = (db.clone(), f.clone(), t.clone(), m.clone());
        async move {
            let get = |s| match s {
                Source::Tmdb => Ok(Provider::Tmdb(m.clone())),
                Source::Tvdb if tvdb => Ok(Provider::Tvdb(t.clone())),
                Source::Tvdb => Err(Error::NotConfigured("TheTVDB")),
            };
            let by = Services { movie: Source::Tmdb, tv: Source::Tmdb, strict, get: &get };
            let r = matcher::match_files(&by, &db, &f, Mode::Auto, "en-US", &CancellationToken::new(), |_| {})
                .await
                .unwrap();
            let MatchResult::Matched { info, .. } = &r[0] else { panic!("{r:?}") };
            (info.source, info.tvdb_id)
        }
    };
    assert_eq!(source(false, true).await, (Source::Tvdb, Some(73244)));
    assert_eq!(source(true, true).await, (Source::Tmdb, Some(73244)), "an explicit choice of service wins");
    assert_eq!(source(false, false).await, (Source::Tmdb, Some(73244)), "the key of the other service was removed");
}
