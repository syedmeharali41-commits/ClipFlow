use super::*;

impl Database {
    pub(super) fn list_ids(&self, conn: &Connection, condition: &str) -> DbResult<Vec<i64>> {
        let mut stmt = conn.prepare(&format!("SELECT id FROM clips WHERE {condition}"))?;
        let result = stmt
            .query_map([], |r| r.get(0))?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(result)
    }

    pub(super) fn retention(&self, conn: &Connection) -> DbResult<usize> {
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

    pub(super) fn storage_info(&self, conn: &Connection) -> DbResult<Value> {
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
        let folders: serde_json::Map<String, Value> = crate::storage::FOLDERS
            .iter()
            .map(|(label, name)| ((*label).to_owned(), json!(self.base_dir.join(name))))
            .collect();
        let history_size_bytes = directory_size(&self.base_dir.join("history"))?;
        let backups_size_bytes = directory_size(&self.base_dir.join("backups"))?;
        let cache_size_bytes = directory_size(&self.base_dir.join("caches"))?;
        let total_size_bytes = directory_size(&self.base_dir)?;
        Ok(
            json!({"total_clips":total,"total_images":breakdown["image"]["count"].as_i64().unwrap_or(0),"db_size_bytes":db_size_bytes,"wal_size_bytes":wal_size_bytes,"shm_size_bytes":shm_size_bytes,"preserved_database_size_bytes":preserved_database_size_bytes,"imports_size_bytes":imports_size_bytes,"images_size_bytes":images_size_bytes,"history_size_bytes":history_size_bytes,"backups_size_bytes":backups_size_bytes,"cache_size_bytes":cache_size_bytes,"total_size_bytes":total_size_bytes,"storage_path":self.base_dir,"folders":folders,"breakdown":breakdown,"encryption":encryption::status(self),"trash_count":conn.query_row("SELECT COUNT(*) FROM clips WHERE deleted_at IS NOT NULL",[],|r|r.get::<_,i64>(0))?}),
        )
    }

    pub(super) fn cleanup_images(&self, conn: &Connection) -> DbResult<usize> {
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
