use super::*;
use serde_json::json;

#[test]
fn metadata_updates_do_not_rewrite_search_content_but_text_edits_do() {
    let db = database();
    let clip = db
        .execute("create_clip", json!({"content_text":"searchoriginaltoken"}))
        .unwrap();
    let id = clip["id"].as_i64().unwrap();
    let conn = db.connection().unwrap();
    let before = conn.total_changes();
    conn.execute(
        "UPDATE clips SET pinned=1,use_count=use_count+1,last_used_at=? WHERE id=?",
        params![Utc::now().to_rfc3339(), id],
    )
    .unwrap();
    assert_eq!(
        conn.total_changes() - before,
        1,
        "Metadata must not write FTS rows"
    );
    conn.execute(
        "UPDATE clips SET title='searchreplacementtoken',content_text='searchreplacementtoken' WHERE id=?",
        [id],
    )
    .unwrap();
    assert_eq!(
        conn.query_row(
            "SELECT COUNT(*) FROM clips_fts WHERE clips_fts MATCH 'searchoriginaltoken'",
            [],
            |row| row.get::<_, i64>(0)
        )
        .unwrap(),
        0
    );
    assert_eq!(
        conn.query_row(
            "SELECT COUNT(*) FROM clips_fts WHERE clips_fts MATCH 'searchreplacementtoken'",
            [],
            |row| row.get::<_, i64>(0)
        )
        .unwrap(),
        1
    );
}

#[test]
fn newly_opened_connections_use_the_same_wal_write_policy() {
    let db = database();
    let conn = db.open_connection().unwrap();
    assert_eq!(
        conn.pragma_query_value(None, "synchronous", |row| row.get::<_, i64>(0))
            .unwrap(),
        1
    );
    assert_eq!(
        conn.pragma_query_value(None, "journal_mode", |row| row.get::<_, String>(0))
            .unwrap()
            .to_lowercase(),
        "wal"
    );
}

#[test]
fn unknown_sqlite_schema_is_rejected_without_rewriting_tables() {
    let base = std::env::temp_dir().join(format!("clipflow-unknown-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(base.join("data")).unwrap();
    let path = base.join("data/clipboard.db");
    let conn = Connection::open(&path).unwrap();
    conn.execute_batch("CREATE TABLE clips(id INTEGER PRIMARY KEY,opaque BLOB); INSERT INTO clips VALUES(1,x'0102');").unwrap();
    drop(conn);
    assert!(Database::open(base).is_err());
    let conn = Connection::open(path).unwrap();
    assert_eq!(
        conn.query_row("SELECT hex(opaque) FROM clips", [], |r| r
            .get::<_, String>(0))
            .unwrap(),
        "0102"
    );
}

#[test]
fn version_two_migrates_nullable_link_icon_without_losing_clips() {
    let db = database();
    let clip = db
        .capture(json!({"content_text":"https://example.com"}))
        .unwrap()
        .unwrap();
    let base = db.base_dir.clone();
    let conn = db.connection().unwrap();
    conn.execute_batch("ALTER TABLE clips DROP COLUMN link_icon; PRAGMA user_version=2;")
        .unwrap();
    drop(conn);
    drop(db);
    let upgraded = Database::open(base).unwrap();
    let loaded = upgraded.get_clip(clip.id).unwrap();
    assert_eq!(loaded.content_text, clip.content_text);
    assert!(loaded.link_icon.is_none());
    let path = upgraded.base_dir.join("icon.png");
    image::RgbaImage::from_pixel(16, 16, image::Rgba([0, 0, 255, 255]))
        .save(&path)
        .unwrap();
    use base64::Engine;
    let icon = format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(fs::read(path).unwrap())
    );
    let updated = upgraded
        .execute("save_clip", json!({"id":clip.id,"link_icon":icon}))
        .unwrap();
    assert_eq!(updated["link_icon"], icon);
    assert_eq!(updated["hash"], clip.hash);
    assert!(upgraded
        .execute(
            "save_clip",
            json!({"id":clip.id,"link_icon":"https://example.com/favicon.ico"})
        )
        .is_err());
}

#[test]
fn interrupted_encryption_swap_restores_preserved_original_on_startup() {
    let db = database();
    let clip = db
        .capture(json!({"content_text":"recoverable original"}))
        .unwrap()
        .unwrap();
    let base = db.base_dir.clone();
    let path = db.db_path.clone();
    drop(db);
    let previous = base.join("data/clipboard.before-encryption-fixture.db");
    fs::rename(&path, &previous).unwrap();
    fs::write(base.join("data/encryption-rotation.json"),serde_json::to_vec(&json!({"previous":"clipboard.before-encryption-fixture.db","temporary":"encryption-fixture.tmp"})).unwrap()).unwrap();
    let recovered = Database::open(base.clone()).unwrap();
    assert_eq!(
        recovered.get_clip(clip.id).unwrap().content_text.as_deref(),
        Some("recoverable original")
    );
    assert!(!base.join("data/encryption-rotation.json").exists());
}

fn database() -> Database {
    Database::open(std::env::temp_dir().join(format!("clipflow-test-{}", uuid::Uuid::new_v4())))
        .unwrap()
}

#[test]
fn recopy_preserves_metadata_and_hashes_rich_formats() {
    let db = database();
    let first = db
        .capture(json!({"content_text":"hello", "content_html":"<b>hello</b>"}))
        .unwrap()
        .unwrap();
    db.execute("toggle_pin", json!({"id":first.id})).unwrap();
    db.execute(
        "save_clip",
        json!({"id":first.id,"title":"My saved title","is_snippet":true}),
    )
    .unwrap();
    let second = db
        .capture(
            json!({"content_text":"hello","content_html":"<b>hello</b>","source_app":"Editor"}),
        )
        .unwrap()
        .unwrap();
    assert_eq!(first.id, second.id);
    assert!(second.pinned && second.is_snippet);
    assert_eq!(second.title, "My saved title");
    assert_eq!(second.use_count, 2);
    assert_ne!(
        first.hash,
        db.capture(json!({"content_text":"hello","content_html":"<i>hello</i>"}))
            .unwrap()
            .unwrap()
            .hash
    );
}

#[test]
fn unchanged_text_edit_keeps_html_and_rtf_until_content_really_changes() {
    let db = database();
    let original=db.capture(json!({"content_text":"rich text","content_html":"<b>rich text</b>","content_rtf":"{\\rtf1 rich text}"})).unwrap().unwrap();
    let renamed=db.execute("save_clip",json!({"id":original.id,"title":"Saved name","content_text":"rich text","is_snippet":true})).unwrap();
    assert_eq!(renamed["content_html"], "<b>rich text</b>");
    assert_eq!(renamed["content_rtf"], "{\\rtf1 rich text}");
    assert_eq!(renamed["hash"], original.hash);
    let edited = db
        .execute(
            "save_clip",
            json!({"id":original.id,"content_text":"changed text"}),
        )
        .unwrap();
    assert!(edited["content_html"].is_null());
    assert!(edited["content_rtf"].is_null());
    assert_ne!(edited["hash"], original.hash);
    let rich_only = db
        .capture(json!({"content_html":"<b>HTML without plain fallback</b>"}))
        .unwrap()
        .unwrap();
    let renamed_rich = db
        .execute(
            "save_clip",
            json!({"id":rich_only.id,"content_text":"","title":"HTML metadata edit"}),
        )
        .unwrap();
    assert_eq!(
        renamed_rich["content_html"],
        "<b>HTML without plain fallback</b>"
    );
}

#[test]
fn fts_handles_user_syntax_filters_and_collection_deletion() {
    let db = database();
    let collection = db
        .execute("create_collection", json!({"name":"Work"}))
        .unwrap();
    let clip = db
        .execute(
            "create_clip",
            json!({"content_text":"searchable alpha beta","collection_id":collection["id"]}),
        )
        .unwrap();
    assert_eq!(
        db.execute(
            "list_clips",
            json!({"query":"alpha","collection_id":collection["id"]})
        )
        .unwrap()["total"],
        1
    );
    db.execute("list_clips", json!({"query":"\" OR ( * : NEAR"}))
        .unwrap();
    db.execute("delete_collection", json!({"id":collection["id"]}))
        .unwrap();
    assert!(db.execute("get_clip", json!({"id":clip["id"]})).unwrap()["collection_id"].is_null());
}

#[test]
fn bulk_delete_undo_and_retention_protect_saved_items() {
    let db = database();
    let pinned = db
        .capture(json!({"content_text":"pinned"}))
        .unwrap()
        .unwrap();
    db.execute("toggle_pin", json!({"id":pinned.id})).unwrap();
    let snippet = db
        .execute(
            "create_clip",
            json!({"content_text":"Dear {{name}}","is_snippet":true}),
        )
        .unwrap();
    let disposable = db
        .capture(json!({"content_text":"discard"}))
        .unwrap()
        .unwrap();
    db.execute("delete_clips", json!({"ids":[disposable.id]}))
        .unwrap();
    assert!(db.get_clip(disposable.id).is_err());
    assert!(db.mark_used(disposable.id).is_err());
    assert_eq!(
        db.execute("list_clips", json!({"view":"trash"})).unwrap()["total"],
        1
    );
    db.execute("undo_delete", json!({"ids":[disposable.id]}))
        .unwrap();
    assert_eq!(db.get_clip(disposable.id).unwrap().id, disposable.id);
    db.execute("save_settings", json!({"settings":{"max_items":1}}))
        .unwrap();
    db.execute("cleanup", json!({})).unwrap();
    assert!(db.get_clip(pinned.id).unwrap().pinned);
    assert!(
        db.get_clip(snippet["id"].as_i64().unwrap())
            .unwrap()
            .is_snippet
    );
}

#[test]
fn capture_checks_rules_and_actual_size_before_insert() {
    let db = database();
    db.execute("save_settings", json!({"settings":{"ignored_apps":["secret.exe"],"ignore_patterns":["private"],"skip_sensitive":false}})).unwrap();
    assert!(db
        .capture(json!({"content_text":"hello","source_app":"C:\\Apps\\SECRET.EXE"}))
        .unwrap()
        .is_none());
    assert!(db
        .capture(json!({"content_text":"hello","source_app":"Secret"}))
        .unwrap()
        .is_none());
    assert!(db
        .capture(json!({"content_text":"private content"}))
        .unwrap()
        .is_none());
    assert!(db
        .execute(
            "save_settings",
            json!({"settings":{"ignore_patterns":["["]}})
        )
        .is_err());
    db.execute("save_settings", json!({"settings":{"max_item_mb":1}}))
        .unwrap();
    assert!(db
        .capture(json!({"content_text":"x".repeat(1_048_577),"size_bytes":1}))
        .unwrap()
        .is_none());
}

#[test]
fn sensitive_token_heuristic_does_not_reject_structured_files_or_html_markup() {
    let db = database();
    assert!(db
        .capture(json!({"files":["C:\\Users\\Alice\\AnnualReport2026.pdf"]}))
        .unwrap()
        .is_some());
    assert!(db
        .capture(json!({"content_html":"<b>AnnualReport2026</b>"}))
        .unwrap()
        .is_some());
    assert!(db
        .capture(json!({"content_text":"V9#xq8!T1pL4$uZ2"}))
        .unwrap()
        .is_none());
}

#[test]
fn selective_and_broad_search_plans_preserve_filters_totals_and_order() {
    let db = database();
    let mut conn = db.connection().unwrap();
    let tx = conn.transaction().unwrap();
    tx.execute(
        "INSERT INTO collections(id,name) VALUES(1,'Fixture collection')",
        [],
    )
    .unwrap();
    {
        let mut insert=tx.prepare("INSERT INTO clips(id,kind,title,content_text,source_app,hash,created_at,last_used_at,pinned,is_snippet,collection_id,use_count,deleted_at) VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?)").unwrap();
        let base = chrono::DateTime::parse_from_rfc3339("2026-01-01T00:00:00Z").unwrap();
        for i in 0..5001i64 {
            let text = format!(
                "shared payload row{i} {}",
                if i % 97 == 0 { "rare" } else { "ordinary" }
            );
            let created =
                (base + Duration::days(if i % 4 == 0 { 0 } else { 1 }) + Duration::seconds(i))
                    .to_rfc3339();
            let recent = (base + Duration::seconds(i)).to_rfc3339();
            insert
                .execute(params![
                    i + 1,
                    if i % 2 == 0 { "text" } else { "code" },
                    format!("item {i}"),
                    text,
                    if i % 3 == 0 { "SourceA" } else { "SourceB" },
                    hex(Sha256::digest(text.as_bytes())),
                    created,
                    recent,
                    i % 5 == 0,
                    i % 7 == 0,
                    if i % 2 == 0 { Some(1i64) } else { None },
                    i % 9 + 1,
                    if i % 10 == 0 {
                        Some("2026-01-03T00:00:00Z")
                    } else {
                        None
                    }
                ])
                .unwrap();
        }
    }
    tx.commit().unwrap();
    drop(conn);
    for request in [
        json!({"query":"shared","limit":37,"offset":83}),
        json!({"query":"rare","limit":37}),
        json!({"query":"SourceA","limit":29}),
        json!({"query":"shared","view":"pinned","sort":"most_used","limit":31}),
        json!({"query":"shared","view":"snippets","sort":"oldest","limit":19}),
        json!({"query":"shared","view":"trash","sort":"oldest","limit":41}),
        json!({"query":"shared","collection_id":1,"source_app":"SourceA","kind":"text","from":"2026-01-01","to":"2026-01-01","sort":"oldest","offset":2,"limit":25}),
    ] {
        let mut expected: Vec<i64> = (0..5001)
            .filter(|i| {
                let trash = request["view"] == "trash";
                ((*i % 10 == 0) == trash)
                    && (request["query"] != "rare" || *i % 97 == 0)
                    && (request["query"] != "SourceA" || *i % 3 == 0)
                    && (request["view"] != "pinned" || *i % 5 == 0)
                    && (request["view"] != "snippets" || *i % 7 == 0)
                    && (request["collection_id"].is_null() || *i % 2 == 0)
                    && (request["source_app"].is_null() || *i % 3 == 0)
                    && (request["kind"].is_null() || *i % 2 == 0)
                    && (request["to"].is_null() || *i % 4 == 0)
            })
            .collect();
        match request["sort"].as_str() {
            Some("oldest") => expected.sort_by_key(|i| (i % 4 != 0, *i)),
            Some("most_used") => expected.sort_by_key(|i| std::cmp::Reverse((i % 9, *i))),
            _ => expected.sort_by_key(|i| std::cmp::Reverse(*i)),
        }
        let result = db.execute("list_clips", request.clone()).unwrap();
        assert_eq!(result["total"], expected.len(), "{request}");
        let expected: Vec<i64> = expected
            .into_iter()
            .skip(request["offset"].as_u64().unwrap_or(0) as usize)
            .take(request["limit"].as_u64().unwrap_or(100) as usize)
            .map(|i| i + 1)
            .collect();
        let actual: Vec<i64> = result["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v["id"].as_i64().unwrap())
            .collect();
        assert_eq!(actual, expected, "{request}");
    }
    let counts = db.execute("get_state", json!({})).unwrap()["counts"].clone();
    assert_eq!(counts["all"], 4500);
    assert_eq!(counts["pinned"], 500);
    assert_eq!(counts["text"], 2000);
    assert_eq!(counts["code"], 2500);
}

#[test]
fn known_schema_migrates_with_backup_and_original_columns() {
    let base = std::env::temp_dir().join(format!("clipflow-migration-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(base.join("data")).unwrap();
    let conn = Connection::open(base.join("data/clipboard.db")).unwrap();
    conn.execute_batch("CREATE TABLE clips(id INTEGER PRIMARY KEY,clip_type TEXT,preview TEXT,full_text TEXT,file_path TEXT,thumbnail TEXT,char_count INTEGER,word_count INTEGER,file_size INTEGER,source_app TEXT,pinned INTEGER,created_at TEXT); INSERT INTO clips VALUES(19,'text','old','preserved text',NULL,NULL,14,2,14,'Old app',1,'2024-01-01T00:00:00Z');").unwrap();
    drop(conn);
    let db = Database::open(base.clone()).unwrap();
    let clip = db.get_clip(19).unwrap();
    assert_eq!(clip.content_text.as_deref(), Some("preserved text"));
    assert!(clip.pinned);
    assert!(base.join("data/clipboard.pre-v2.db").exists());
    let conn = db.connection().unwrap();
    assert_eq!(
        conn.query_row(
            "SELECT full_text FROM clips_legacy_v1 WHERE id=19",
            [],
            |r| r.get::<_, String>(0)
        )
        .unwrap(),
        "preserved text"
    );
}

#[test]
fn paging_sort_source_filter_edit_and_merge_use_real_records() {
    let db = database();
    let a = db
        .capture(json!({"content_text":"first alpha","source_app":"Source Editor"}))
        .unwrap()
        .unwrap();
    let b = db
        .capture(json!({"content_text":"second beta","source_app":"Browser"}))
        .unwrap()
        .unwrap();
    db.mark_used(a.id).unwrap();
    let page = db
        .execute("list_clips", json!({"sort":"most_used","limit":1}))
        .unwrap();
    assert_eq!(page["total"], 2);
    assert_eq!(page["items"][0]["id"], a.id);
    assert_eq!(
        db.execute(
            "list_clips",
            json!({"sort":"most_used","limit":1,"offset":1})
        )
        .unwrap()["items"][0]["id"],
        b.id
    );
    assert_eq!(
        db.execute(
            "list_clips",
            json!({"query":"Editor","source_app":"Source Editor"})
        )
        .unwrap()["total"],
        1
    );
    db.execute(
        "save_clip",
        json!({"id":a.id,"title":"Edited clip","content_text":"edited gamma"}),
    )
    .unwrap();
    assert_eq!(
        db.execute("list_clips", json!({"query":"gamma"})).unwrap()["total"],
        1
    );
    assert_eq!(
        db.execute("list_clips", json!({"query":"alpha"})).unwrap()["total"],
        0
    );
    let merged = db
        .execute("merge_clips", json!({"ids":[a.id,b.id],"separator":" | "}))
        .unwrap();
    assert_eq!(merged["content_text"], "edited gamma | second beta");
    assert_eq!(db.execute("list_clips", json!({})).unwrap()["total"], 3);
    assert_eq!(
        db.execute(
            "list_clips",
            json!({"to":Utc::now().date_naive().to_string()})
        )
        .unwrap()["total"],
        3
    );
}

#[test]
fn image_dedupe_uses_pixels_and_does_not_confuse_equal_dimensions() {
    let db = database();
    let a = db.base_dir.join("images/a.png");
    let b = db.base_dir.join("images/b.png");
    image::RgbaImage::from_pixel(2, 2, image::Rgba([255, 0, 0, 255]))
        .save(&a)
        .unwrap();
    image::RgbaImage::from_pixel(2, 2, image::Rgba([0, 255, 0, 255]))
        .save(&b)
        .unwrap();
    let red = db.capture(json!({"image_path":a})).unwrap().unwrap();
    let green = db.capture(json!({"image_path":b})).unwrap().unwrap();
    assert_ne!(red.hash, green.hash);
    assert_eq!(
        db.capture(json!({"image_path":a})).unwrap().unwrap().id,
        red.id
    );
    assert!(red.thumbnail.unwrap().starts_with("data:image/png;base64,"));
}

#[test]
fn day_retention_and_cleanup_keep_pinned_snippets_and_referenced_images() {
    let db = database();
    let live = db.base_dir.join("images/live.png");
    let orphan = db.base_dir.join("images/orphan.png");
    image::RgbaImage::from_pixel(2, 2, image::Rgba([0, 0, 255, 255]))
        .save(&live)
        .unwrap();
    fs::write(&orphan, b"orphan image bytes").unwrap();
    db.capture(json!({"image_path":live})).unwrap();
    let snippet=db.capture(json!({"content_text":"saved {{name}} template","is_snippet":true,"created_at":"2020-01-01T00:00:00Z"})).unwrap().unwrap();
    let old = db
        .capture(json!({"content_text":"expired","created_at":"2020-01-01T00:00:00Z"}))
        .unwrap()
        .unwrap();
    let saved = db
        .capture(json!({"content_text":"saved","created_at":"2020-01-01T00:00:00Z"}))
        .unwrap()
        .unwrap();
    db.execute("toggle_pin", json!({"id":saved.id})).unwrap();
    db.execute("save_settings", json!({"settings":{"retention_days":1}}))
        .unwrap();
    db.execute("cleanup", json!({})).unwrap();
    assert!(db.get_clip(old.id).is_err());
    assert!(db.get_clip(saved.id).unwrap().pinned);
    assert!(db.get_clip(snippet.id).unwrap().is_snippet);
    assert!(live.exists());
    assert!(!orphan.exists());
}

/// Opt-in evidence, not a timing assertion. Uses real SQLite/FTS and isolated test content.
#[test]
#[ignore = "Run explicitly to measure 50k-record FTS queries on this machine"]
fn benchmark_50k_fts_search() {
    let db = database();
    let mut conn = db.connection().unwrap();
    let now = Utc::now().to_rfc3339();
    let seed_start = std::time::Instant::now();
    let tx = conn.transaction().unwrap();
    {
        let mut insert=tx.prepare("INSERT INTO clips(kind,title,content_text,source_app,hash,created_at,last_used_at) VALUES('text',?1,?2,'SourceBenchmark',?3,?4,?4)").unwrap();
        for index in 0..50_000 {
            let text = format!(
                "Clipboard fixture record {index}. benchmarktoken{index} {}",
                if index % 2500 == 0 {
                    "benchmarkneedle"
                } else {
                    "ordinary"
                }
            );
            insert
                .execute(params![
                    format!("Fixture {index}"),
                    text,
                    hex(Sha256::digest(text.as_bytes())),
                    now
                ])
                .unwrap();
        }
    }
    tx.commit().unwrap();
    drop(conn);
    let base = db.base_dir.clone();
    drop(db);
    let db = Database::open(base.clone()).unwrap();
    println!("50k seed_ms={:.2}; build_profile={}; first query reopens a SQLite connection; OS file cache is not flushed",seed_start.elapsed().as_secs_f64()*1000.0,if cfg!(debug_assertions){"debug"}else{"release"});
    for (query, expected) in [
        ("benchmarkneedle", 20),
        ("fixture", 50_000),
        ("SourceBenchmark", 50_000),
        ("benchmarktoken25", 1111),
    ] {
        let payload = json!({"query":query,"limit":100,"offset":0});
        let start = std::time::Instant::now();
        let first = db.execute("list_clips", payload.clone()).unwrap();
        let first_ms = start.elapsed().as_secs_f64() * 1000.0;
        assert_eq!(first["total"], expected);
        let mut samples = Vec::with_capacity(30);
        for _ in 0..30 {
            let start = std::time::Instant::now();
            let result = db.execute("list_clips", payload.clone()).unwrap();
            assert_eq!(result["total"], expected);
            samples.push(start.elapsed().as_secs_f64() * 1000.0);
        }
        samples.sort_by(f64::total_cmp);
        println!("query={query:?} total={expected} first_connection_ms={first_ms:.3} warm_p50_ms={:.3} warm_p95_ms={:.3}",samples[15],samples[28]);
    }
    drop(db);
    fs::remove_dir_all(base).unwrap();
}
