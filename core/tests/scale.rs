//! 10,000 real files on disk: scan, plan, rename, undo.
use mediabot_core::{
    db::Db,
    ops::{self, Action, Item},
    scan, CancellationToken,
};
use std::{fs, time::Instant};

#[test]
fn ten_thousand_files() {
    let d = tempfile::tempdir().unwrap();
    for s in 0..100 {
        let p = d.path().join(format!("Műsor {s:03}"));
        fs::create_dir(&p).unwrap();
        for e in 0..100 {
            fs::File::create(p.join(format!("Műsor.{s:03}.S01E{:02}.mkv", e))).unwrap();
        }
    }
    let c = CancellationToken::new();
    let db = Db::open(&d.path().join("t.db")).unwrap();
    let t = Instant::now();
    let files = scan::scan(&[d.path().into()], true, &c, |_| {}).unwrap().files;
    println!("scan+parse {:?}", t.elapsed());
    assert_eq!(files.len(), 10_000);
    let items: Vec<Item> = files
        .iter()
        .map(|f| {
            let p = std::path::Path::new(&f.path);
            Item {
                source: f.path.clone(),
                target: ops::target_path(
                    p,
                    &format!("{} - S01E{:02} - Új", f.parsed.title, f.parsed.episodes[0]),
                    ".mkv",
                    Action::Rename,
                    None,
                )
                .to_string_lossy()
                .into_owned(),
            }
        })
        .collect();
    let t = Instant::now();
    assert!(ops::plan(Action::Rename, &items).iter().all(|p| p.status == ops::Status::Ready));
    println!("plan {:?}", t.elapsed());
    let t = Instant::now();
    let r = ops::execute(&db, Action::Rename, &items, false, &c, |_| {}).unwrap();
    println!("rename {:?}", t.elapsed());
    assert_eq!((r.done, r.failed), (10_000, 0));
    let t = Instant::now();
    let u = ops::undo(&db, r.batch_id, &|_| unreachable!(), &c, |_| {}).unwrap();
    println!("undo {:?}", t.elapsed());
    assert_eq!(u.status, "undone");
    assert!(files.iter().all(|f| std::path::Path::new(&f.path).exists()));
}
