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

mod capture;
mod encryption;
mod maintenance;
mod mapping;
mod query;
mod schema;
pub(crate) use mapping::{alias, decode_image, hex, insert_clip, map_row, validate_settings};
use mapping::{directory_size, flag, id, ids, string, timestamp, valid_name, validate_link_icon};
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
    json!({"theme":"dark","density":"comfortable","font_size":14,"hotkey":"Alt+V","auto_start":false,"start_minimized":true,"close_to_tray":true,"paused":false,"max_items":10000,"retention_days":0,"max_item_mb":20,"ignored_apps":["1password.exe","bitwarden.exe","keepass.exe","keepassxc.exe","dashlane.exe"],"ignore_patterns":[],"skip_sensitive":true,"link_metadata":false,"sequential_paste":false,"updater_endpoint":"","updater_pubkey":""})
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
            crate::storage::prepare(&db.base_dir)?;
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
        conn.pragma_update(None, "synchronous", "NORMAL")?;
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
