pub fn advance(ids: &mut Vec<i64>, pasted: i64) -> bool {
    if ids.first().copied() == Some(pasted) {
        ids.remove(0);
        true
    } else {
        false
    }
}
pub fn complete(ids: &mut Vec<i64>, pasted: i64, expected: Option<i64>) -> bool {
    expected == Some(pasted) && advance(ids, pasted)
}
pub fn validate_expected(ids: &[i64], clip_id: i64, expected: Option<i64>) -> Result<(), String> {
    if let Some(expected) = expected {
        if expected <= 0 || ids.first().copied() != Some(expected) || clip_id != expected {
            return Err("Paste queue changed; retry".into());
        }
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn two_queued_pastes_of_the_same_old_head_cannot_both_proceed() {
        let mut ids = vec![10, 20];
        validate_expected(&ids, 10, Some(10)).unwrap();
        assert!(advance(&mut ids, 10));
        assert!(validate_expected(&ids, 10, Some(10)).is_err());
        assert!(validate_expected(&ids, 20, Some(10)).is_err());
        validate_expected(&ids, 20, Some(20)).unwrap();
    }
    #[test]
    fn direct_paste_does_not_require_the_queue_head() {
        let mut ids = vec![10, 20];
        assert!(!complete(&mut ids, 10, None));
        assert_eq!(ids, vec![10, 20]);
        validate_expected(&[10, 20], 99, None).unwrap();
        validate_expected(&[], 99, None).unwrap();
    }
    #[test]
    fn only_successful_matching_head_advances_shared_queue() {
        let mut ids = vec![10, 20, 30];
        assert!(!advance(&mut ids, 20));
        assert_eq!(ids, vec![10, 20, 30]);
        assert!(advance(&mut ids, 10));
        assert_eq!(ids, vec![20, 30]);
        assert!(!advance(&mut ids, 10));
        assert_eq!(ids, vec![20, 30]);
    }
}
