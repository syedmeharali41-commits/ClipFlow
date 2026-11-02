use crate::db::Database;
use serde_json::{json, Value};
use std::{io::Read, time::Duration};

pub fn fetch(db: &Database, id: i64) -> Result<Value, String> {
    if db.get_setting("link_metadata").as_bool() != Some(true) {
        return Err("Enable link metadata in Capture settings before fetching a page title".into());
    }
    let clip = db.get_clip(id)?;
    if clip.kind != "link" {
        return Err("Only link clips have page metadata".into());
    }
    let url = crate::settings::validated_url(
        clip.content_text
            .as_deref()
            .ok_or("Link content is missing")?
            .trim(),
    )?;
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(5))
        .redirect(reqwest::redirect::Policy::limited(3))
        .user_agent("ClipFlow/3 (optional page title lookup)")
        .build()
        .map_err(|e| e.to_string())?;
    let response = client
        .get(url)
        .send()
        .map_err(|e| format!("Page title lookup failed: {e}"))?
        .error_for_status()
        .map_err(|e| e.to_string())?;
    if response.content_length().is_some_and(|size| size > 262144) {
        return Err("Page exceeds the 256 KB metadata limit".into());
    }
    if let Some(content_type) = response.headers().get(reqwest::header::CONTENT_TYPE) {
        if !content_type
            .to_str()
            .unwrap_or("")
            .to_ascii_lowercase()
            .contains("text/html")
        {
            return Err("The link did not return HTML".into());
        }
    }
    let page_url = response.url().clone();
    let mut data = Vec::new();
    response
        .take(262145)
        .read_to_end(&mut data)
        .map_err(|e| e.to_string())?;
    if data.len() > 262144 {
        return Err("Page exceeds the 256 KB metadata limit".into());
    }
    let html = String::from_utf8_lossy(&data);
    let title = page_title(&html).ok_or("The page has no readable title")?;
    let icon = if db.get_setting("link_metadata").as_bool() == Some(true) {
        favicon_url(&html, &page_url).and_then(|url| fetch_favicon(&client, url).ok())
    } else {
        None
    };
    // Preserve the user's current content and metadata if the clip changed during the request.
    let current = db.get_clip(id)?;
    if current.content_text != clip.content_text || current.title != clip.title {
        return Err("The link changed while its title was being fetched".into());
    }
    if db.get_setting("link_metadata").as_bool() != Some(true) {
        return Err("Link metadata was disabled during lookup".into());
    }
    let mut update = json!({"id":id,"title":title});
    if let Some(icon) = icon {
        update["link_icon"] = json!(icon);
    }
    db.execute("save_clip", update)?;
    Ok(json!({"message":"Page title updated","title":title}))
}
fn page_title(html: &str) -> Option<String> {
    let pattern = regex::Regex::new(r"(?is)<title\b[^>]*>(.*?)</title\s*>").ok()?;
    let value = pattern.captures(html)?.get(1)?.as_str();
    let tags = regex::Regex::new(r"<[^>]*>").ok()?;
    let value = tags.replace_all(value, "");
    let mut value = value
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&nbsp;", " ");
    let numeric = regex::Regex::new(r"&#(x[0-9a-fA-F]+|[0-9]+);").ok()?;
    value = numeric
        .replace_all(&value, |caps: &regex::Captures<'_>| {
            let text = &caps[1];
            let value = if let Some(hex) = text.strip_prefix('x') {
                u32::from_str_radix(hex, 16).ok()
            } else {
                text.parse::<u32>().ok()
            };
            value
                .and_then(char::from_u32)
                .map(|v| v.to_string())
                .unwrap_or_else(|| caps[0].to_owned())
        })
        .into_owned();
    let title = value
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(180)
        .collect::<String>();
    if title.is_empty() {
        None
    } else {
        Some(title)
    }
}
fn attribute(tag: &str, name: &str) -> Option<String> {
    let attributes = regex::Regex::new(
        r##"(?is)([a-z][a-z0-9:_-]*)\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s"'=<>`]+))"##,
    )
    .ok()?;
    let result = attributes.captures_iter(tag).find_map(|capture| {
        if capture[1].eq_ignore_ascii_case(name) {
            (2..=4)
                .find_map(|group| capture.get(group))
                .map(|value| value.as_str().replace("&amp;", "&"))
        } else {
            None
        }
    });
    result
}
fn favicon_url(html: &str, page: &url::Url) -> Option<url::Url> {
    let base_tags = regex::Regex::new(r"(?is)<base\b[^>]*>").ok()?;
    let base = base_tags
        .find_iter(html)
        .find_map(|tag| {
            attribute(tag.as_str(), "href")
                .and_then(|href| page.join(&href).ok())
                .and_then(|url| crate::settings::validated_url(url.as_str()).ok())
        })
        .unwrap_or_else(|| page.clone());
    let link_tags = regex::Regex::new(r"(?is)<link\b[^>]*>").ok()?;
    for tag in link_tags.find_iter(html) {
        let rel = attribute(tag.as_str(), "rel").unwrap_or_default();
        if !rel
            .split_whitespace()
            .any(|value| value.eq_ignore_ascii_case("icon"))
        {
            continue;
        }
        if let Some(url) = attribute(tag.as_str(), "href")
            .and_then(|href| base.join(&href).ok())
            .and_then(|url| crate::settings::validated_url(url.as_str()).ok())
        {
            return Some(url);
        }
    }
    page.join("/favicon.ico")
        .ok()
        .and_then(|url| crate::settings::validated_url(url.as_str()).ok())
}
fn fetch_favicon(client: &reqwest::blocking::Client, url: url::Url) -> Result<String, String> {
    use base64::Engine;
    let response = client
        .get(url)
        .send()
        .map_err(|e| e.to_string())?
        .error_for_status()
        .map_err(|e| e.to_string())?;
    if response.content_length().is_some_and(|size| size > 131072) {
        return Err("Favicon exceeds 128 KB".into());
    }
    let mut data = Vec::new();
    response
        .take(131073)
        .read_to_end(&mut data)
        .map_err(|e| e.to_string())?;
    if data.len() > 131072 {
        return Err("Favicon exceeds 128 KB".into());
    }
    let mut reader = image::ImageReader::new(std::io::Cursor::new(data))
        .with_guessed_format()
        .map_err(|e| e.to_string())?;
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(1048576);
    limits.max_image_width = Some(256);
    limits.max_image_height = Some(256);
    reader.limits(limits);
    let image = reader.decode().map_err(|e| e.to_string())?;
    if image.width() > 256 || image.height() > 256 {
        return Err("Favicon dimensions exceed 256 pixels".into());
    }
    let mut png = std::io::Cursor::new(Vec::new());
    image
        .thumbnail(32, 32)
        .write_to(&mut png, image::ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    Ok(format!(
        "data:image/png;base64,{}",
        base64::prelude::BASE64_STANDARD.encode(png.into_inner())
    ))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn favicon_resolves_declared_base_and_rejects_executable_schemes() {
        let page = url::Url::parse("https://example.com/docs/page").unwrap();
        assert_eq!(
            favicon_url(
                "<BASE HREF='/assets/'><link href='brand.png' REL='shortcut icon'>",
                &page
            )
            .unwrap()
            .as_str(),
            "https://example.com/assets/brand.png"
        );
        assert_eq!(
            favicon_url("<link rel=icon href='javascript:alert(1)'>", &page)
                .unwrap()
                .as_str(),
            "https://example.com/favicon.ico"
        );
        assert_eq!(
            favicon_url("<link rel=icon href='data:image/png;base64,eA=='>", &page)
                .unwrap()
                .as_str(),
            "https://example.com/favicon.ico"
        );
    }
    #[test]
    fn metadata_title_decodes_entities_and_ignores_markup() {
        assert_eq!(
            page_title("<TITLE>  Docs &amp; tips &#x1f98a; <b>today</b> </TITLE>"),
            Some("Docs & tips 🦊 today".into())
        );
    }
    #[test]
    fn absent_and_empty_titles_do_not_replace_existing_titles() {
        assert_eq!(page_title("<h1>Title</h1>"), None);
        assert_eq!(page_title("<title> \n </title>"), None);
    }
}
