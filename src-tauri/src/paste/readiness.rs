use std::time::Duration;

pub fn wait_for_release<C, E, P>(mut check: C, mut elapsed: E, mut pause: P) -> Result<(), String>
where
    C: FnMut() -> Result<bool, String>,
    E: FnMut() -> Duration,
    P: FnMut(),
{
    loop {
        if check()? {
            return Ok(());
        }
        if elapsed() >= Duration::from_secs(30) {
            return Err("Paste cancelled after waiting for modifier keys to be released".into());
        }
        pause();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn holding_alt_longer_than_one_second_still_completes_on_release() {
        let clock = Cell::new(Duration::ZERO);
        let result = wait_for_release(
            || Ok(clock.get() >= Duration::from_millis(1500)),
            || clock.get(),
            || clock.set(clock.get() + Duration::from_millis(10)),
        );
        assert!(result.is_ok());
        assert_eq!(clock.get(), Duration::from_millis(1500));
    }

    #[test]
    fn already_released_keys_have_no_delay() {
        wait_for_release(
            || Ok(true),
            || Duration::ZERO,
            || panic!("unnecessary delay"),
        )
        .unwrap();
    }

    #[test]
    fn cancellation_propagates_without_waiting_or_retrying() {
        let result = wait_for_release(
            || Err("Paste cancelled because focus changed".into()),
            || Duration::ZERO,
            || panic!("cancelled operation must stop"),
        );
        assert_eq!(result.unwrap_err(), "Paste cancelled because focus changed");
    }

    #[test]
    fn stuck_keys_have_a_bounded_wait() {
        let clock = Cell::new(Duration::ZERO);
        let result = wait_for_release(
            || Ok(false),
            || clock.get(),
            || clock.set(clock.get() + Duration::from_secs(1)),
        );
        assert!(result.is_err());
        assert!(clock.get() <= Duration::from_secs(30));
    }
}
