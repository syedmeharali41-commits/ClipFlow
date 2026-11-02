use crate::{classifier, model::Clip};
use chrono::{Duration, Utc};
use regex::Regex;
use rusqlite::{params, params_from_iter, types::Value as SqlValue, Connection, OptionalExtension};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
    time::Duration as StdDuration,
};

mod encryption;
mod schema;
#[cfg(test)]
mod tests;
pub(crate) type DbResult<T> = Result<T, Box<dyn std::error::Error + Send + Sync>>;
pub(crate) fn error(message: impl Into<String>) -> Box<dyn std::error::Error + Send + Sync> {
    std::io::Error::other(message.into()).into()
}

pub struct Database {
    pub base_dir: PathBuf,
    pub db_path: PathBuf,
    pub(crate) gate: parking_lot::ReentrantMutex<()>,
    connections: parking_lot::Mutex<Vec<Connection>>,
    connection_generation: std::sync::atomic::AtomicU64,
    #[cfg(feature = "encryption")]
    encryption_key: parking_lot::Mutex<Option<String>>,
}

pub fn default_settings() -> Value {
    json!({"theme":"system","density":"comfortable","font_size":14,"hotkey":"Alt+V","auto_start":false,"start_minimized":true,"close_to_tray":true,"paused":false,"max_items":10000,"retention_days":0,"max_item_mb":20,"ignored_apps":["1password.exe","bitwarden.exe","keepass.exe","keepassxc.exe","dashlane.exe"],"ignore_patterns":[],"skip_sensitive":true,"link_metadata":false,"sequential_paste":false,"updater_endpoint":"","updater_pubkey":""})
}

impl Database {
    pub fn open(base: PathBuf) -> Result<Self, String> {
        let db = Self {
            db_path: base.join("data/clipboard.db"),
            base_dir: base,
            gate: parking_lot::ReentrantMutex::new(()),
            connections: parking_lot::Mutex::new(Vec::new()),
            connection_generation: std::sync::atomic::AtomicU64::new(0),
            #[cfg(feature = "encryption")]
            encryption_key: parking_lot::Mutex::new(None),
        };
        (|| -> DbResult<()> {
            fs::create_dir_all(db.base_dir.join("data"))?;
            fs::create_dir_all(db.base_dir.join("images"))?;
            fs::create_dir_all(db.base_dir.join("imports"))?;
            encryption::initialize(&db)?;
            let mut conn = db.connection()?;
            schema::migrate(&db, &mut conn)?;
            Ok(())
        })()
        .map_err(|e| e.to_string())?;
        Ok(db)
    }

    pub(crate) fn connection(&self) -> DbResult<ConnectionLease<'_>> {
        let cached = self.connections.lock().pop();
        let conn = if let Some(conn) = cached {
            conn
        } else {
            self.open_connection()?
        };
        Ok(ConnectionLease {
            connection: Some(conn),
            database: self,
            generation: self
                .connection_generation
                .load(std::sync::atomic::Ordering::Relaxed),
        })
    }

    fn open_connection(&self) -> DbResult<Connection> {
        let conn = Connection::open(&self.db_path)?;
        conn.busy_timeout(StdDuration::from_secs(10))?;
        encryption::apply_key(self, &conn)?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        conn.set_prepared_statement_cache_capacity(32);
        Ok(conn)
    }

    #[cfg(feature = "encryption")]
    pub(crate) fn invalidate_connections(&self) {
        self.connection_generation
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.connections.lock().clear();
    }

    pub fn get_setting(&self, key: &str) -> Value {
        let _guard = self.gate.lock();
        self.connection()
            .ok()
            .and_then(|conn| {
                conn.query_row("SELECT value FROM settings WHERE key=?", [key], |r| {
                    r.get::<_, String>(0)
                })
                .optional()
                .ok()
                .flatten()
            })
            .and_then(|v| serde_json::from_str(&v).ok())
            .unwrap_or_else(|| default_settings()[key].clone())
    }

    pub fn get_clip(&self, id: i64) -> Result<Clip, String> {
        let _guard = self.gate.lock();
        self.connection()
            .and_then(|conn| {
                Ok(conn.query_row(
                    "SELECT * FROM clips WHERE id=? AND deleted_at IS NULL",
                    [id],
                    map_row,
                )?)
            })
            .map_err(|e| e.to_string())
    }

    pub fn mark_used(&self, id: i64) -> Result<(), String> {
        let _guard = self.gate.lock();
        self.connection().and_then(|conn| {
            if conn.execute("UPDATE clips SET use_count=use_count+1,last_used_at=? WHERE id=? AND deleted_at IS NULL",params![Utc::now().to_rfc3339(),id])? == 0 { return Err(error("Clip not found")); }
            Ok(())
        }).map_err(|e|e.to_string())
    }

    pub fn capture(&self, value: Value) -> Result<Option<Clip>, String> {
        let _guard = self.gate.lock();
        self.capture_inner(value).map_err(|e| e.to_string())
    }

    fn capture_inner(&self, value: Value) -> DbResult<Option<Clip>> {
        if self.get_setting("paused").as_bool() == Some(true) {
            return Ok(None);
        }
        let cap = self
            .get_setting("max_item_mb")
            .as_u64()
            .unwrap_or(20)
            .saturating_mul(1_048_576);
        if serde_json::to_vec(&value)?.len() as u64 > cap {
            return Ok(None);
        }
        let app = string(&value, "source_app")
            .unwrap_or_default()
            .to_lowercase();
        if self
            .get_setting("ignored_apps")
            .as_array()
            .is_some_and(|apps| {
                apps.iter().filter_map(Value::as_str).any(|rule| {
                    let rule = rule.to_lowercase();
                    app == rule
                        || app
                            .rsplit(['\\', '/'])
                            .next()
                            .map(|s| s.trim_end_matches(".exe"))
                            == Some(rule.trim_end_matches(".exe"))
                })
            })
        {
            return Ok(None);
        }
        let text = string(&value, "content_text").unwrap_or_default();
        let inspected = format!(
            "{}\n{}\n{}\n{}",
            text,
            string(&value, "content_html").unwrap_or_default(),
            string(&value, "content_rtf").unwrap_or_default(),
            value.get("files").map_or(String::new(), Value::to_string)
        );
        for pattern in self
            .get_setting("ignore_patterns")
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
        {
            if Regex::new(pattern)?.is_match(&inspected) {
                return Ok(None);
            }
        }
        let rich_sensitive = format!(
            "Rich clipboard content: {}\n{}",
            string(&value, "content_html").unwrap_or_default(),
            string(&value, "content_rtf").unwrap_or_default()
        );
        if self.get_setting("skip_sensitive").as_bool() == Some(true)
            && (classifier::sensitive(text) || classifier::sensitive(&rich_sensitive))
        {
            return Ok(None);
        }
        if let Some(path) = string(&value, "image_path") {
            let meta = fs::metadata(path)?;
            if !meta.is_file() {
                return Err(error("Captured image is not a regular file"));
            }
            if meta.len() > cap {
                return Ok(None);
            }
        }
        let mut clip = self.normalize(&value)?;
        if clip.size_bytes > cap {
            return Ok(None);
        }
        if clip
            .content_text
            .as_deref()
            .unwrap_or_default()
            .trim()
            .is_empty()
            && clip.content_html.is_none()
            && clip.content_rtf.is_none()
            && clip.image_path.is_none()
            && clip.files.is_empty()
        {
            return Ok(None);
        }
        let mut conn = self.connection()?;
        let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        if let Some(id) = tx
            .query_row(
                "SELECT id FROM clips WHERE hash=? AND deleted_at IS NULL ORDER BY id LIMIT 1",
                [&clip.hash],
                |r| r.get::<_, i64>(0),
            )
            .optional()?
        {
            tx.execute(
                "UPDATE clips SET last_used_at=?,use_count=use_count+1 WHERE id=?",
                params![clip.last_used_at, id],
            )?;
            clip = tx.query_row("SELECT * FROM clips WHERE id=?", [id], map_row)?;
        } else {
            insert_clip(&tx, &mut clip, false)?;
        }
        self.retention(&tx)?;
        tx.commit()?;
        Ok(Some(clip))
    }

    pub(crate) fn normalize(&self, v: &Value) -> DbResult<Clip> {
        let text = alias(v, &["content_text", "full_text", "text", "content"])
            .and_then(Value::as_str)
            .map(str::to_owned);
        let html = string(v, "content_html")
            .or_else(|| string(v, "html"))
            .map(str::to_owned);
        let rtf = string(v, "content_rtf")
            .or_else(|| string(v, "rtf"))
            .map(str::to_owned);
        let image_path = alias(v, &["image_path", "file_path"])
            .and_then(Value::as_str)
            .map(str::to_owned);
        let files: Vec<String> = v["files"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect();
        let declared = alias(v, &["kind", "clip_type", "type"]).and_then(Value::as_str);
        let kind = if image_path.is_some() {
            "image"
        } else if !files.is_empty() {
            "files"
        } else if let Some(kind) =
            declared.filter(|k| matches!(*k, "text" | "link" | "code" | "image" | "files"))
        {
            kind
        } else {
            classifier::classify(text.as_deref().unwrap_or_default())
        }
        .to_owned();
        let mut size = text.as_ref().map_or(0, |s| s.len()) as u64
            + html.as_ref().map_or(0, |s| s.len()) as u64
            + rtf.as_ref().map_or(0, |s| s.len()) as u64
            + files.iter().map(|s| s.len() as u64).sum::<u64>();
        let mut hasher = Sha256::new();
        // Length-prefix each format so format boundaries cannot collide.
        for field in [&text, &html, &rtf] {
            let bytes = field.as_deref().unwrap_or_default().as_bytes();
            hasher.update((bytes.len() as u64).to_le_bytes());
            hasher.update(bytes);
        }
        hasher.update(serde_json::to_vec(&files)?);
        let mut width = v["width"].as_u64().and_then(|n| u32::try_from(n).ok());
        let mut height = v["height"].as_u64().and_then(|n| u32::try_from(n).ok());
        let mut thumbnail = string(v, "thumbnail").map(str::to_owned);
        if let Some(path) = &image_path {
            // Missing files are preserved during migration/import rather than silently losing records.
            match fs::read(path) {
                Ok(bytes) => {
                    size += bytes.len() as u64;
                    if let Ok(img) = decode_image(&bytes) {
                        width = Some(img.width());
                        height = Some(img.height());
                        let rgba = img.to_rgba8();
                        hasher.update(img.width().to_le_bytes());
                        hasher.update(img.height().to_le_bytes());
                        hasher.update(rgba.as_raw());
                        if thumbnail.is_none() {
                            use base64::Engine;
                            let mut png = std::io::Cursor::new(Vec::new());
                            img.thumbnail(256, 256)
                                .write_to(&mut png, image::ImageFormat::Png)?;
                            thumbnail = Some(format!(
                                "data:image/png;base64,{}",
                                base64::engine::general_purpose::STANDARD.encode(png.into_inner())
                            ));
                        }
                    } else {
                        hasher.update(&bytes);
                    }
                }
                Err(_) => {
                    hasher.update(b"missing-image:");
                    hasher.update(path.as_bytes());
                    size += alias(v, &["size_bytes", "file_size"])
                        .and_then(Value::as_u64)
                        .unwrap_or(0);
                }
            }
        }
        let now = Utc::now().to_rfc3339();
        let title = alias(v, &["title", "preview"])
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| {
                if kind == "image" {
                    format!("Image · {} × {}", width.unwrap_or(0), height.unwrap_or(0))
                } else if kind == "files" {
                    format!("{} files", files.len())
                } else {
                    classifier::title(text.as_deref().unwrap_or_default(), &kind)
                }
            });
        Ok(Clip {
            id: v["id"].as_i64().unwrap_or(0),
            kind,
            title,
            content_text: text,
            content_html: html,
            content_rtf: rtf,
            image_path,
            thumbnail,
            files,
            hash: hex(hasher.finalize()),
            source_app: alias(v, &["source_app", "sourceApp", "app", "application"])
                .and_then(Value::as_str)
                .map(str::to_owned),
            source_icon: alias(v, &["source_icon", "sourceIcon"])
                .and_then(Value::as_str)
                .map(str::to_owned),
            link_icon: validate_link_icon(string(v, "link_icon"))?,
            source_title: alias(v, &["source_title", "window_title", "windowTitle"])
                .and_then(Value::as_str)
                .map(str::to_owned),
            width,
            height,
            size_bytes: size,
            pinned: flag(v, "pinned") || flag(v, "isPinned"),
            is_snippet: flag(v, "is_snippet") || flag(v, "isSnippet"),
            collection_id: v["collection_id"].as_i64(),
            use_count: v["use_count"].as_u64().unwrap_or(1),
            created_at: timestamp(
                alias(v, &["created_at", "createdAt", "timestamp", "date"]),
                &now,
            ),
            last_used_at: timestamp(
                alias(
                    v,
                    &[
                        "last_used_at",
                        "lastUsedAt",
                        "created_at",
                        "createdAt",
                        "timestamp",
                        "date",
                    ],
                ),
                &now,
            ),
        })
    }

    pub fn execute(&self, op: &str, payload: Value) -> Result<Value, String> {
        let _guard = self.gate.lock();
        self.execute_inner(op, payload).map_err(|e| e.to_string())
    }

    fn execute_inner(&self, op: &str, p: Value) -> DbResult<Value> {
        if op == "set_encryption" {
            return encryption::set(self, &p);
        }
        let mut conn = self.connection()?;
        match op {
            "get_state" => {
                let mut settings = default_settings();
                let mut stmt = conn.prepare("SELECT key,value FROM settings")?;
                for row in
                    stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
                {
                    let (key, v) = row?;
                    settings[&key] = serde_json::from_str(&v)?;
                }
                let counts=conn.query_row("SELECT COUNT(*),COALESCE(SUM(pinned=1),0),COALESCE(SUM(is_snippet=1),0),COALESCE(SUM(kind='text'),0),COALESCE(SUM(kind='image'),0),COALESCE(SUM(kind='link'),0),COALESCE(SUM(kind='code'),0),COALESCE(SUM(kind='files'),0) FROM clips WHERE deleted_at IS NULL",[],|r|Ok(json!({"all":r.get::<_,i64>(0)?,"pinned":r.get::<_,i64>(1)?,"snippets":r.get::<_,i64>(2)?,"text":r.get::<_,i64>(3)?,"image":r.get::<_,i64>(4)?,"link":r.get::<_,i64>(5)?,"code":r.get::<_,i64>(6)?,"files":r.get::<_,i64>(7)?})))?;
                let mut stmt = conn
                    .prepare("SELECT id,name,icon,color,sort FROM collections ORDER BY sort,id")?;
                let collections=stmt.query_map([],|r|Ok(json!({"id":r.get::<_,i64>(0)?,"name":r.get::<_,String>(1)?,"icon":r.get::<_,Option<String>>(2)?,"color":r.get::<_,Option<String>>(3)?,"sort":r.get::<_,i64>(4)?})))?.collect::<Result<Vec<_>,_>>()?;
                Ok(
                    json!({"settings":settings,"counts":counts,"collections":collections,"encryption":encryption::status(self)}),
                )
            }
            "list_clips" => self.list(&conn, &p),
            "get_clip" => Ok(serde_json::to_value(
                self.get_clip(id(&p)?).map_err(error)?,
            )?),
            "toggle_pin" => {
                let id = id(&p)?;
                if conn.execute(
                    "UPDATE clips SET pinned=NOT pinned WHERE id=? AND deleted_at IS NULL",
                    [id],
                )? == 0
                {
                    return Err(error("Clip not found"));
                }
                Ok(serde_json::to_value(self.get_clip(id).map_err(error)?)?)
            }
            "create_clip" | "save_clip" => {
                let mut v = if op == "save_clip" {
                    serde_json::to_value(self.get_clip(id(&p)?).map_err(error)?)?
                } else {
                    json!({})
                };
                let content_changed = op == "save_clip"
                    && p.get("content_text").is_some_and(|text| {
                        text.as_str().unwrap_or_default()
                            != v["content_text"].as_str().unwrap_or_default()
                    });
                for key in [
                    "title",
                    "content_text",
                    "is_snippet",
                    "collection_id",
                    "link_icon",
                ] {
                    if let Some(value) = p.get(key) {
                        v[key] = value.clone();
                    }
                }
                if content_changed {
                    v["content_html"] = Value::Null;
                    v["content_rtf"] = Value::Null;
                }
                let mut clip = self.normalize(&v)?;
                if clip
                    .content_text
                    .as_deref()
                    .unwrap_or_default()
                    .trim()
                    .is_empty()
                    && clip.content_html.is_none()
                    && clip.content_rtf.is_none()
                    && clip.image_path.is_none()
                    && clip.files.is_empty()
                {
                    return Err(error("Clip content cannot be empty"));
                }
                if clip.title.trim().is_empty() {
                    return Err(error("Title cannot be empty"));
                }
                if clip.size_bytes
                    > self.get_setting("max_item_mb").as_u64().unwrap_or(20) * 1_048_576
                {
                    return Err(error("Clip exceeds maximum item size"));
                }
                let tx = conn.transaction()?;
                if op == "save_clip" {
                    tx.execute("UPDATE clips SET kind=?,title=?,content_text=?,content_html=?,content_rtf=?,hash=?,size_bytes=?,is_snippet=?,collection_id=?,link_icon=? WHERE id=?",params![clip.kind,clip.title,clip.content_text,clip.content_html,clip.content_rtf,clip.hash,i64::try_from(clip.size_bytes)?,clip.is_snippet,clip.collection_id,clip.link_icon,clip.id])?;
                } else {
                    insert_clip(&tx, &mut clip, false)?;
                }
                tx.commit()?;
                Ok(serde_json::to_value(clip)?)
            }
            "delete_clips" | "undo_delete" | "move_clips" => {
                let ids = ids(&p)?;
                let tx = conn.transaction()?;
                let mut changed = 0;
                for id in &ids {
                    changed+= match op { "delete_clips"=>tx.execute("UPDATE clips SET deleted_at=? WHERE id=? AND deleted_at IS NULL",params![Utc::now().to_rfc3339(),id])?,"undo_delete"=>tx.execute("UPDATE clips SET deleted_at=NULL WHERE id=? AND deleted_at IS NOT NULL",[id])?,_=>tx.execute("UPDATE clips SET collection_id=? WHERE id=?",params![p["collection_id"].as_i64(),id])? };
                }
                tx.commit()?;
                Ok(json!({"ids":ids,"changed":changed}))
            }
            "clear_history" => {
                let sql = if p["include_pinned"].as_bool() == Some(true) {
                    "UPDATE clips SET deleted_at=? WHERE deleted_at IS NULL AND is_snippet=0"
                } else {
                    "UPDATE clips SET deleted_at=? WHERE deleted_at IS NULL AND pinned=0 AND is_snippet=0"
                };
                let ids = self.list_ids(
                    &conn,
                    if p["include_pinned"].as_bool() == Some(true) {
                        "deleted_at IS NULL AND is_snippet=0"
                    } else {
                        "deleted_at IS NULL AND pinned=0 AND is_snippet=0"
                    },
                )?;
                let changed = conn.execute(sql, [Utc::now().to_rfc3339()])?;
                Ok(json!({"changed":changed,"ids":ids}))
            }
            "merge_clips" => {
                let ids = ids(&p)?;
                if ids.len() < 2 {
                    return Err(error("Select at least two clips to merge"));
                }
                let clips = ids
                    .iter()
                    .map(|id| self.get_clip(*id).map_err(error))
                    .collect::<DbResult<Vec<_>>>()?;
                if clips.iter().any(|c| c.content_text.is_none()) {
                    return Err(error("Only clips containing text can be merged"));
                }
                let content = clips
                    .iter()
                    .filter_map(|c| c.content_text.as_deref())
                    .collect::<Vec<_>>()
                    .join(string(&p, "separator").unwrap_or("\n\n"));
                self.execute_inner(
                    "create_clip",
                    json!({"content_text":content,"title":format!("Merged {} clips",ids.len())}),
                )
            }
            "create_collection" => {
                let name = valid_name(&p)?;
                conn.execute("INSERT INTO collections(name,icon,color,sort) VALUES(?,?,?,COALESCE((SELECT MAX(sort)+1 FROM collections),0))",params![name,string(&p,"icon"),string(&p,"color")])?;
                Ok(
                    json!({"id":conn.last_insert_rowid(),"name":name,"icon":p["icon"],"color":p["color"],"sort":conn.query_row("SELECT sort FROM collections WHERE id=?",[conn.last_insert_rowid()],|r|r.get::<_,i64>(0))?}),
                )
            }
            "rename_collection" => {
                let id = id(&p)?;
                let name = valid_name(&p)?;
                if conn.execute(
                    "UPDATE collections SET name=? WHERE id=?",
                    params![name, id],
                )? == 0
                {
                    return Err(error("Collection not found"));
                }
                Ok(json!({"id":id,"name":name}))
            }
            "delete_collection" => {
                let changed = conn.execute("DELETE FROM collections WHERE id=?", [id(&p)?])?;
                Ok(json!({"changed":changed}))
            }
            "save_settings" => {
                let values = p
                    .get("settings")
                    .and_then(Value::as_object)
                    .ok_or_else(|| error("settings must be an object"))?;
                validate_settings(values)?;
                let tx = conn.transaction()?;
                for (key, value) in values {
                    tx.execute("INSERT INTO settings(key,value) VALUES(?,?) ON CONFLICT(key) DO UPDATE SET value=excluded.value",params![key,serde_json::to_string(value)?])?;
                }
                tx.commit()?;
                self.execute_inner("get_state", json!({}))
            }
            "storage_info" => self.storage_info(&conn),
            "cleanup" => {
                let tx = conn.transaction()?;
                let retired = self.retention(&tx)?;
                let removed = tx.execute(
                    "DELETE FROM clips WHERE deleted_at IS NOT NULL AND pinned=0 AND is_snippet=0",
                    [],
                )?;
                tx.commit()?;
                conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE); VACUUM;")?;
                let orphans = self.cleanup_images(&conn)?;
                Ok(
                    json!({"message":"Storage cleanup complete","retired":retired,"removed":removed,"orphan_images_removed":orphans}),
                )
            }
            _ => Err(error(format!("Unknown database operation: {op}"))),
        }
    }

    fn list(&self, conn: &Connection, p: &Value) -> DbResult<Value> {
        let mut condition = if string(p, "view") == Some("trash") {
            "deleted_at IS NOT NULL"
        } else {
            "deleted_at IS NULL"
        }
        .to_owned();
        let mut args: Vec<SqlValue> = Vec::new();
        match string(p, "view") {
            Some("pinned") => condition.push_str(" AND pinned=1"),
            Some("snippets") => condition.push_str(" AND is_snippet=1"),
            _ => {}
        }
        for (key, column) in [("kind", "kind"), ("source_app", "source_app")] {
            if let Some(v) = string(p, key).filter(|v| !v.is_empty() && *v != "all") {
                condition.push_str(&format!(" AND {column}=?"));
                args.push(v.to_owned().into());
            }
        }
        if let Some(collection) = p["collection_id"].as_i64() {
            condition.push_str(" AND collection_id=?");
            args.push(collection.into());
        }
        for (key, operator) in [("from", ">="), ("to", "<=")] {
            if let Some(v) = string(p, key).filter(|v| !v.is_empty()) {
                condition.push_str(&format!(" AND created_at{operator}?"));
                let boundary =
                    if key == "to" && chrono::NaiveDate::parse_from_str(v, "%Y-%m-%d").is_ok() {
                        format!("{v}T23:59:59.999999999Z")
                    } else {
                        v.to_owned()
                    };
                args.push(boundary.into());
            }
        }
        let unfiltered_active = condition == "deleted_at IS NULL";
        let mut search = None;
        if let Some(query) = string(p, "query").filter(|q| !q.trim().is_empty()) {
            let fts = query
                .split_whitespace()
                .map(|word| format!("\"{}\"*", word.replace('"', "\"\"")))
                .collect::<Vec<_>>()
                .join(" AND ");
            condition.push_str(" AND id IN (SELECT rowid FROM clips_fts WHERE clips_fts MATCH ?)");
            args.push(fts.clone().into());
            search = Some(fts);
        }
        // FTS rowids are cheap to count directly. Subtract matching trash so normal search
        // does not probe 50k content rows just to discover their live/deleted flag.
        let total: i64 = if let Some(fts) = search.as_ref().filter(|_| unfiltered_active) {
            let total: i64 = conn.query_row(
                "SELECT COUNT(*) FROM clips_fts WHERE clips_fts MATCH ?",
                [fts],
                |r| r.get(0),
            )?;
            let has_trash: bool = conn.query_row(
                "SELECT EXISTS(SELECT 1 FROM clips WHERE deleted_at IS NOT NULL)",
                [],
                |r| r.get(0),
            )?;
            if has_trash {
                let deleted:i64=conn.query_row("SELECT COUNT(*) FROM clips WHERE deleted_at IS NOT NULL AND id IN (SELECT rowid FROM clips_fts WHERE clips_fts MATCH ?)",[fts],|r|r.get(0))?;
                total - deleted
            } else {
                total
            }
        } else {
            let table = if search.is_some() {
                "clips NOT INDEXED"
            } else {
                "clips"
            };
            conn.query_row(
                &format!("SELECT COUNT(*) FROM {table} WHERE {condition}"),
                params_from_iter(args.iter()),
                |r| r.get(0),
            )?
        };
        let sort = match string(p, "sort") {
            Some("oldest") => "created_at ASC,id ASC",
            Some("most_used") => "use_count DESC,last_used_at DESC,id DESC",
            _ => "last_used_at DESC,id DESC",
        };
        args.push(p["limit"].as_i64().unwrap_or(100).clamp(1, 1000).into());
        args.push(p["offset"].as_i64().unwrap_or(0).max(0).into());
        // Small FTS result sets should probe their rowids, not walk every recent row.
        // Broad matches retain the ordered index so paging avoids sorting all matches.
        let table = if search.is_some() && total <= 4096 {
            "clips NOT INDEXED"
        } else {
            "clips"
        };
        let mut stmt = conn.prepare_cached(&format!(
            "SELECT * FROM {table} WHERE {condition} ORDER BY {sort} LIMIT ? OFFSET ?"
        ))?;
        let items = stmt
            .query_map(params_from_iter(args.iter()), map_row)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(json!({"items":items,"total":total}))
    }

    fn list_ids(&self, conn: &Connection, condition: &str) -> DbResult<Vec<i64>> {
        let mut stmt = conn.prepare(&format!("SELECT id FROM clips WHERE {condition}"))?;
        let result = stmt
            .query_map([], |r| r.get(0))?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(result)
    }

    fn retention(&self, conn: &Connection) -> DbResult<usize> {
        let mut changed = 0;
        let days = self.get_setting("retention_days").as_i64().unwrap_or(0);
        if days > 0 {
            let before = (Utc::now() - Duration::days(days)).to_rfc3339();
            changed+=conn.execute("UPDATE clips SET deleted_at=? WHERE deleted_at IS NULL AND pinned=0 AND is_snippet=0 AND last_used_at<?",params![Utc::now().to_rfc3339(),before])?;
        }
        let max = self
            .get_setting("max_items")
            .as_i64()
            .unwrap_or(10000)
            .max(1);
        changed+=conn.execute("UPDATE clips SET deleted_at=? WHERE id IN (SELECT id FROM clips WHERE deleted_at IS NULL AND pinned=0 AND is_snippet=0 ORDER BY last_used_at DESC,id DESC LIMIT -1 OFFSET ?)",params![Utc::now().to_rfc3339(),max])?;
        Ok(changed)
    }

    fn storage_info(&self, conn: &Connection) -> DbResult<Value> {
        let mut stmt=conn.prepare("SELECT kind,COUNT(*),COALESCE(SUM(size_bytes),0) FROM clips WHERE deleted_at IS NULL GROUP BY kind")?;
        let mut breakdown = json!({});
        let mut total = 0;
        for row in stmt.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, i64>(2)?,
            ))
        })? {
            let (kind, count, bytes) = row?;
            total += count;
            breakdown[&kind] = json!({"count":count,"bytes":bytes});
        }
        let db_size_bytes = fs::metadata(&self.db_path)?.len();
        let wal_size_bytes =
            fs::metadata(self.db_path.with_file_name("clipboard.db-wal")).map_or(0, |m| m.len());
        let shm_size_bytes =
            fs::metadata(self.db_path.with_file_name("clipboard.db-shm")).map_or(0, |m| m.len());
        let images_size_bytes = directory_size(&self.base_dir.join("images"))?;
        let imports_size_bytes = directory_size(&self.base_dir.join("imports"))?;
        let data_size_bytes = directory_size(&self.base_dir.join("data"))?;
        let preserved_database_size_bytes =
            data_size_bytes.saturating_sub(db_size_bytes + wal_size_bytes + shm_size_bytes);
        Ok(
            json!({"total_clips":total,"total_images":breakdown["image"]["count"].as_i64().unwrap_or(0),"db_size_bytes":db_size_bytes,"wal_size_bytes":wal_size_bytes,"shm_size_bytes":shm_size_bytes,"preserved_database_size_bytes":preserved_database_size_bytes,"imports_size_bytes":imports_size_bytes,"images_size_bytes":images_size_bytes,"total_size_bytes":data_size_bytes+images_size_bytes+imports_size_bytes,"storage_path":self.base_dir,"breakdown":breakdown,"encryption":encryption::status(self),"trash_count":conn.query_row("SELECT COUNT(*) FROM clips WHERE deleted_at IS NOT NULL",[],|r|r.get::<_,i64>(0))?}),
        )
    }

    fn cleanup_images(&self, conn: &Connection) -> DbResult<usize> {
        let mut stmt = conn.prepare("SELECT image_path FROM clips WHERE image_path IS NOT NULL")?;
        let live: std::collections::HashSet<PathBuf> = stmt
            .query_map([], |r| r.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?
            .into_iter()
            .filter_map(|p| PathBuf::from(p).canonicalize().ok())
            .collect();
        let mut removed = 0;
        let mut pending = vec![self.base_dir.join("images")];
        while let Some(dir) = pending.pop() {
            for entry in fs::read_dir(dir)? {
                let entry = entry?;
                let kind = entry.file_type()?;
                if kind.is_symlink() {
                    continue;
                }
                if kind.is_dir() {
                    pending.push(entry.path());
                } else if kind.is_file() && !live.contains(&entry.path().canonicalize()?) {
                    fs::remove_file(entry.path())?;
                    removed += 1;
                }
            }
        }
        Ok(removed)
    }
}

/// Up to two idle connections keep SQLite's page/statement caches warm. Nested repository
/// calls may borrow a second connection; leases never share an active transaction.
pub(crate) struct ConnectionLease<'a> {
    connection: Option<Connection>,
    database: &'a Database,
    generation: u64,
}
impl std::ops::Deref for ConnectionLease<'_> {
    type Target = Connection;
    fn deref(&self) -> &Connection {
        self.connection.as_ref().expect("connection lease is live")
    }
}
impl std::ops::DerefMut for ConnectionLease<'_> {
    fn deref_mut(&mut self) -> &mut Connection {
        self.connection.as_mut().expect("connection lease is live")
    }
}
impl Drop for ConnectionLease<'_> {
    fn drop(&mut self) {
        if let Some(connection) = self.connection.take() {
            let mut idle = self.database.connections.lock();
            if self.generation
                == self
                    .database
                    .connection_generation
                    .load(std::sync::atomic::Ordering::Relaxed)
                && idle.len() < 2
            {
                idle.push(connection);
            }
        }
    }
}

pub(crate) fn insert_clip(conn: &Connection, clip: &mut Clip, preserve_id: bool) -> DbResult<()> {
    conn.execute("INSERT INTO clips(id,kind,title,content_text,content_html,content_rtf,image_path,thumbnail,files,hash,source_app,source_icon,link_icon,source_title,width,height,size_bytes,pinned,is_snippet,collection_id,use_count,created_at,last_used_at) VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)",params![if preserve_id {Some(clip.id)}else{None},clip.kind,clip.title,clip.content_text,clip.content_html,clip.content_rtf,clip.image_path,clip.thumbnail,serde_json::to_string(&clip.files)?,clip.hash,clip.source_app,clip.source_icon,clip.link_icon,clip.source_title,clip.width,clip.height,i64::try_from(clip.size_bytes)?,clip.pinned,clip.is_snippet,clip.collection_id,i64::try_from(clip.use_count)?,clip.created_at,clip.last_used_at])?;
    clip.id = conn.last_insert_rowid();
    Ok(())
}

pub(crate) fn map_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Clip> {
    Ok(Clip {
        id: row.get("id")?,
        kind: row.get("kind")?,
        title: row.get("title")?,
        content_text: row.get("content_text")?,
        content_html: row.get("content_html")?,
        content_rtf: row.get("content_rtf")?,
        image_path: row.get("image_path")?,
        thumbnail: row.get("thumbnail")?,
        files: serde_json::from_str(&row.get::<_, String>("files")?).unwrap_or_default(),
        hash: row.get("hash")?,
        source_app: row.get("source_app")?,
        source_icon: row.get("source_icon")?,
        link_icon: row.get("link_icon")?,
        source_title: row.get("source_title")?,
        width: row.get("width")?,
        height: row.get("height")?,
        size_bytes: row.get::<_, i64>("size_bytes")?.max(0) as u64,
        pinned: row.get("pinned")?,
        is_snippet: row.get("is_snippet")?,
        collection_id: row.get("collection_id")?,
        use_count: row.get::<_, i64>("use_count")?.max(0) as u64,
        created_at: row.get("created_at")?,
        last_used_at: row.get("last_used_at")?,
    })
}
pub(crate) fn alias<'a>(v: &'a Value, keys: &[&str]) -> Option<&'a Value> {
    keys.iter()
        .find_map(|key| v.get(key).filter(|v| !v.is_null()))
}
fn string<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key).and_then(Value::as_str)
}
fn flag(v: &Value, key: &str) -> bool {
    v[key]
        .as_bool()
        .unwrap_or_else(|| v[key].as_i64() == Some(1))
}
fn timestamp(v: Option<&Value>, fallback: &str) -> String {
    if let Some(v) = v {
        if let Some(s) = v.as_str() {
            if let Ok(t) = chrono::DateTime::parse_from_rfc3339(s) {
                return t.with_timezone(&Utc).to_rfc3339();
            }
            if let Ok(t) = chrono::NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S") {
                return t.and_utc().to_rfc3339();
            }
            return s.to_owned();
        }
        if let Some(n) = v.as_i64() {
            if let Some(t) = chrono::DateTime::<Utc>::from_timestamp_millis(
                if n.unsigned_abs() < 100_000_000_000 {
                    n.saturating_mul(1000)
                } else {
                    n
                },
            ) {
                return t.to_rfc3339();
            }
        }
    }
    fallback.to_owned()
}
fn id(p: &Value) -> DbResult<i64> {
    p["id"]
        .as_i64()
        .filter(|n| *n > 0)
        .ok_or_else(|| error("A valid id is required"))
}
fn ids(p: &Value) -> DbResult<Vec<i64>> {
    let a = p["ids"]
        .as_array()
        .ok_or_else(|| error("ids must be an array"))?;
    if a.is_empty() || a.len() > 10000 {
        return Err(error("Select between 1 and 10000 clips"));
    }
    a.iter()
        .map(|v| {
            v.as_i64()
                .filter(|n| *n > 0)
                .ok_or_else(|| error("Invalid clip id"))
        })
        .collect()
}
fn valid_name(p: &Value) -> DbResult<&str> {
    string(p, "name")
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.chars().count() <= 100)
        .ok_or_else(|| error("Collection name must contain 1–100 characters"))
}
pub(crate) fn validate_settings(values: &serde_json::Map<String, Value>) -> DbResult<()> {
    let defaults = default_settings();
    for (key, value) in values {
        let Some(default) = defaults.get(key) else {
            return Err(error(format!("Unknown setting: {key}")));
        };
        if default.is_boolean() && !value.is_boolean()
            || default.is_string() && !value.is_string()
            || default.is_number() && !value.is_u64()
            || default.is_array() && !value.is_array()
        {
            return Err(error(format!("Invalid value for {key}")));
        }
        match key.as_str() {
            "theme" if !["system", "dark", "light"].contains(&value.as_str().unwrap_or("")) => {
                return Err(error("Invalid theme"))
            }
            "density" if !["comfortable", "compact"].contains(&value.as_str().unwrap_or("")) => {
                return Err(error("Invalid density"))
            }
            "font_size" if !(10..=24).contains(&value.as_u64().unwrap_or(0)) => {
                return Err(error("Font size must be 10–24"))
            }
            "max_items" if !(1..=1_000_000).contains(&value.as_u64().unwrap_or(0)) => {
                return Err(error("History count must be 1–1000000"))
            }
            "max_item_mb" if !(1..=512).contains(&value.as_u64().unwrap_or(0)) => {
                return Err(error("Maximum size must be 1–512 MB"))
            }
            "retention_days" if value.as_u64().unwrap_or(0) > 36500 => {
                return Err(error("Retention is too large"))
            }
            "ignore_patterns" | "ignored_apps" => {
                for pattern in value.as_array().ok_or_else(|| error("Expected array"))? {
                    let s = pattern
                        .as_str()
                        .ok_or_else(|| error("Rules must be strings"))?;
                    if key == "ignore_patterns" {
                        Regex::new(s)?;
                    }
                }
            }
            _ => {}
        }
    }
    Ok(())
}
fn directory_size(path: &Path) -> DbResult<u64> {
    let mut total = 0;
    for entry in fs::read_dir(path)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        if kind.is_symlink() {
            continue;
        }
        if kind.is_dir() {
            total += directory_size(&entry.path())?;
        } else {
            total += entry.metadata()?.len();
        }
    }
    Ok(total)
}

pub(crate) fn decode_image(bytes: &[u8]) -> DbResult<image::DynamicImage> {
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format()?;
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(128 * 1024 * 1024);
    limits.max_image_width = Some(16384);
    limits.max_image_height = Some(16384);
    reader.limits(limits);
    let image = reader.decode()?;
    if u64::from(image.width()) * u64::from(image.height()) > 32_000_000 {
        return Err(error("Image exceeds the 32 megapixel processing limit"));
    }
    Ok(image)
}

pub(crate) fn hex(bytes: impl AsRef<[u8]>) -> String {
    bytes.as_ref().iter().map(|b| format!("{b:02x}")).collect()
}

fn validate_link_icon(value: Option<&str>) -> DbResult<Option<String>> {
    let Some(value) = value else {
        return Ok(None);
    };
    if value.len() > 512 * 1024 {
        return Err(error("Link icon exceeds 512 KB"));
    }
    let encoded = value
        .strip_prefix("data:image/png;base64,")
        .ok_or_else(|| error("Link icon must be an offline PNG data URL"))?;
    use base64::Engine;
    let bytes = base64::engine::general_purpose::STANDARD.decode(encoded)?;
    let icon = decode_image(&bytes)?;
    if icon.width() > 512 || icon.height() > 512 {
        return Err(error("Link icon exceeds 512 pixels"));
    }
    Ok(Some(value.to_owned()))
}
