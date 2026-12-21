use mediabot_core::{
    opensubtitles::{rank, OpenSubtitles, SubQuery},
    subs, Error,
};
use serde_json::json;
use wiremock::{
    matchers::{body_json, header, header_exists, method, path, query_param},
    Mock, MockServer, ResponseTemplate,
};

fn sub(id: u64, lang: &str, rel: &str, dl: u64, hash: bool) -> serde_json::Value {
    json!({"attributes":{"language":lang,"release":rel,"download_count":dl,"moviehash_match":hash,"files":[{"file_id":id,"file_name":format!("{rel}.srt")}],"feature_details":{"title":"Inception","year":2010}}})
}

#[tokio::test]
async fn search_rank_login_download_save() {
    let s = MockServer::start().await;
    Mock::given(method("GET")).and(path("/subtitles")).and(header("Api-Key", "key")).and(query_param("languages", "en,hu")).and(query_param("moviehash", "00ff")).and(query_param("tmdb_id", "27205"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"data":[sub(1,"en","Inception.2010.1080p.BluRay.x264-GRP",9000,false), sub(2,"hu","Inception.2010.DVDRip",5000,false), sub(3,"hu","Inception.2010.1080p.BluRay.x264-GRP",10,false), sub(4,"hu","whatever",1,true)]}))).mount(&s).await;
    Mock::given(method("POST"))
        .and(path("/login"))
        .and(body_json(json!({"username":"u","password":"p"})))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"token":"T","base_url":"evil.example.com"})))
        .expect(1)
        .mount(&s)
        .await;
    Mock::given(method("POST"))
        .and(path("/download"))
        .and(header("Authorization", "Bearer T"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"link":format!("{}/file",s.uri()),"file_name":"x.srt","remaining":19})),
        )
        .expect(2)
        .mount(&s)
        .await;
    let body: Vec<u8> = b"1\n00:00:01,000 --> 00:00:02,000\n\xc1rv\xedzt\xfbr\xf5\n".to_vec(); // Windows-1250
    Mock::given(method("GET"))
        .and(path("/file"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(body))
        .mount(&s)
        .await;

    let os = OpenSubtitles::new("key", "u", "p", Some(&s.uri())).unwrap();
    let langs = vec!["hu".to_string(), "en".to_string()];
    let mut r = os
        .search(&SubQuery {
            languages: langs.clone(),
            moviehash: Some("00ff".into()),
            tmdb_id: Some(27205),
            ..Default::default()
        })
        .await
        .unwrap();
    rank(&mut r, "Inception.2010.1080p.BluRay.x264-GRP", &langs);
    assert_eq!(r.iter().map(|x| x.file_id).collect::<Vec<_>>(), [4, 3, 2, 1]);
    os.download(4).await.unwrap();
    let d = os.download(4).await.unwrap(); // the login is reused
    assert_eq!(d.remaining, Some(19));
    let reqs = s.received_requests().await.unwrap();
    let f = reqs.iter().find(|r| r.url.path() == "/file").unwrap();
    assert!(!f.headers.contains_key("api-key") && !f.headers.contains_key("authorization"));
    let q = reqs.iter().find(|r| r.url.path() == "/subtitles").unwrap().url.query().unwrap().to_string();
    let keys: Vec<_> = q.split('&').map(|k| k.split('=').next().unwrap()).collect();
    assert!(keys.windows(2).all(|w| w[0] <= w[1]), "{q}");

    let dir = tempfile::tempdir().unwrap();
    let v = dir.path().join("Eredet (2010).mkv");
    std::fs::write(&v, b"").unwrap();
    let p = subs::save(&v, "hu", &d.bytes, true).unwrap();
    assert!(std::fs::read_to_string(p).unwrap().contains("Árvíztűrő"));
}

#[tokio::test]
async fn episode_query_and_errors() {
    let s = MockServer::start().await;
    Mock::given(path("/subtitles"))
        .and(header_exists("Api-Key"))
        .and(query_param("parent_tmdb_id", "1396"))
        .and(query_param("season_number", "1"))
        .and(query_param("episode_number", "2"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"data":[]})))
        .mount(&s)
        .await;
    Mock::given(path("/login"))
        .respond_with(ResponseTemplate::new(401).set_body_json(json!({"message":"Error, invalid username/password"})))
        .mount(&s)
        .await;
    Mock::given(path("/download"))
        .respond_with(
            ResponseTemplate::new(406)
                .set_body_json(json!({"message":"You have downloaded your allowed 5 subtitles for 24h"})),
        )
        .expect(1)
        .mount(&s)
        .await;
    let q = SubQuery {
        is_episode: true,
        tmdb_id: Some(1396),
        season: Some(1),
        episode: Some(2),
        languages: vec!["hu".into()],
        ..Default::default()
    };
    let os = OpenSubtitles::new("key", "", "", Some(&s.uri())).unwrap();
    assert!(os.search(&q).await.unwrap().is_empty());
    let e = os.download(1).await.unwrap_err();
    assert!(matches!(&e, Error::Api { status: 406, message, .. } if message.contains("allowed 5")), "{e}");
    let bad = OpenSubtitles::new("key", "u", "x", Some(&s.uri())).unwrap();
    assert!(matches!(bad.download(1).await, Err(Error::Auth { .. })));
    assert!(matches!(OpenSubtitles::new(" ", "", "", None), Err(Error::NotConfigured(_))));
}
