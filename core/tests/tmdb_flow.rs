//! End-to-end matching against a mock TMDB server.
use mediabot_core::{
    db::Db,
    matcher::{self, Mode, Services},
    model::*,
    provider::Provider,
    scan::media_file,
    tmdb::Tmdb,
    CancellationToken, Error,
};
use serde_json::json;
use std::{path::Path, sync::Arc};
use wiremock::{
    matchers::{method, path, query_param},
    Mock, MockServer, ResponseTemplate,
};

fn files(n: &[&str]) -> Vec<MediaFile> {
    n.iter().map(|n| media_file(Path::new(n), 1)).collect()
}
async fn go(
    t: &Arc<Tmdb>,
    db: &Db,
    f: &[MediaFile],
    lang: &str,
    c: &CancellationToken,
) -> Result<Vec<MatchResult>, Error> {
    let get = |_| Ok(Provider::Tmdb(t.clone()));
    let by = Services { movie: Source::Tmdb, tv: Source::Tmdb, strict: false, get: &get };
    matcher::match_files(&by, db, f, Mode::Auto, lang, c, |_| {}).await
}
async fn run(t: &Arc<Tmdb>, db: &Db, f: &[MediaFile], lang: &str) -> Result<Vec<MatchResult>, Error> {
    go(t, db, f, lang, &CancellationToken::new()).await
}
async fn json_at(s: &MockServer, p: &str, q: &[(&str, &str)], v: serde_json::Value) {
    let mut m = Mock::given(method("GET")).and(path(p));
    for (k, x) in q {
        m = m.and(query_param(*k, *x))
    }
    m.respond_with(ResponseTemplate::new(200).set_body_json(v)).mount(s).await;
}
async fn setup() -> (MockServer, Arc<Db>, Arc<Tmdb>) {
    let s = MockServer::start().await;
    let db = Arc::new(Db::memory().unwrap());
    let t = Arc::new(Tmdb::new("k", db.clone(), Some(&s.uri())).unwrap());
    (s, db, t)
}

#[tokio::test]
async fn movie_in_hungarian_with_cache() {
    let (s, db, t) = setup().await;
    json_at(&s, "/search/movie", &[("query", "Inception"), ("year", "2010"), ("language", "hu-HU")], json!({"results":[{"id":27205,"title":"Eredet","original_title":"Inception","release_date":"2010-07-15","vote_count":38000}]})).await;
    json_at(&s, "/movie/27205", &[("language", "hu-HU")], json!({"id":27205,"title":"Eredet","original_title":"Inception","release_date":"2010-07-15","genres":[{"name":"Akció"}],"vote_average":8.4,
        "credits":{"crew":[{"job":"Director","name":"Christopher Nolan"}]},"release_dates":{"results":[{"iso_3166_1":"US","release_dates":[{"certification":""},{"certification":"PG-13"}]}]}})).await;
    let f = files(&["C:/m/Inception.2010.1080p.mkv", "C:/m/Inception.2010.1080p.hu.srt"]);
    for _ in 0..2 {
        let r = run(&t, &db, &f, "hu-HU").await.unwrap();
        assert_eq!(r.len(), 2);
        let MatchResult::Matched { info, confidence, .. } = &r[0] else { panic!("{r:?}") };
        assert_eq!(
            (
                info.name.as_str(),
                info.original_name.as_str(),
                info.year,
                info.director.as_deref(),
                info.certification.as_deref()
            ),
            ("Eredet", "Inception", Some(2010), Some("Christopher Nolan"), Some("PG-13"))
        );
        assert_eq!(*confidence, 1.0);
    }
    assert_eq!(s.received_requests().await.unwrap().len(), 2, "one search, one detail; second run is cached");
}

#[tokio::test]
async fn hungarian_file_name_with_english_ui_language() {
    let (s, db, t) = setup().await;
    json_at(&s, "/search/tv", &[("language", "en-US")], json!({"results":[{"id":1396,"name":"Breaking Bad","original_name":"Breaking Bad","first_air_date":"2008-01-20","vote_count":9999}]})).await;
    json_at(&s, "/search/tv", &[("language", "hu-HU")], json!({"results":[{"id":1396,"name":"Totál szívás","original_name":"Breaking Bad","first_air_date":"2008-01-20","vote_count":9999}]})).await;
    json_at(&s, "/tv/1396", &[], json!({"id":1396,"name":"Breaking Bad","first_air_date":"2008-01-20","seasons":[{"season_number":0},{"season_number":1}]})).await;
    json_at(&s, "/tv/1396/season/1", &[], json!({"episodes":[{"episode_number":1,"name":"Pilot"}]})).await;
    let r =
        run(&t, &db, &files(&["Totál szívás/1. évad/S01E01.mkv", "x/Totál szívás S01E09.mkv"]), "en-US").await.unwrap();
    assert!(
        matches!(&r[0], MatchResult::Matched { info, .. } if info.name == "Breaking Bad" && info.episodes[0].title == "Pilot"),
        "{r:?}"
    );
    assert!(matches!(&r[1], MatchResult::Failed { error, .. } if error.contains("S01E09")));
}

#[tokio::test]
async fn episodes_multi_absolute_date_and_placeholder_titles() {
    let (s, db, t) = setup().await;
    json_at(&s, "/search/tv", &[], json!({"results":[{"id":5,"name":"Show","original_name":"Show","first_air_date":"2020-01-01","vote_count":500}]})).await;
    json_at(&s, "/tv/5", &[], json!({"id":5,"name":"Show","first_air_date":"2020-01-01","seasons":[{"season_number":0},{"season_number":1,"air_date":"2020-01-01"},{"season_number":2,"air_date":"2021-01-01"}]})).await;
    json_at(
        &s,
        "/tv/5/season/1",
        &[("language", "hu-HU")],
        json!({"episodes":[{"episode_number":1,"name":"Kezdet"},{"episode_number":2,"name":"2. epizód"}]}),
    )
    .await;
    json_at(
        &s,
        "/tv/5/season/1",
        &[("language", "en-US")],
        json!({"episodes":[{"episode_number":1,"name":"Start"},{"episode_number":2,"name":"Second"}]}),
    )
    .await;
    json_at(&s, "/tv/5/season/2", &[], json!({"episodes":[{"episode_number":1,"name":"Harmadik","air_date":"2021-01-01"},{"episode_number":2,"name":"Negyedik","air_date":"2021-01-08"}]})).await;
    let r =
        run(&t, &db, &files(&["Show.S01E01E02.mkv", "Show - 03.mkv", "Show.2021.01.08.mkv"]), "hu-HU").await.unwrap();
    let eps: Vec<_> = r
        .iter()
        .map(|r| match r {
            MatchResult::Matched { info, .. } => info
                .episodes
                .iter()
                .map(|e| format!("{}x{} {}", e.season, e.number, e.title))
                .collect::<Vec<_>>()
                .join("|"),
            x => format!("{x:?}"),
        })
        .collect();
    assert_eq!(eps, ["1x1 Kezdet|1x2 Second", "2x1 Harmadik", "2x2 Negyedik"]);
}

#[tokio::test]
async fn ambiguity_then_confirmation_is_remembered() {
    let (s, db, t) = setup().await;
    json_at(&s, "/search/movie", &[], json!({"results":[{"id":1,"title":"Dune","original_title":"Dune","release_date":"2021-09-15","vote_count":13000},{"id":2,"title":"Dune","original_title":"Dune","release_date":"1984-12-14","vote_count":3000}]})).await;
    json_at(&s, "/movie/2", &[], json!({"id":2,"title":"Dune","release_date":"1984-12-14"})).await;
    let f = files(&["Dune.mkv"]);
    let r = run(&t, &db, &f, "en-US").await.unwrap();
    assert!(matches!(&r[0], MatchResult::Ambiguous { candidates, .. } if candidates.len() == 2));
    db.confirm(&matcher::confirm_key(Kind::Movie, &f[0].parsed), Source::Tmdb, 2).unwrap();
    let r = run(&t, &db, &f, "en-US").await.unwrap();
    assert!(matches!(&r[0], MatchResult::Matched { info, confirmed: true, .. } if info.year == Some(1984)));
}

#[tokio::test]
async fn retries_429_and_reports_bad_key_without_leaking_it() {
    let (s, db, t) = setup().await;
    Mock::given(path("/search/movie"))
        .respond_with(ResponseTemplate::new(429).insert_header("retry-after", "0"))
        .up_to_n_times(2)
        .mount(&s)
        .await;
    json_at(&s, "/search/movie", &[], json!({"results":[]})).await;
    assert!(matches!(run(&t, &db, &files(&["Nothing.mkv"]), "en-US").await.unwrap()[0], MatchResult::NotFound { .. }));
    s.reset().await;
    Mock::given(path("/configuration"))
        .respond_with(ResponseTemplate::new(401).set_body_json(json!({"status_message":"Invalid API key"})))
        .mount(&s)
        .await;
    assert!(matches!(t.test().await, Err(Error::Auth { .. })));
    let dead = Tmdb::new("SECRETKEY", db.clone(), Some("http://127.0.0.1:1")).unwrap();
    let e = dead.movie(1, "en-US").await.err().unwrap().to_string();
    assert!(!e.contains("SECRETKEY"), "{e}");
}

#[tokio::test]
async fn cancellation_and_ten_thousand_files() {
    let (s, db, t) = setup().await;
    for i in 0..20u64 {
        json_at(&s, "/search/tv", &[("query", &format!("Sorozat {}", (b'a' + i as u8) as char))], json!({"results":[{"id":100+i,"name":format!("Sorozat {}", (b'a' + i as u8) as char),"original_name":"x","vote_count":5}]})).await;
        json_at(&s, &format!("/tv/{}", 100 + i), &[], json!({"id":100+i,"name":format!("Sorozat {i}"),"seasons":(1..=10).map(|n| json!({"season_number":n})).collect::<Vec<_>>()})).await;
        for n in 1..=10 {
            json_at(&s, &format!("/tv/{}/season/{n}", 100 + i), &[], json!({"episodes":(1..=50).map(|e| json!({"episode_number":e,"name":format!("Rész {e} ő")})).collect::<Vec<_>>()})).await
        }
    }
    let names: Vec<String> = (0..10_000)
        .map(|i| {
            format!("C:/tv/Sorozat.{}.S{:02}E{:02}.mkv", (b'a' + (i / 500) as u8) as char, i / 50 % 10 + 1, i % 50 + 1)
        })
        .collect();
    let f = files(&names.iter().map(String::as_str).collect::<Vec<_>>());
    let st = std::time::Instant::now();
    let r = run(&t, &db, &f, "en-US").await.unwrap();
    assert_eq!(r.iter().filter(|r| matches!(r, MatchResult::Matched { .. })).count(), 10_000);
    assert_eq!(s.received_requests().await.unwrap().len(), 20 * 12, "requests scale with series, not files");
    println!("10000 files matched in {:?}", st.elapsed());
    let c = CancellationToken::new();
    c.cancel();
    assert!(matches!(go(&t, &db, &f, "hu-HU", &c).await, Err(Error::Cancelled)));
}
