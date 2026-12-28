//! Keep a host's initial port reset from destroying the new FunctionFS lease.
//! Once a byte has crossed into the worker, a reset must end that session.
use std::io;
use std::time::Duration;

pub(super) const LIVE_DETACH: Duration = Duration::from_millis(2400);
pub(super) const MAX_ATTEMPTS: u32 = 3;
pub(super) const RETRY_INTERVAL: Duration = Duration::from_millis(50);

#[derive(Default)]
pub(super) struct Startup {
    received: bool,
    resets: u32,
}

impl Startup {
    pub(super) fn received(&mut self, len: usize) {
        self.received |= len != 0;
    }

    pub(super) fn retry(&mut self, error: &io::Error) -> bool {
        if self.received || self.resets >= 40 {
            return false;
        }
        if !matches!(
            error.raw_os_error(),
            Some(libc::ESHUTDOWN | libc::ECONNRESET | libc::EPIPE | libc::EIO)
        ) {
            return false;
        }
        self.resets += 1;
        true
    }
}

// The controller has just rebound Android's original configuration. Its own
// brief "not attached" window is not a cable unplug. Require a sustained loss
// after a grace period, or the retry limit would reset on every rollback.
pub(super) fn unplugged(since_release: Duration, offline: Duration) -> bool {
    since_release >= Duration::from_secs(3) && offline >= Duration::from_millis(1250)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startup_tolerates_a_host_reset_but_never_splices_two_streams() {
        let mut state = Startup::default();
        let reset = io::Error::from_raw_os_error(libc::ESHUTDOWN);
        state.received(0);
        assert!(state.retry(&reset));
        state.received(1);
        state.received(0);
        assert!(!state.retry(&reset));
    }

    #[test]
    fn retry_is_bounded_and_does_not_mask_permanent_errors() {
        let mut state = Startup::default();
        assert!(!state.retry(&io::Error::from_raw_os_error(libc::EACCES)));
        let reset = io::Error::from_raw_os_error(libc::ECONNRESET);
        for _ in 0..40 {
            assert!(state.retry(&reset));
        }
        assert!(!state.retry(&reset));
    }

    #[test]
    fn own_rebind_and_short_resets_do_not_rearm_attempts() {
        let ms = Duration::from_millis;
        assert!(!unplugged(ms(1500), ms(1500)));
        assert!(!unplugged(ms(4000), ms(500)));
        assert!(unplugged(ms(4000), ms(1500)));
    }
}
