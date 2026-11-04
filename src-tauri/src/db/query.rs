use super::*;

impl Database {
    pub(super) fn list(&self, conn: &Connection, p: &Value) -> DbResult<Value> {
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
}
