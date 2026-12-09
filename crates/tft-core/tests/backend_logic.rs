// Exercise the real backend's platform-independent state ownership on Linux and Windows.
#[path = "../../../src-tauri/src/state_cache.rs"]
mod state_cache;
#[path = "../../../src-tauri/src/win_overlay.rs"]
#[allow(dead_code)]
mod win_overlay;

#[test]
fn reader_types_can_be_shared_by_background_workers() {
    fn shared<T: Send + Sync>() {}
    shared::<tft_core::TftOcrEngine>();
    shared::<tft_core::RiotLiveApiClient>();
    shared::<tft_core::RiotApiClient>();
    shared::<tft_core::TftCatalog>();
    shared::<state_cache::StateCache>();
}
