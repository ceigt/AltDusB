//! Only time an actual FunctionFS IN write. Waiting for host input is normal.
use std::sync::Mutex;
use std::time::{Duration, Instant};

const LIMIT: Duration = Duration::from_secs(12);

#[derive(Default)]
pub(super) struct Progress(Mutex<Option<(Instant, usize)>>);

impl Progress {
    pub fn start(&self, len: usize) {
        *self.0.lock().unwrap() = Some((Instant::now(), len));
    }

    pub fn finish(&self) {
        *self.0.lock().unwrap() = None;
    }

    pub fn stalled(&self, now: Instant) -> Option<usize> {
        self.0.lock().unwrap().and_then(|(start, len)| {
            (now.saturating_duration_since(start) >= LIMIT).then_some(len)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn idle_or_completed_is_not_a_stall() {
        let p = Progress::default();
        let later = Instant::now() + LIMIT * 5;
        assert_eq!(p.stalled(later), None);
        p.start(24);
        assert_eq!(p.stalled(Instant::now()), None);
        assert_eq!(p.stalled(later), Some(24));
        p.finish();
        assert_eq!(p.stalled(later), None);
        p.start(4096);
        assert_eq!(p.stalled(Instant::now()), None);
        assert_eq!(p.stalled(later), Some(4096));
    }
}
