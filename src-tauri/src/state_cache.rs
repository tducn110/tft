use std::sync::Mutex;
use tft_core::{DataSourceMode, LiveGameState};

pub struct StateCache {
    inner: Mutex<(u64, LiveGameState)>,
}

impl StateCache {
    pub fn new(state: LiveGameState) -> Self {
        Self {
            inner: Mutex::new((0, state)),
        }
    }

    pub fn snapshot(&self) -> LiveGameState {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .1
            .clone()
    }

    pub fn ticket(&self) -> (u64, DataSourceMode) {
        let state = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        (state.0, state.1.source)
    }

    #[cfg(test)]
    pub fn reset(&self, state: LiveGameState) {
        let mut current = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        current.0 = current.0.wrapping_add(1);
        current.1 = state;
    }

    #[cfg(test)]
    pub fn invalidate(&self) {
        let mut current = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        current.0 = current.0.wrapping_add(1);
    }

    pub fn publish(&self, ticket: u64, state: LiveGameState) -> bool {
        let mut current = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if current.0 != ticket || current.1.source != state.source {
            return false;
        }
        current.1 = state;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tft_core::MockReader;

    #[test]
    fn ignores_inflight_poll_after_mode_switch_or_calibration_change() {
        let cache = StateCache::new(LiveGameState::disconnected());
        let (old, _) = cache.ticket();
        cache.reset(MockReader::new().current());
        assert!(!cache.publish(old, LiveGameState::disconnected()));
        assert_eq!(cache.snapshot().source, DataSourceMode::Mock);
        let (old, _) = cache.ticket();
        cache.invalidate();
        assert!(!cache.publish(old, MockReader::new().step()));
    }

    #[test]
    fn publishes_current_poll_and_does_not_revert_demo_step() {
        let mock = MockReader::new();
        let cache = StateCache::new(mock.current());
        let (ticket, _) = cache.ticket();
        assert!(cache.publish(ticket, mock.current()));
        let (old, _) = cache.ticket();
        cache.reset(mock.step());
        assert!(!cache.publish(old, MockReader::new().current()));
        assert_eq!(cache.snapshot().round.stage, 3);
    }
}
