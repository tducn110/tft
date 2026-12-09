use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NormalizedRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HudCalibration {
    pub offset_x: f32,
    pub offset_y: f32,
    pub scale_x: f32,
    pub scale_y: f32,
    pub stage: NormalizedRect,
    pub gold: NormalizedRect,
    pub level: NormalizedRect,
    #[serde(default = "default_xp_rect")]
    pub xp: NormalizedRect,
    #[serde(default = "default_round_timer_rect")]
    pub round_timer: NormalizedRect,
    pub shop_slots: [NormalizedRect; 5],
    #[serde(default = "default_augment_slots")]
    pub augment_slots: [NormalizedRect; 3],
    #[serde(default = "default_board_hexes")]
    pub board_hexes: [NormalizedRect; 28],
    #[serde(default = "default_bench_slots")]
    pub bench_slots: [NormalizedRect; 9],
    #[serde(default = "default_trait_panel")]
    pub trait_panel: NormalizedRect,
    #[serde(default = "default_inspect_panel")]
    pub inspect_panel: NormalizedRect,
    #[serde(default = "default_unit_inspect_panel")]
    pub unit_inspect_panel: NormalizedRect,
    #[serde(default = "default_item_bench_slots")]
    pub item_bench_slots: [NormalizedRect; 10],
}

pub fn default_augment_slots() -> [NormalizedRect; 3] {
    const W: f32 = 1920.0;
    const H: f32 = 1080.0;
    [
        NormalizedRect::new(417.0 / W, 524.0 / H, 270.0 / W, 56.0 / H),
        NormalizedRect::new(825.0 / W, 524.0 / H, 270.0 / W, 56.0 / H),
        NormalizedRect::new(1230.0 / W, 524.0 / H, 270.0 / W, 56.0 / H),
    ]
}

pub fn default_board_hexes() -> [NormalizedRect; 28] {
    const W: f32 = 1920.0;
    const H: f32 = 1080.0;
    let mut out = [NormalizedRect::new(0.0, 0.0, 0.04, 0.05); 28];
    let mut row = 0usize;
    while row < 4 {
        let mut col = 0usize;
        while col < 7 {
            let stagger = if row % 2 == 1 { 58.0 } else { 0.0 };
            let x = (532.0 + col as f32 * 116.0 + stagger) / W;
            let y = (342.0 + row as f32 * 78.0) / H;
            out[row * 7 + col] = NormalizedRect::new(x, y, 86.0 / W, 58.0 / H);
            col += 1;
        }
        row += 1;
    }
    out
}

pub fn default_bench_slots() -> [NormalizedRect; 9] {
    const W: f32 = 1920.0;
    const H: f32 = 1080.0;
    let mut out = [NormalizedRect::new(0.0, 0.0, 0.05, 0.05); 9];
    let mut i = 0usize;
    while i < 9 {
        out[i] = NormalizedRect::new(
            (356.0 + i as f32 * 122.0) / W,
            672.0 / H,
            98.0 / W,
            62.0 / H,
        );
        i += 1;
    }
    out
}

pub fn default_trait_panel() -> NormalizedRect {
    NormalizedRect::new(
        18.0 / 1920.0,
        220.0 / 1080.0,
        184.0 / 1920.0,
        440.0 / 1080.0,
    )
}

pub fn default_inspect_panel() -> NormalizedRect {
    NormalizedRect::new(
        1680.0 / 1920.0,
        188.0 / 1080.0,
        224.0 / 1920.0,
        596.0 / 1080.0,
    )
}

/// Dedicated ROI for the right-clicked unit/item inspect card (strictly left of the 8-player lobby sidebar).
pub fn default_unit_inspect_panel() -> NormalizedRect {
    NormalizedRect::new(
        1460.0 / 1920.0,
        210.0 / 1080.0,
        208.0 / 1920.0,
        420.0 / 1080.0,
    )
}

pub fn default_xp_rect() -> NormalizedRect {
    NormalizedRect::new(360.0 / 1920.0, 880.0 / 1080.0, 88.0 / 1920.0, 32.0 / 1080.0)
}

pub fn default_round_timer_rect() -> NormalizedRect {
    NormalizedRect::new(1136.0 / 1920.0, 8.0 / 1080.0, 62.0 / 1920.0, 32.0 / 1080.0)
}

// shortcut: 1080p item bench slots estimated for standard 16:9 TFT left shelf, calibrate on real VN screenshots in Milestone 4
pub fn default_item_bench_slots() -> [NormalizedRect; 10] {
    const W: f32 = 1920.0;
    const H: f32 = 1080.0;
    let mut out = [NormalizedRect::new(0.0, 0.0, 0.02, 0.02); 10];
    let mut i = 0usize;
    while i < 10 {
        let x = (314.0 - i as f32 * 5.5) / W;
        let y = (548.0 + i as f32 * 26.0) / H;
        out[i] = NormalizedRect::new(x, y, 36.0 / W, 24.0 / H);
        i += 1;
    }
    out
}
