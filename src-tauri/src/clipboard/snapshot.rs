#[derive(Debug, Clone)]
pub struct Source {
    pub sequence: u32,
    pub app: String,
    pub executable: String,
    pub own: bool,
    pub icon: Option<String>,
    pub title: Option<String>,
}
#[derive(Debug)]
pub struct Snapshot<T> {
    pub source: Source,
    pub content: T,
}
pub fn capture_allowed<T>(
    snapshot: &Snapshot<T>,
    ignored: &[String],
    paused: bool,
    own_sequence: u32,
) -> bool {
    let source = format!("{} {}", snapshot.source.app, snapshot.source.executable).to_lowercase();
    !paused
        && !snapshot.source.own
        && snapshot.source.sequence != own_sequence
        && !ignored
            .iter()
            .any(|app| !app.is_empty() && source.contains(&app.to_lowercase()))
}
#[cfg(test)]
mod tests {
    use super::*;
    fn snapshot(app: &str, sequence: u32, content: &str) -> Snapshot<String> {
        Snapshot {
            source: Source {
                sequence,
                app: app.into(),
                executable: format!("{app}.exe"),
                own: false,
                icon: None,
                title: None,
            },
            content: content.into(),
        }
    }
    #[test]
    fn ignore_policy_uses_the_content_snapshot_even_if_previous_source_was_allowed() {
        let earlier = snapshot("Editor", 40, "allowed A");
        let actual = snapshot("Bitwarden", 41, "secret B");
        let ignored = vec!["bitwarden.exe".into()];
        assert!(capture_allowed(&earlier, &ignored, false, 0));
        assert!(!capture_allowed(&actual, &ignored, false, 0));
        assert_eq!(actual.content, "secret B");
    }
    #[test]
    fn pause_and_self_copy_are_checked_on_the_finished_snapshot() {
        let mut actual = snapshot("Editor", 42, "content");
        assert!(!capture_allowed(&actual, &[], true, 0));
        assert!(!capture_allowed(&actual, &[], false, 42));
        actual.source.own = true;
        assert!(!capture_allowed(&actual, &[], false, 0));
    }
}
