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
pub fn read_if_external<T, E, F>(sequence: u32, own_sequence: u32, read: F) -> Result<Option<T>, E>
where
    F: FnOnce() -> Result<Option<T>, E>,
{
    if sequence != 0 && sequence == own_sequence {
        return Ok(None);
    }
    read()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn own_clipboard_update_never_opens_the_clipboard() {
        let mut opens = 0;
        let captured = read_if_external::<u8, (), _>(174, 174, || {
            opens += 1;
            Ok(Some(1))
        })
        .unwrap();
        assert!(captured.is_none());
        assert_eq!(opens, 0);
    }
    #[test]
    fn external_and_zero_sequences_still_open_and_read() {
        let mut opens = 0;
        for (sequence, own) in [(175, 174), (0, 0), (174, 0)] {
            assert_eq!(
                read_if_external::<u8, (), _>(sequence, own, || {
                    opens += 1;
                    Ok(Some(7))
                })
                .unwrap(),
                Some(7)
            );
        }
        assert_eq!(opens, 3);
    }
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
