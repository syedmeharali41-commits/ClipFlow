//! On-demand readable snapshots. The SQLite database remains the live history.
use crate::db::{map_row, Database, DbResult};
use chrono::{DateTime, Local};
use serde_json::{json, Value};
use std::{
    fs,
    io::{BufWriter, Write},
    path::Path,
};

fn escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn local_date(value: &str) -> (String, String) {
    DateTime::parse_from_rfc3339(value)
        .map(|date| {
            let date = date.with_timezone(&Local);
            (
                date.format("%Y-%m-%d").to_string(),
                date.format("%d %b %Y, %I:%M %p %:z").to_string(),
            )
        })
        .unwrap_or_else(|_| ("Unknown date".into(), value.into()))
}

fn image_reference(root: &Path, image: &str) -> Option<String> {
    let image = Path::new(image).canonicalize().ok()?;
    let managed = root.join("images").canonicalize().ok()?;
    if !image.starts_with(managed) || !image.is_file() {
        return None;
    }
    let report = url::Url::from_directory_path(root.join("history").canonicalize().ok()?).ok()?;
    report.make_relative(&url::Url::from_file_path(image).ok()?)
}

pub fn export(db: &Database) -> Result<Value, String> {
    export_inner(db).map_err(|error| error.to_string())
}

fn export_inner(db: &Database) -> DbResult<Value> {
    let folder = db.base_dir.join("history");
    fs::create_dir_all(&folder)?;
    let destination = folder.join("index.html");
    let temporary = folder.join(format!(".history-{}.tmp", uuid::Uuid::new_v4()));
    let theme = if db.get_setting("theme") == "light" {
        "light"
    } else {
        "dark"
    };
    let result = (|| -> DbResult<Value> {
        // A WAL read snapshot allows capture writes to continue during export.
        let mut conn = db.connection()?;
        let tx = conn.transaction()?;
        let collections = {
            let mut statement = tx.prepare("SELECT id,name FROM collections")?;
            let rows = statement.query_map([], |row| {
                Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
            })?;
            rows.collect::<Result<std::collections::HashMap<_, _>, _>>()?
        };
        let total: i64 = tx.query_row(
            "SELECT COUNT(*) FROM clips WHERE deleted_at IS NULL",
            [],
            |row| row.get(0),
        )?;
        let file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)?;
        let mut out = BufWriter::new(file);
        write!(out, "<!doctype html><html lang=\"en\" data-theme=\"{theme}\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; img-src file: data:; style-src 'unsafe-inline'; script-src 'unsafe-inline'; base-uri 'none'; form-action 'none'\"><title>ClipFlow history</title><style>{STYLE}</style></head><body><main><header><h1>ClipFlow history</h1><p>{total} saved clips. Snapshot created {}.</p><p>This readable copy is unencrypted. Re-export from ClipFlow to update it.</p><div class=\"filters\"><input id=\"search\" type=\"search\" placeholder=\"Search history…\" aria-label=\"Search history\"><select id=\"kind\" aria-label=\"Content type\"><option value=\"all\">All types</option><option value=\"text\">Text</option><option value=\"image\">Images</option><option value=\"link\">Links</option><option value=\"code\">Code</option><option value=\"files\">Files</option></select></div><p id=\"matches\" role=\"status\">Showing {total} clips</p></header>", escape(&Local::now().format("%d %b %Y, %I:%M %p %:z").to_string()))?;
        let mut statement = tx.prepare(
            "SELECT * FROM clips WHERE deleted_at IS NULL ORDER BY created_at DESC,id DESC",
        )?;
        let mut current = String::new();
        for item in statement.query_map([], map_row)? {
            let clip = item?;
            let (day, captured) = local_date(&clip.created_at);
            if current != day {
                if !current.is_empty() {
                    write!(out, "</section>")?;
                }
                write!(out, "<section class=\"day\"><h2>{}</h2>", escape(&day))?;
                current = day;
            }
            write!(out, "<article class=\"clip\" data-kind=\"{}\"><div class=\"meta\"><time datetime=\"{}\">{}</time><span>{}</span><span>{}</span>{}{}</div><h3>{}</h3>", escape(&clip.kind), escape(&clip.created_at), escape(&captured), escape(clip.source_app.as_deref().unwrap_or("No source recorded")), escape(&clip.kind), if clip.pinned { "<span>Pinned</span>" } else { "" }, if clip.is_snippet { "<span>Snippet</span>" } else { "" }, escape(&clip.title))?;
            if let Some(collection) = clip.collection_id.and_then(|id| collections.get(&id)) {
                write!(
                    out,
                    "<p class=\"meta\">Collection: {}</p>",
                    escape(collection)
                )?;
            }
            if let Some(image) = clip
                .image_path
                .as_deref()
                .and_then(|image| image_reference(&db.base_dir, image))
            {
                write!(
                    out,
                    "<img src=\"{}\" alt=\"{}\" loading=\"lazy\" decoding=\"async\">",
                    escape(&image),
                    escape(&clip.title)
                )?;
            }
            if let Some(text) = &clip.content_text {
                write!(out, "<pre>{}</pre>", escape(text))?;
            } else if let Some(html) = &clip.content_html {
                write!(
                    out,
                    "<details><summary>Original formatted content</summary><pre>{}</pre></details>",
                    escape(html)
                )?;
            } else if let Some(rtf) = &clip.content_rtf {
                write!(
                    out,
                    "<details><summary>Original RTF content</summary><pre>{}</pre></details>",
                    escape(rtf)
                )?;
            }
            if !clip.files.is_empty() {
                write!(out, "<ul>")?;
                for file in &clip.files {
                    write!(out, "<li>{}</li>", escape(file))?;
                }
                write!(out, "</ul>")?;
            }
            write!(out, "</article>")?;
        }
        if !current.is_empty() {
            write!(out, "</section>")?;
        }
        if total == 0 {
            write!(out, "<p>No clipboard history has been saved.</p>")?;
        }
        write!(out, "<footer>Full restorable backups, including images, are available as JSON or ZIP from ClipFlow. This page references images in the same ClipFlow data folder.</footer></main><script>{SCRIPT}</script></body></html>")?;
        out.flush()?;
        out.get_ref().sync_all()?;
        drop(out);
        drop(statement);
        tx.commit()?;
        fs::rename(&temporary, &destination)?;
        Ok(
            json!({"path":destination,"exported":total,"encrypted":false,"message":format!("Readable history exported: {total} clips")}),
        )
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

const STYLE: &str = r#"
:root{--bg:#141a1f;--surface:#1f292d;--ink:#f2f5f4;--muted:#a3b0ac;--line:#43534e;--accent:#8ce5b8;--font:'Segoe UI',system-ui,sans-serif;--mono:ui-monospace,monospace}
:root[data-theme=light]{--bg:#faf8f5;--surface:#fffefa;--ink:#1b211d;--muted:#5b655f;--line:#c4cdc3;--accent:#205734}
*{box-sizing:border-box}html,body{overflow-x:clip}body{margin:0;background:var(--bg);color:var(--ink);font:16px/1.6 var(--font)}main{max-width:920px;margin:auto;padding:40px 24px}h1{font-size:32px;margin:0}h2{font-size:20px;margin:36px 0 12px}h3{font-size:17px;margin:12px 0;overflow-wrap:break-word;min-width:0}header p,.meta,footer{color:var(--muted)}.filters{display:flex;gap:12px;margin-top:24px}.filters input{flex:1;min-width:0}.filters input,.filters select{font:inherit;color:var(--ink);background:var(--surface);border:1px solid var(--line);border-radius:8px;padding:10px 12px}:focus-visible{outline:2px solid var(--accent);outline-offset:3px}.clip{background:var(--surface);border:1px solid var(--line);border-radius:12px;padding:20px;margin:12px 0}.meta{display:flex;flex-wrap:wrap;gap:8px 20px;font-size:13px}pre{font:inherit;white-space:pre-wrap;overflow-wrap:anywhere;margin-bottom:0}[data-kind=code] pre{font:14px/1.6 var(--mono)}img{display:block;max-width:100%;max-height:360px;object-fit:contain;margin-top:16px}li{overflow-wrap:anywhere}summary{cursor:pointer}footer{margin-top:40px;font-size:14px}[hidden]{display:none!important}@media(max-width:500px){main{padding:24px 16px}.filters{flex-direction:column}.clip{padding:16px}}
"#;

const SCRIPT: &str = r#"
const search=document.getElementById('search'),kind=document.getElementById('kind'),rows=Array.from(document.querySelectorAll('.clip'));let timer;
function filter(){const query=search.value.trim().toLocaleLowerCase();let count=0;for(const row of rows){row.hidden=!(kind.value==='all'||row.dataset.kind===kind.value)||!row.textContent.toLocaleLowerCase().includes(query);if(!row.hidden)count++}for(const day of document.querySelectorAll('.day'))day.hidden=!Array.from(day.querySelectorAll('.clip')).some(row=>!row.hidden);document.getElementById('matches').textContent='Showing '+count+' clips'}
search.addEventListener('input',()=>{clearTimeout(timer);timer=setTimeout(filter,100)});kind.addEventListener('change',filter);
"#;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn history_contains_saved_content_escaped_and_no_deleted_records() {
        let folder = tempfile::tempdir().unwrap();
        let db = Database::open(folder.path().join("ClipFlow")).unwrap();
        let clip = db.execute("create_clip", json!({"title":"<script>alert(1)</script>","content_text":"Private <b>text</b> & content","is_snippet":true})).unwrap();
        let deleted = db
            .execute(
                "create_clip",
                json!({"title":"Deleted item","content_text":"Do not export deleted history"}),
            )
            .unwrap();
        db.execute("delete_clips", json!({"ids":[deleted["id"]]}))
            .unwrap();
        let result = export(&db).unwrap();
        assert_eq!(result["exported"], 1);
        let html = fs::read_to_string(result["path"].as_str().unwrap()).unwrap();
        assert!(html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
        assert!(html.contains("Private &lt;b&gt;text&lt;/b&gt; &amp; content"));
        assert!(!html.contains("Do not export deleted history"));
        db.execute(
            "save_clip",
            json!({"id":clip["id"],"content_text":"Updated content"}),
        )
        .unwrap();
        export(&db).unwrap();
        assert!(fs::read_to_string(result["path"].as_str().unwrap())
            .unwrap()
            .contains("Updated content"));
    }

    #[test]
    fn image_references_stay_inside_managed_images() {
        let folder = tempfile::tempdir().unwrap();
        let db = Database::open(folder.path().join("ClipFlow")).unwrap();
        let image = db.base_dir.join("images/one & two.png");
        fs::write(&image, b"image bytes").unwrap();
        let reference = image_reference(&db.base_dir, image.to_str().unwrap()).unwrap();
        assert!(reference.starts_with("../images/"));
        assert!(reference.contains("one%20&%20two.png"));
        let outside = folder.path().join("outside.png");
        fs::write(&outside, b"outside").unwrap();
        assert!(image_reference(&db.base_dir, outside.to_str().unwrap()).is_none());
    }
}
