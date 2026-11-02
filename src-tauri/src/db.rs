use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use chrono::Local;
use base64::prelude::BASE64_STANDARD;
use base64::Engine;

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ClipboardItem {
    pub id: i64,
    #[serde(rename = "type")]
    pub clip_type: String, // 'text', 'html', 'image', 'code'
    pub preview: String,
    pub full_text: Option<String>,
    pub file_path: Option<String>,
    pub thumbnail: Option<String>,
    pub char_count: i64,
    pub word_count: i64,
    pub file_size: i64,
    pub source_app: Option<String>,
    pub pinned: bool,
    pub created_at: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ClipCounts {
    pub all: i64,
    pub text: i64,
    pub image: i64,
    pub code: i64,
    pub pinned: i64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct StorageInfo {
    pub total_clips: i64,
    pub total_images: i64,
    pub db_size_bytes: u64,
    pub images_size_bytes: u64,
    pub storage_path: String,
}

pub struct DatabaseManager {
    pub base_dir: PathBuf,
    pub db_path: PathBuf,
}

impl DatabaseManager {
    pub fn init() -> Result<Self, Box<dyn std::error::Error>> {
        let local_app_data = std::env::var("LOCALAPPDATA")
            .unwrap_or_else(|_| ".".to_string());
        let base_dir = PathBuf::from(local_app_data).join("ClipFlow");
        let data_dir = base_dir.join("data");
        let images_dir = base_dir.join("images");
        let clips_dir = base_dir.join("clips");

        fs::create_dir_all(&data_dir)?;
        fs::create_dir_all(&images_dir)?;
        fs::create_dir_all(&clips_dir)?;

        let db_path = data_dir.join("clipboard.db");
        let conn = Connection::open(&db_path)?;

        // WAL mode for maximum performance and concurrent reads
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;

        conn.execute(
            "CREATE TABLE IF NOT EXISTS clips (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                clip_type TEXT NOT NULL,
                preview TEXT NOT NULL,
                full_text TEXT,
                file_path TEXT,
                thumbnail TEXT,
                char_count INTEGER NOT NULL DEFAULT 0,
                word_count INTEGER NOT NULL DEFAULT 0,
                file_size INTEGER NOT NULL DEFAULT 0,
                source_app TEXT,
                pinned INTEGER NOT NULL DEFAULT 0,
                created_at TEXT NOT NULL
            );",
            [],
        )?;

        conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_created_at ON clips(created_at DESC);",
            [],
        )?;
        conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_pinned ON clips(pinned DESC, created_at DESC);",
            [],
        )?;

        // Auto-upgrade any legacy low-res image thumbnails to crystal-clear high-res
        if let Ok(mut stmt) = conn.prepare("SELECT id, file_path FROM clips WHERE clip_type = 'image' AND file_path IS NOT NULL") {
            let rows: Vec<(i64, String)> = stmt
                .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
                .map(|mapped| mapped.flatten().collect())
                .unwrap_or_default();

            for (id, file_path) in rows {
                let path = PathBuf::from(&file_path);
                if path.exists() {
                    if let Ok(bytes) = fs::read(&path) {
                        if let Ok(img) = image::load_from_memory(&bytes) {
                            let (w, h) = (img.width(), img.height());
                            let thumb_bytes = if w <= 960 && h <= 960 {
                                bytes
                            } else {
                                let thumb = img.thumbnail(960, 720);
                                let mut b = Vec::new();
                                let _ = thumb.write_to(&mut std::io::Cursor::new(&mut b), image::ImageFormat::Png);
                                b
                            };
                            let b64 = format!("data:image/png;base64,{}", BASE64_STANDARD.encode(&thumb_bytes));
                            let _ = conn.execute("UPDATE clips SET thumbnail = ? WHERE id = ?", params![b64, id]);
                        }
                    }
                }
            }
        }

        Ok(Self { base_dir, db_path })
    }

    pub fn get_connection(&self) -> Result<Connection, rusqlite::Error> {
        Connection::open(&self.db_path)
    }

    pub fn get_images_dir_for_now(&self) -> Result<PathBuf, std::io::Error> {
        let month = Local::now().format("%Y-%m").to_string();
        let dir = self.base_dir.join("images").join(month);
        fs::create_dir_all(&dir)?;
        Ok(dir)
    }

    pub fn add_text_clip(
        &self,
        text: &str,
        source_app: Option<String>,
    ) -> Result<Option<ClipboardItem>, Box<dyn std::error::Error>> {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return Ok(None);
        }

        let conn = self.get_connection()?;
        
        // Prevent duplicate if same as the latest clip
        let mut stmt = conn.prepare("SELECT full_text FROM clips ORDER BY id DESC LIMIT 1")?;
        let last_text: Result<Option<String>, _> = stmt.query_row([], |row| row.get(0));
        if let Ok(Some(last)) = last_text {
            if last == text {
                return Ok(None);
            }
        }

        let is_code = text.contains("function ") || text.contains("const ") || text.contains("let ") || text.contains("import ") || text.contains("def ") || text.contains("class ") || text.contains("SELECT ") || (text.contains("{") && text.contains("}"));
        let clip_type = if is_code { "code" } else { "text" };
        let char_count = text.chars().count() as i64;
        let word_count = text.split_whitespace().count() as i64;
        let file_size = text.len() as i64;
        let preview = if text.chars().count() > 140 {
            let mut s: String = text.chars().take(140).collect();
            s.push_str("...");
            s
        } else {
            text.to_string()
        };
        let now = Local::now().to_rfc3339();

        conn.execute(
            "INSERT INTO clips (clip_type, preview, full_text, file_path, thumbnail, char_count, word_count, file_size, source_app, pinned, created_at)
             VALUES (?1, ?2, ?3, NULL, NULL, ?4, ?5, ?6, ?7, 0, ?8)",
            params![clip_type, preview, text, char_count, word_count, file_size, source_app, now],
        )?;

        let id = conn.last_insert_rowid();
        Ok(Some(ClipboardItem {
            id,
            clip_type: clip_type.to_string(),
            preview,
            full_text: Some(text.to_string()),
            file_path: None,
            thumbnail: None,
            char_count,
            word_count,
            file_size,
            source_app,
            pinned: false,
            created_at: now,
        }))
    }

    pub fn add_image_clip(
        &self,
        png_bytes: &[u8],
        thumbnail_base64: &str,
        width: u32,
        height: u32,
        source_app: Option<String>,
    ) -> Result<Option<ClipboardItem>, Box<dyn std::error::Error>> {
        let conn = self.get_connection()?;
        let file_size = png_bytes.len() as i64;
        let preview = format!("Image ({} × {})", width, height);

        // Deduplication: prevent duplicate image insertion if same size & resolution within last clip
        let mut stmt = conn.prepare("SELECT file_size, preview FROM clips WHERE clip_type = 'image' ORDER BY id DESC LIMIT 1")?;
        let last_img: Result<(i64, String), _> = stmt.query_row([], |row| Ok((row.get(0)?, row.get(1)?)));
        if let Ok((last_size, last_prev)) = last_img {
            if last_size == file_size && last_prev == preview {
                return Ok(None);
            }
        }

        let images_dir = self.get_images_dir_for_now()?;
        let filename = format!("{}_{}x{}.png", Local::now().format("%Y-%m-%d_%H-%M-%S"), width, height);
        let file_path = images_dir.join(&filename);
        fs::write(&file_path, png_bytes)?;

        let now = Local::now().to_rfc3339();
        let path_str = file_path.to_string_lossy().to_string();

        conn.execute(
            "INSERT INTO clips (clip_type, preview, full_text, file_path, thumbnail, char_count, word_count, file_size, source_app, pinned, created_at)
             VALUES ('image', ?1, NULL, ?2, ?3, 0, 0, ?4, ?5, 0, ?6)",
            params![preview, path_str, thumbnail_base64, file_size, source_app, now],
        )?;

        let id = conn.last_insert_rowid();
        Ok(Some(ClipboardItem {
            id,
            clip_type: "image".to_string(),
            preview,
            full_text: None,
            file_path: Some(path_str),
            thumbnail: Some(thumbnail_base64.to_string()),
            char_count: 0,
            word_count: 0,
            file_size,
            source_app,
            pinned: false,
            created_at: now,
        }))
    }

    pub fn get_counts(&self) -> Result<ClipCounts, rusqlite::Error> {
        let conn = self.get_connection()?;
        let all: i64 = conn.query_row("SELECT COUNT(*) FROM clips", [], |r| r.get(0)).unwrap_or(0);
        let text: i64 = conn.query_row("SELECT COUNT(*) FROM clips WHERE clip_type = 'text'", [], |r| r.get(0)).unwrap_or(0);
        let image: i64 = conn.query_row("SELECT COUNT(*) FROM clips WHERE clip_type = 'image'", [], |r| r.get(0)).unwrap_or(0);
        let code: i64 = conn.query_row("SELECT COUNT(*) FROM clips WHERE clip_type = 'code'", [], |r| r.get(0)).unwrap_or(0);
        let pinned: i64 = conn.query_row("SELECT COUNT(*) FROM clips WHERE pinned = 1", [], |r| r.get(0)).unwrap_or(0);

        Ok(ClipCounts {
            all,
            text,
            image,
            code,
            pinned,
        })
    }

    pub fn get_clips(
        &self,
        query: &str,
        filter_type: &str,
        limit: i64,
        offset: i64,
    ) -> Result<Vec<ClipboardItem>, Box<dyn std::error::Error>> {
        let conn = self.get_connection()?;
        let mut sql = "SELECT id, clip_type, preview, full_text, file_path, thumbnail, char_count, word_count, file_size, source_app, pinned, created_at FROM clips WHERE 1=1".to_string();
        let mut query_params: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();

        if filter_type == "pinned" {
            sql.push_str(" AND pinned = 1");
        } else if filter_type != "all" {
            sql.push_str(" AND clip_type = ?");
            query_params.push(Box::new(filter_type.to_string()));
        }

        if !query.trim().is_empty() {
            sql.push_str(" AND (preview LIKE ? OR (full_text IS NOT NULL AND full_text LIKE ?))");
            let like_str = format!("%{}%", query.trim());
            query_params.push(Box::new(like_str.clone()));
            query_params.push(Box::new(like_str));
        }

        sql.push_str(" ORDER BY pinned DESC, id DESC LIMIT ? OFFSET ?");
        query_params.push(Box::new(limit));
        query_params.push(Box::new(offset));

        let mut stmt = conn.prepare(&sql)?;
        let param_refs: Vec<&dyn rusqlite::ToSql> = query_params.iter().map(|b| b.as_ref()).collect();
        let rows = stmt.query_map(param_refs.as_slice(), Self::map_row)?;

        let mut list = Vec::new();
        for r in rows {
            list.push(r?);
        }
        Ok(list)
    }

    pub fn toggle_pin(&self, id: i64) -> Result<bool, Box<dyn std::error::Error>> {
        let conn = self.get_connection()?;
        let mut stmt = conn.prepare("SELECT pinned FROM clips WHERE id = ?")?;
        let current: i64 = stmt.query_row([id], |row| row.get(0))?;
        let new_state = if current == 1 { 0 } else { 1 };
        conn.execute("UPDATE clips SET pinned = ? WHERE id = ?", params![new_state, id])?;
        Ok(new_state == 1)
    }

    pub fn delete_clip(&self, id: i64) -> Result<(), Box<dyn std::error::Error>> {
        let conn = self.get_connection()?;
        
        // If image, delete physical file
        let mut stmt = conn.prepare("SELECT file_path FROM clips WHERE id = ?")?;
        let path: Result<Option<String>, _> = stmt.query_row([id], |row| row.get(0));
        if let Ok(Some(p)) = path {
            let _ = fs::remove_file(p);
        }

        conn.execute("DELETE FROM clips WHERE id = ?", [id])?;
        Ok(())
    }

    pub fn clear_unpinned(&self) -> Result<(), Box<dyn std::error::Error>> {
        let conn = self.get_connection()?;
        
        // Remove image files for unpinned items
        let mut stmt = conn.prepare("SELECT file_path FROM clips WHERE pinned = 0 AND file_path IS NOT NULL")?;
        let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
        for r in rows.flatten() {
            let _ = fs::remove_file(r);
        }

        conn.execute("DELETE FROM clips WHERE pinned = 0", [])?;
        Ok(())
    }

    pub fn get_storage_info(&self) -> Result<StorageInfo, Box<dyn std::error::Error>> {
        let conn = self.get_connection()?;
        let total_clips: i64 = conn.query_row("SELECT COUNT(*) FROM clips", [], |r| r.get(0))?;
        let total_images: i64 = conn.query_row("SELECT COUNT(*) FROM clips WHERE clip_type = 'image'", [], |r| r.get(0))?;

        let db_size_bytes = fs::metadata(&self.db_path).map(|m| m.len()).unwrap_or(0);

        // Calculate images directory size
        let images_dir = self.base_dir.join("images");
        let mut images_size: u64 = 0;
        if let Ok(entries) = fs::read_dir(images_dir) {
            for entry in entries.flatten() {
                if let Ok(sub) = fs::read_dir(entry.path()) {
                    for f in sub.flatten() {
                        if let Ok(meta) = f.metadata() {
                            images_size += meta.len();
                        }
                    }
                }
            }
        }

        Ok(StorageInfo {
            total_clips,
            total_images,
            db_size_bytes,
            images_size_bytes: images_size,
            storage_path: self.base_dir.to_string_lossy().to_string(),
        })
    }

    fn map_row(row: &rusqlite::Row) -> Result<ClipboardItem, rusqlite::Error> {
        let pinned_int: i64 = row.get(10)?;
        Ok(ClipboardItem {
            id: row.get(0)?,
            clip_type: row.get(1)?,
            preview: row.get(2)?,
            full_text: row.get(3)?,
            file_path: row.get(4)?,
            thumbnail: row.get(5)?,
            char_count: row.get(6)?,
            word_count: row.get(7)?,
            file_size: row.get(8)?,
            source_app: row.get(9)?,
            pinned: pinned_int == 1,
            created_at: row.get(11)?,
        })
    }
}
