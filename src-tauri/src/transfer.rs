//! Versioned offline backups. ZIP entries are read into bounded buffers, never extracted to caller paths.
use crate::db::{
    alias, decode_image, error, insert_clip, map_row, validate_settings, Database, DbResult,
};
use base64::Engine;
use chrono::Utc;
use rusqlite::{params, OptionalExtension};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, HashSet},
    fs::{self, File},
    io::{Read, Write},
    path::{Component, Path},
};
use zip::{write::SimpleFileOptions, ZipArchive, ZipWriter};

const FORMAT: &str = "clipflow-backup";
const MAX_TOTAL: u64 = 512 * 1024 * 1024;
const MAX_ENTRY: u64 = 64 * 1024 * 1024;

pub fn export_archive(db: &Database, path: &Path) -> Result<Value, String> {
    let _guard = db.gate.lock();
    export_inner(db, path).map_err(|e| e.to_string())
}
pub fn import_archive(db: &Database, path: &Path) -> Result<Value, String> {
    let _guard = db.gate.lock();
    import_inner(db, path).map_err(|e| e.to_string())
}

fn export_inner(db: &Database, path: &Path) -> DbResult<Value> {
    let is_json = path
        .extension()
        .and_then(|s| s.to_str())
        .is_some_and(|s| s.eq_ignore_ascii_case("json"));
    if !is_json
        && !path
            .extension()
            .and_then(|s| s.to_str())
            .is_some_and(|s| s.eq_ignore_ascii_case("zip"))
    {
        return Err(error("Choose a .json or .zip backup filename"));
    }
    if path.exists() && path.canonicalize()? == db.db_path.canonicalize()? {
        return Err(error("Cannot overwrite the active database"));
    }
    let conn = db.connection()?;
    let mut stmt = conn.prepare("SELECT * FROM clips ORDER BY id")?;
    let clips = stmt
        .query_map([], |row| {
            Ok((map_row(row)?, row.get::<_, Option<String>>("deleted_at")?))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let state = db.execute("get_state", json!({})).map_err(error)?;
    let mut items = Vec::new();
    let mut assets: HashMap<String, Vec<u8>> = HashMap::new();
    let mut total = 0u64;
    for (clip, deleted_at) in clips {
        let mut item = serde_json::to_value(clip)?;
        item["deleted_at"] = json!(deleted_at);
        if let Some(image) = item["image_path"].as_str().map(str::to_owned) {
            let meta = fs::metadata(&image)
                .map_err(|e| error(format!("Cannot back up referenced image {image}: {e}")))?;
            if meta.len() > MAX_ENTRY {
                return Err(error("An image exceeds the 64 MB backup entry limit"));
            }
            let bytes = fs::read(&image)?;
            total += bytes.len() as u64;
            if total > MAX_TOTAL {
                return Err(error("Backup exceeds the 512 MB safety limit"));
            }
            let key = format!("assets/{}.bin", crate::db::hex(Sha256::digest(&bytes)));
            item["image_path"] = json!(key);
            if is_json {
                item["image_data"] = json!(base64::engine::general_purpose::STANDARD.encode(bytes));
            } else {
                assets.entry(key).or_insert(bytes);
            }
        }
        items.push(item);
    }
    let count = items.len();
    let manifest = json!({"format":FORMAT,"version":2,"exported_at":Utc::now().to_rfc3339(),"clips":items,"collections":state["collections"],"settings":state["settings"]});
    let data = serde_json::to_vec_pretty(&manifest)?;
    if data.len() as u64 > MAX_ENTRY {
        return Err(error("Backup manifest exceeds the 64 MB safety limit"));
    }
    // A failed export leaves the requested destination intact.
    let temporary = path.with_extension(format!("{}.tmp", uuid::Uuid::new_v4()));
    let result = (|| -> DbResult<()> {
        let mut file = File::options()
            .write(true)
            .create_new(true)
            .open(&temporary)?;
        if is_json {
            file.write_all(&data)?;
            file.sync_all()?;
        } else {
            let mut archive = ZipWriter::new(file);
            let options =
                SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
            archive.start_file("manifest.json", options)?;
            archive.write_all(&data)?;
            for (name, bytes) in assets {
                archive.start_file(name, options)?;
                archive.write_all(&bytes)?;
            }
            archive.finish()?.sync_all()?;
        }
        fs::rename(&temporary, path)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result?;
    Ok(
        json!({"message":format!("Exported {count} clips to an unencrypted backup"),"exported":count,"path":path,"encrypted":false}),
    )
}

fn safe_entry(name: &str) -> bool {
    if name.is_empty() || name.contains(['\\', ':', '\0']) || name.starts_with('/') {
        return false;
    }
    Path::new(name)
        .components()
        .all(|c| matches!(c, Component::Normal(_)))
        && !name
            .split('/')
            .any(|s| s == "." || s == ".." || s.is_empty())
}

fn read_bounded(mut reader: impl Read, limit: u64) -> DbResult<Vec<u8>> {
    let mut bytes = Vec::new();
    reader.by_ref().take(limit + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err(error("Import entry exceeds safety size limit"));
    }
    Ok(bytes)
}

fn import_inner(db: &Database, path: &Path) -> DbResult<Value> {
    if fs::metadata(path)?.len() > MAX_TOTAL {
        return Err(error("Import exceeds the 512 MB safety limit"));
    }
    let extension = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if extension != "json" && extension != "zip" {
        return Err(error("Only explicit JSON or ZIP backups can be imported; unknown SQLite/localStorage formats need a source sample"));
    }
    let preserved = db.base_dir.join("imports").join(format!(
        "{}-{}.{}",
        Utc::now().format("%Y%m%dT%H%M%S"),
        uuid::Uuid::new_v4(),
        extension
    ));
    fs::copy(path, &preserved)?;
    let mut assets: HashMap<String, Vec<u8>> = HashMap::new();
    let manifest = if extension == "zip" {
        let mut zip = ZipArchive::new(File::open(&preserved)?)?;
        if zip.len() > 50000 {
            return Err(error("Archive contains too many entries"));
        }
        let mut total = 0u64;
        let mut names = HashSet::new();
        let mut manifest = None;
        for i in 0..zip.len() {
            let mut entry = zip.by_index(i)?;
            let name = entry.name()?.into_owned();
            // Even unused entries are checked; links, traversal and duplicate names are invalid.
            if !safe_entry(if entry.is_dir() {
                name.trim_end_matches('/')
            } else {
                &name
            }) || entry
                .unix_mode()
                .is_some_and(|mode| mode & 0o170000 == 0o120000)
            {
                return Err(error("Unsafe archive entry path or symbolic link"));
            }
            if !names.insert(name.clone()) {
                return Err(error("Duplicate archive entry"));
            }
            if entry.is_dir() {
                continue;
            }
            if entry.size() > MAX_ENTRY || total.saturating_add(entry.size()) > MAX_TOTAL {
                return Err(error("Archive exceeds uncompressed size limits"));
            }
            let bytes = read_bounded(&mut entry, MAX_ENTRY)?;
            total += bytes.len() as u64;
            if total > MAX_TOTAL {
                return Err(error("Actual archive contents exceed aggregate size limit"));
            }
            if name == "manifest.json" || name == "backup.json" {
                if manifest.is_some() {
                    return Err(error("Archive contains multiple manifests"));
                }
                manifest = Some(bytes);
            } else if name.starts_with("assets/") || name.starts_with("images/") {
                assets.insert(name, bytes);
            }
        }
        serde_json::from_slice::<Value>(
            &manifest.ok_or_else(|| error("Archive does not contain manifest.json"))?,
        )?
    } else {
        serde_json::from_slice::<Value>(&read_bounded(File::open(&preserved)?, MAX_ENTRY)?)?
    };
    if let Some(format) = manifest.get("format") {
        if format != FORMAT {
            return Err(error("Unrecognized backup format"));
        }
        if manifest["version"].as_u64() != Some(2) {
            return Err(error("Unsupported backup version"));
        }
    }
    let values = if let Some(values) = manifest.as_array() {
        values.clone()
    } else if let Some(values) =
        alias(&manifest, &["clips", "history", "items"]).and_then(Value::as_array)
    {
        values.clone()
    } else if let Some(data) = manifest.get("data") {
        if let Some(values) = data.as_array() {
            values.clone()
        } else {
            alias(data, &["clips", "history", "items"])
                .and_then(Value::as_array)
                .cloned()
                .ok_or_else(|| error("Unrecognized history envelope"))?
        }
    } else {
        return Err(error(
            "Unrecognized legacy JSON; expected a clips, history or items array",
        ));
    };
    if values.len() > 100000 {
        return Err(error("Import contains too many clips"));
    }
    let mut imported_settings = serde_json::Map::new();
    let mut unsupported_settings = Vec::new();
    let mut excluded_settings = Vec::new();
    if let Some(settings) = manifest.get("settings").and_then(Value::as_object) {
        for (key, value) in settings {
            let canonical = match key.as_str() {
                "autoStart" => "auto_start",
                "maxItems" => "max_items",
                "autoDeleteDays" => "retention_days",
                other => other,
            };
            // Trust roots and machine registrations are configured only through explicit local actions.
            if matches!(
                canonical,
                "updater_endpoint"
                    | "updater_pubkey"
                    | "hotkey"
                    | "auto_start"
                    | "paused"
                    | "start_minimized"
                    | "close_to_tray"
                    | "link_metadata"
            ) {
                excluded_settings.push(canonical.to_owned());
                continue;
            }
            if crate::db::default_settings().get(canonical).is_some() {
                imported_settings.insert(canonical.to_owned(), value.clone());
            } else if manifest["format"] == FORMAT {
                return Err(error(format!("Unrecognized backup setting: {key}")));
            } else {
                unsupported_settings.push(key.clone());
            }
        }
        validate_settings(&imported_settings)?;
    }
    let settings = if imported_settings.is_empty() {
        None
    } else {
        Some(&imported_settings)
    };
    // Validate every item and decode all image payloads before changing the live database.
    let mut normalized = Vec::new();
    let mut new_assets: HashMap<String, Vec<u8>> = HashMap::new();
    let mut missing_images = 0;
    let mut decoded_size = 0u64;
    let mut encoded_assets_size = 0u64;
    for mut value in values {
        if !value.is_object()
            || alias(
                &value,
                &[
                    "content_text",
                    "full_text",
                    "text",
                    "content",
                    "content_html",
                    "html",
                    "content_rtf",
                    "rtf",
                    "image_path",
                    "file_path",
                    "image_data",
                    "data_url",
                    "files",
                ],
            )
            .is_none()
        {
            return Err(error(
                "Unrecognized clipboard item; original import has been preserved",
            ));
        }
        let image_ref = alias(&value, &["image_path", "file_path"])
            .and_then(Value::as_str)
            .map(str::to_owned);
        let embedded = alias(&value, &["image_data", "data_url"])
            .and_then(Value::as_str)
            .map(str::to_owned)
            .or_else(|| image_ref.clone().filter(|s| s.starts_with("data:image/")));
        let bytes = if let Some(data) = embedded {
            let encoded = if data.starts_with("data:") {
                data.split_once(",")
                    .ok_or_else(|| error("Invalid image data URL"))?
                    .1
            } else {
                data.as_str()
            };
            if encoded.len() as u64 > MAX_ENTRY * 4 / 3 + 8 {
                return Err(error("Embedded image exceeds size limit"));
            }
            Some(base64::engine::general_purpose::STANDARD.decode(encoded)?)
        } else if let Some(reference) = &image_ref {
            if let Some(bytes) = assets.get(reference) {
                Some(bytes.clone())
            } else if extension == "zip" {
                return Err(error(format!(
                    "Archive is missing referenced image: {reference}"
                )));
            } else {
                let source = if Path::new(reference).is_absolute() {
                    Path::new(reference).to_path_buf()
                } else {
                    path.parent()
                        .unwrap_or_else(|| Path::new("."))
                        .join(reference)
                };
                if source.is_file() {
                    Some(read_bounded(File::open(source)?, MAX_ENTRY)?)
                } else {
                    missing_images += 1;
                    None
                }
            }
        } else {
            None
        };
        if let Some(bytes) = bytes {
            decoded_size += bytes.len() as u64;
            if decoded_size > MAX_TOTAL {
                return Err(error("Decoded images exceed safety limit"));
            }
            // Re-encode to PNG, validating the image and eliminating untrusted file extensions.
            let image = decode_image(&bytes)?;
            let mut png = std::io::Cursor::new(Vec::new());
            image.write_to(&mut png, image::ImageFormat::Png)?;
            let bytes = png.into_inner();
            encoded_assets_size += bytes.len() as u64;
            if bytes.len() as u64 > MAX_ENTRY || encoded_assets_size > MAX_TOTAL {
                return Err(error("Re-encoded images exceed archive safety limits"));
            }
            let filename = format!("{}.png", crate::db::hex(Sha256::digest(&bytes)));
            let local = db.base_dir.join("images/imported").join(&filename);
            value["image_path"] = json!(local);
            new_assets.insert(filename, bytes);
        }
        normalized.push(value);
    }
    let mut conn = db.connection()?;
    let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let mut collection_map = HashMap::new();
    if let Some(collections) = manifest["collections"].as_array() {
        for c in collections {
            let name = c["name"]
                .as_str()
                .filter(|s| !s.trim().is_empty() && s.chars().count() <= 100)
                .ok_or_else(|| error("Invalid imported collection"))?;
            let existing = tx
                .query_row(
                    "SELECT id FROM collections WHERE name=? ORDER BY id LIMIT 1",
                    [name],
                    |r| r.get::<_, i64>(0),
                )
                .optional()?;
            let id = if let Some(id) = existing {
                id
            } else {
                tx.execute(
                    "INSERT INTO collections(name,icon,color,sort) VALUES(?,?,?,?)",
                    params![
                        name,
                        c["icon"].as_str(),
                        c["color"].as_str(),
                        c["sort"].as_i64().unwrap_or(0)
                    ],
                )?;
                tx.last_insert_rowid()
            };
            if let Some(old) = c["id"].as_i64() {
                collection_map.insert(old, id);
            }
        }
    }
    // Asset writes use content-addressed paths owned by ClipFlow. Never overwrite user-selected paths.
    let image_dir = db.base_dir.join("images/imported");
    fs::create_dir_all(&image_dir)?;
    let mut created = Vec::new();
    let operation = (|| -> DbResult<(usize, usize)> {
        for (name, bytes) in new_assets {
            let dest = image_dir.join(name);
            if !dest.exists() {
                let mut f = File::options().write(true).create_new(true).open(&dest)?;
                created.push(dest);
                f.write_all(&bytes)?;
            } else if fs::metadata(&dest)?.len() != bytes.len() as u64
                || read_bounded(File::open(&dest)?, MAX_ENTRY)? != bytes
            {
                return Err(error("An existing managed image does not match its content-addressed filename; import was not applied"));
            }
        }
        let mut imported = 0;
        let mut duplicates = 0;
        for mut value in normalized {
            value["collection_id"] = value["collection_id"]
                .as_i64()
                .and_then(|id| collection_map.get(&id))
                .map_or(Value::Null, |id| json!(id));
            let mut clip = db.normalize(&value)?;
            let existing = tx
                .query_row(
                    "SELECT id FROM clips WHERE hash=? AND deleted_at IS NULL LIMIT 1",
                    [&clip.hash],
                    |r| r.get::<_, i64>(0),
                )
                .optional()?;
            // Preserve every record in an explicit backup, including same-content snippets with distinct titles.
            if manifest["format"] != FORMAT && existing.is_some() {
                duplicates += 1;
                continue;
            }
            insert_clip(&tx, &mut clip, false)?;
            if let Some(deleted) = value["deleted_at"].as_str() {
                tx.execute(
                    "UPDATE clips SET deleted_at=? WHERE id=?",
                    params![deleted, clip.id],
                )?;
            }
            imported += 1;
        }
        if let Some(settings) = settings {
            for (key, value) in settings {
                tx.execute("INSERT INTO settings(key,value) VALUES(?,?) ON CONFLICT(key) DO UPDATE SET value=excluded.value",params![key,serde_json::to_string(value)?])?;
            }
        }
        Ok((imported, duplicates))
    })();
    match operation {
        Ok((imported, duplicates)) => {
            if let Err(e) = tx.commit() {
                for path in created {
                    let _ = fs::remove_file(path);
                }
                return Err(e.into());
            }
            Ok(
                json!({"message":format!("Imported {imported} clips; kept local updater trust, hotkey, startup, pause, window and network settings"),"imported":imported,"duplicates":duplicates,"missing_images":missing_images,"unsupported_settings":unsupported_settings,"excluded_settings":excluded_settings,"preserved_input":preserved}),
            )
        }
        Err(e) => {
            drop(tx);
            for path in created {
                let _ = fs::remove_file(path);
            }
            Err(e)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn database() -> Database {
        Database::open(
            std::env::temp_dir().join(format!("clipflow-transfer-{}", uuid::Uuid::new_v4())),
        )
        .unwrap()
    }
    #[test]
    fn rejects_archive_traversal_without_mutating_database() {
        let db = database();
        let path = db.base_dir.join("evil.zip");
        let mut zip = ZipWriter::new(File::create(&path).unwrap());
        zip.start_file("../outside.png", SimpleFileOptions::default())
            .unwrap();
        zip.write_all(b"evil").unwrap();
        zip.finish().unwrap();
        assert!(import_archive(&db, &path).unwrap_err().contains("Unsafe"));
        assert_eq!(db.execute("list_clips", json!({})).unwrap()["total"], 0);
        assert!(!db.base_dir.parent().unwrap().join("outside.png").exists());
    }
    #[test]
    fn json_and_zip_roundtrip_images_rich_text_and_collections() {
        let source = database();
        let target = database();
        let image_path = source.base_dir.join("images/test.png");
        image::RgbaImage::from_pixel(3, 2, image::Rgba([255, 0, 0, 255]))
            .save(&image_path)
            .unwrap();
        let image = source
            .capture(json!({"image_path":image_path,"source_app":"Paint"}))
            .unwrap()
            .unwrap();
        let c = source
            .execute("create_collection", json!({"name":"Replies"}))
            .unwrap();
        let text=source.capture(json!({"content_text":"rich content","content_html":"<b>rich content</b>","content_rtf":"{\\rtf1 rich content}"})).unwrap().unwrap();
        source
            .execute(
                "move_clips",
                json!({"ids":[text.id],"collection_id":c["id"]}),
            )
            .unwrap();
        source
            .execute("toggle_pin", json!({"id":image.id}))
            .unwrap();
        for extension in ["json", "zip"] {
            let path = source.base_dir.join(format!("backup.{extension}"));
            export_archive(&source, &path).unwrap();
            let destination = if extension == "json" {
                &target
            } else {
                &database()
            };
            let result = import_archive(destination, &path).unwrap();
            assert_eq!(result["imported"], 2);
            let clips = destination.execute("list_clips", json!({})).unwrap();
            let restored = clips["items"]
                .as_array()
                .unwrap()
                .iter()
                .find(|v| v["kind"] == "image")
                .unwrap();
            assert!(Path::new(restored["image_path"].as_str().unwrap()).exists());
            assert_eq!(restored["hash"], image.hash);
            let rich = clips["items"]
                .as_array()
                .unwrap()
                .iter()
                .find(|v| v["content_text"] == "rich content")
                .unwrap();
            assert_eq!(rich["content_html"], "<b>rich content</b>");
            assert!(!rich["collection_id"].is_null());
        }
    }
    #[test]
    fn legacy_envelopes_preserve_source_and_reject_unknown_input() {
        let db = database();
        let path = db.base_dir.join("legacy.json");
        fs::write(&path,br#"{"history":[{"type":"text","full_text":"legacy note","preview":"Keep title","pinned":1,"created_at":1704067200000}]}"#).unwrap();
        assert_eq!(import_archive(&db, &path).unwrap()["imported"], 1);
        assert!(fs::read_dir(db.base_dir.join("imports"))
            .unwrap()
            .next()
            .is_some());
        fs::write(&path, br#"{"unrelated":true}"#).unwrap();
        assert!(import_archive(&db, &path).is_err());
        assert_eq!(db.execute("list_clips", json!({})).unwrap()["total"], 1);
    }

    #[test]
    fn invalid_item_rolls_back_entire_import_and_leaves_existing_clips() {
        let db = database();
        db.capture(json!({"content_text":"existing clip"})).unwrap();
        let path = db.base_dir.join("invalid.json");
        fs::write(&path,br#"{"clips":[{"content_text":"first valid"},{"unrecognized":"opaque"}],"collections":[{"id":1,"name":"Must not appear"}]}"#).unwrap();
        assert!(import_archive(&db, &path).is_err());
        assert_eq!(db.execute("list_clips", json!({})).unwrap()["total"], 1);
        assert_eq!(
            db.execute("get_state", json!({})).unwrap()["collections"]
                .as_array()
                .unwrap()
                .len(),
            0
        );
    }

    #[test]
    fn import_preserves_local_updater_trust_and_runtime_registration_settings() {
        let db = database();
        let local = json!({"updater_endpoint":"https://trusted.example/update","updater_pubkey":"trusted-local-key","hotkey":"Ctrl+Alt+V","auto_start":false,"paused":true,"start_minimized":true,"close_to_tray":true,"link_metadata":false});
        db.execute("save_settings", json!({"settings":local}))
            .unwrap();
        let file = db.base_dir.join("settings.json");
        fs::write(&file,serde_json::to_vec(&json!({"format":FORMAT,"version":2,"clips":[{"content_text":"portable clip"}],"settings":{"theme":"light","updater_endpoint":"https://untrusted.example/update","updater_pubkey":"untrusted-key","hotkey":"Alt+Q","auto_start":true,"paused":false,"start_minimized":false,"close_to_tray":false,"link_metadata":true}})).unwrap()).unwrap();
        let result = import_archive(&db, &file).unwrap();
        assert_eq!(result["imported"], 1);
        for (key, value) in local.as_object().unwrap() {
            assert_eq!(
                db.get_setting(key),
                *value,
                "local setting {key} must not be overwritten"
            );
        }
        assert_eq!(db.get_setting("theme"), "light");
        assert!(result["excluded_settings"].as_array().unwrap().len() >= 8);
    }
}
