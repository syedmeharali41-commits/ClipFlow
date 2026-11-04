use super::*;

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
pub(super) fn string<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key).and_then(Value::as_str)
}
pub(super) fn flag(v: &Value, key: &str) -> bool {
    v[key]
        .as_bool()
        .unwrap_or_else(|| v[key].as_i64() == Some(1))
}
pub(super) fn timestamp(v: Option<&Value>, fallback: &str) -> String {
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
pub(super) fn id(p: &Value) -> DbResult<i64> {
    p["id"]
        .as_i64()
        .filter(|n| *n > 0)
        .ok_or_else(|| error("A valid id is required"))
}
pub(super) fn ids(p: &Value) -> DbResult<Vec<i64>> {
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
pub(super) fn valid_name(p: &Value) -> DbResult<&str> {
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
pub(super) fn directory_size(path: &Path) -> DbResult<u64> {
    let mut total = 0;
    let entries = match fs::read_dir(path) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(0),
        Err(error) => return Err(error.into()),
    };
    for entry in entries {
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => return Err(error.into()),
        };
        let metadata = match entry.metadata() {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => return Err(error.into()),
        };
        let kind = entry.file_type()?;
        if kind.is_symlink() {
            continue;
        }
        if kind.is_dir() {
            total += directory_size(&entry.path())?;
        } else {
            total += metadata.len();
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

pub(super) fn validate_link_icon(value: Option<&str>) -> DbResult<Option<String>> {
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
