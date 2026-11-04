use super::*;

impl Database {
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
}
