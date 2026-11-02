use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Clip {
    pub id: i64,
    pub kind: String,
    pub title: String,
    pub content_text: Option<String>,
    pub content_html: Option<String>,
    pub content_rtf: Option<String>,
    pub image_path: Option<String>,
    pub thumbnail: Option<String>,
    pub files: Vec<String>,
    pub hash: String,
    pub source_app: Option<String>,
    pub source_icon: Option<String>,
    pub link_icon: Option<String>,
    pub source_title: Option<String>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub size_bytes: u64,
    pub pinned: bool,
    pub is_snippet: bool,
    pub collection_id: Option<i64>,
    pub use_count: u64,
    pub created_at: String,
    pub last_used_at: String,
}
