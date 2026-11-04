use super::*;

pub(super) fn migrate(db: &Database, conn: &mut Connection) -> DbResult<()> {
    let version: i64 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
    if version > 3 {
        return Err(error("Database was created by a newer ClipFlow version"));
    }
    let has_clips: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='clips')",
        [],
        |r| r.get(0),
    )?;
    let mut needs_link_icon = false;
    let legacy = if has_clips {
        let mut stmt = conn.prepare("PRAGMA table_info(clips)")?;
        let columns = stmt
            .query_map([], |r| r.get::<_, String>(1))?
            .collect::<Result<Vec<_>, _>>()?;
        needs_link_icon =
            columns.iter().any(|s| s == "hash") && !columns.iter().any(|s| s == "link_icon");
        if !columns.iter().any(|s| s == "hash")
            && ![
                "id",
                "clip_type",
                "preview",
                "full_text",
                "file_path",
                "pinned",
                "created_at",
            ]
            .iter()
            .all(|required| columns.iter().any(|column| column == required))
        {
            return Err(error(
                "Unknown clipboard SQLite schema; database left unchanged",
            ));
        }
        !columns.iter().any(|s| s == "hash")
    } else {
        false
    };
    if legacy {
        let backup = db.base_dir.join("data/clipboard.pre-v2.db");
        if !backup.exists() {
            conn.execute("VACUUM INTO ?", [backup.to_string_lossy().as_ref()])?;
        }
    }
    let tx = conn.transaction()?;
    if legacy {
        tx.execute_batch("ALTER TABLE clips RENAME TO clips_legacy_v1;")?;
    }
    if needs_link_icon {
        tx.execute_batch("ALTER TABLE clips ADD COLUMN link_icon TEXT;")?;
    }
    tx.execute_batch("CREATE TABLE IF NOT EXISTS collections(id INTEGER PRIMARY KEY AUTOINCREMENT,name TEXT NOT NULL,icon TEXT,color TEXT,sort INTEGER NOT NULL DEFAULT 0);
      CREATE TABLE IF NOT EXISTS settings(key TEXT PRIMARY KEY,value TEXT NOT NULL);
      CREATE TABLE IF NOT EXISTS clips(id INTEGER PRIMARY KEY AUTOINCREMENT,kind TEXT NOT NULL,title TEXT NOT NULL,content_text TEXT,content_html TEXT,content_rtf TEXT,image_path TEXT,thumbnail TEXT,files TEXT NOT NULL DEFAULT '[]',hash TEXT NOT NULL,source_app TEXT,source_icon TEXT,link_icon TEXT,source_title TEXT,width INTEGER,height INTEGER,size_bytes INTEGER NOT NULL DEFAULT 0,pinned INTEGER NOT NULL DEFAULT 0,is_snippet INTEGER NOT NULL DEFAULT 0,collection_id INTEGER REFERENCES collections(id) ON DELETE SET NULL,use_count INTEGER NOT NULL DEFAULT 1,created_at TEXT NOT NULL,last_used_at TEXT NOT NULL,deleted_at TEXT);
      CREATE INDEX IF NOT EXISTS clips_recent ON clips(deleted_at,last_used_at DESC,id DESC);
      CREATE INDEX IF NOT EXISTS clips_oldest ON clips(deleted_at,created_at,id);
      CREATE INDEX IF NOT EXISTS clips_most_used ON clips(deleted_at,use_count DESC,last_used_at DESC,id DESC);
      CREATE INDEX IF NOT EXISTS clips_state ON clips(deleted_at,kind,pinned,is_snippet);
      CREATE INDEX IF NOT EXISTS clips_hash ON clips(hash);
      CREATE INDEX IF NOT EXISTS clips_collection ON clips(collection_id);
      CREATE VIRTUAL TABLE IF NOT EXISTS clips_fts USING fts5(title,content_text,source_app,content='clips',content_rowid='id',tokenize='unicode61');
      CREATE TRIGGER IF NOT EXISTS clips_ai AFTER INSERT ON clips BEGIN INSERT INTO clips_fts(rowid,title,content_text,source_app) VALUES(new.id,new.title,new.content_text,new.source_app);END;
      CREATE TRIGGER IF NOT EXISTS clips_ad AFTER DELETE ON clips BEGIN INSERT INTO clips_fts(clips_fts,rowid,title,content_text,source_app) VALUES('delete',old.id,old.title,old.content_text,old.source_app);END;
      DROP TRIGGER IF EXISTS clips_au;
      CREATE TRIGGER clips_au AFTER UPDATE OF title,content_text,source_app ON clips
      WHEN old.title IS NOT new.title OR old.content_text IS NOT new.content_text OR old.source_app IS NOT new.source_app
      BEGIN INSERT INTO clips_fts(clips_fts,rowid,title,content_text,source_app) VALUES('delete',old.id,old.title,old.content_text,old.source_app);INSERT INTO clips_fts(rowid,title,content_text,source_app) VALUES(new.id,new.title,new.content_text,new.source_app);END;")?;
    if legacy {
        let mut stmt = tx.prepare("SELECT * FROM clips_legacy_v1")?;
        let names: Vec<String> = stmt.column_names().map(|s| s.to_string()).collect();
        let values = stmt
            .query_map([], |row| {
                let mut value = json!({});
                for (i, name) in names.iter().enumerate() {
                    use rusqlite::types::ValueRef;
                    value[name] = match row.get_ref(i)? {
                        ValueRef::Null => Value::Null,
                        ValueRef::Integer(n) => json!(n),
                        ValueRef::Real(n) => json!(n),
                        ValueRef::Text(s) => json!(String::from_utf8_lossy(s)),
                        ValueRef::Blob(b) => {
                            use base64::Engine;
                            json!(base64::engine::general_purpose::STANDARD.encode(b))
                        }
                    };
                }
                Ok(value)
            })?
            .collect::<Result<Vec<_>, _>>()?;
        drop(stmt);
        for value in values {
            let mut clip = db.normalize(&value)?;
            insert_clip(&tx, &mut clip, true)?;
        }
    }
    tx.pragma_update(None, "user_version", 3)?;
    tx.commit()?;
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "synchronous", "NORMAL")?;
    Ok(())
}
