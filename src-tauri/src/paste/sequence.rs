pub fn perform_paste<T, W, F, I>(write: W, focus: F, inject: I) -> Result<(), String>
where
    W: FnOnce() -> Result<T, String>,
    F: FnOnce() -> Result<(), String>,
    I: FnOnce(T) -> Result<(), String>,
{
    let written = write()?;
    focus()?;
    inject(written)
}

pub fn guard_sequence<I>(expected: u32, current: u32, inject: I) -> Result<(), String>
where
    I: FnOnce() -> Result<(), String>,
{
    if expected != current {
        return Err("Clipboard changed while restoring focus; no paste shortcut was sent".into());
    }
    inject()
}
pub fn finalize_write_sequence(
    _during_write: u32,
    after_close: u32,
    owner_is_ours: bool,
    formats_match: bool,
) -> Result<u32, String> {
    if !owner_is_ours || !formats_match {
        return Err("Clipboard was replaced after writing; no paste shortcut was sent".into());
    }
    Ok(after_close)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn windows_synthesized_formats_after_close_get_a_verified_final_sequence() {
        let finalized = finalize_write_sequence(171, 174, true, true).unwrap();
        let mut injected = false;
        guard_sequence(finalized, 174, || {
            injected = true;
            Ok(())
        })
        .unwrap();
        assert!(injected);
    }
    #[test]
    fn post_close_finalization_never_blesses_a_different_writer_or_replaced_content() {
        assert!(finalize_write_sequence(171, 174, false, true).is_err());
        assert!(finalize_write_sequence(171, 174, true, false).is_err());
        assert!(finalize_write_sequence(171, 171, false, true).is_err());
        assert!(finalize_write_sequence(171, 171, true, false).is_err());
    }
    #[test]
    fn clipboard_overwrite_during_focus_restore_prevents_injection() {
        let mut injected = false;
        assert!(guard_sequence(100, 101, || {
            injected = true;
            Ok(())
        })
        .is_err());
        assert!(!injected);
        guard_sequence(100, 100, || {
            injected = true;
            Ok(())
        })
        .unwrap();
        assert!(injected);
    }
    #[test]
    fn injection_is_blocked_when_clipboard_or_focus_fails() {
        let mut injected = false;
        assert!(perform_paste(
            || Err::<(), String>("clipboard locked".into()),
            || Ok(()),
            |_| {
                injected = true;
                Ok(())
            }
        )
        .is_err());
        assert!(!injected);
        assert!(perform_paste(
            || Ok(()),
            || Err("target closed".into()),
            |_| {
                injected = true;
                Ok(())
            }
        )
        .is_err());
        assert!(!injected);
        perform_paste(
            || Ok(()),
            || Ok(()),
            |_| {
                injected = true;
                Ok(())
            },
        )
        .unwrap();
        assert!(injected);
    }
}
