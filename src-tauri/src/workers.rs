use super::*;

/// A snapshot older than `max_age` means the worker died or hung; it must not keep passing as live data.
pub(crate) fn fresh_live_poll(poll: &LiveApiPoll, age: Duration, max_age: Duration) -> LiveApiPoll {
    if age > max_age {
        LiveApiPoll::Unavailable
    } else {
        poll.clone()
    }
}

pub(crate) fn spawn_live_api_worker(latest: Arc<Mutex<(Instant, LiveApiPoll)>>) {
    std::thread::spawn(move || {
        let Ok(client) = RiotLiveApiClient::new() else {
            return;
        };
        loop {
            let poll = client.poll();
            *latest.lock().unwrap_or_else(|e| e.into_inner()) = (Instant::now(), poll);
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
    });
}

pub(crate) fn spawn_polling_loop(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut tick_count: u64 = 0;
        let mut next_delay = std::time::Duration::from_millis(650);
        let poll_wake = Arc::clone(&app.state::<AppState>().poll_wake);
        loop {
            tokio::select! {
                _ = tokio::time::sleep(next_delay) => {}
                _ = poll_wake.notified() => {}
            }
            let tick_started = Instant::now();
            let check_lcu = tick_count % 5 == 0;
            tick_count = tick_count.wrapping_add(1);
            let state = app.state::<AppState>();
            let poll_app = app.clone();
            let (generation, snap) = match tokio::task::spawn_blocking(move || {
                let state = poll_app.state::<AppState>();
                let (ticket, _) = state.state_cache.ticket();
                if check_lcu {
                    state.refresh_lcu_player();
                }
                let game = state.poll_once_state();
                state.state_cache.publish(ticket, game);
                (state.state_cache.ticket().0, state.build_snapshot())
            })
            .await
            {
                Ok(snap) => snap,
                Err(err) => {
                    log_window_error("Polling task", err);
                    continue;
                }
            };
            if state.state_cache.ticket().0 != generation {
                continue;
            }
            let win_rect = win_overlay::find_tft_client_rect();
            if state.state_cache.ticket().0 == generation {
                sync_spatial_hud(&app, &snap, win_rect);
                let _ = app.emit("overlay:snapshot", &snap);
            }
            let is_augment_window = !snap.state.augments.is_empty()
                || matches!(
                    (snap.state.round.stage, snap.state.round.round),
                    (2, 1) | (3, 2) | (4, 2)
                );
            let target_delay = if is_augment_window {
                std::time::Duration::from_millis(350)
            } else if snap.state.window_attached {
                std::time::Duration::from_millis(650)
            } else {
                std::time::Duration::from_millis(1000)
            };
            next_delay = target_delay
                .saturating_sub(tick_started.elapsed())
                .max(std::time::Duration::from_millis(150));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stale_live_api_snapshot_is_treated_as_unavailable() {
        let max = Duration::from_millis(3_000);
        let other = LiveApiPoll::OtherGame;
        assert!(matches!(
            fresh_live_poll(&other, Duration::from_millis(900), max),
            LiveApiPoll::OtherGame
        ));
        assert!(matches!(
            fresh_live_poll(&other, Duration::from_millis(3_001), max),
            LiveApiPoll::Unavailable
        ));
    }
}
