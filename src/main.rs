mod es_data;
mod fb_gfx;

use es_data::{build_launch_command, load_retropie_systems, toggle_favorite_in_gamelist, GameEntry, SystemDef};
use fb_gfx::{
    default_cache_dir, ensure_builtin_sfx, load_display_cfg, load_scaled_sprite, save_display_cfg,
    sys_io, Btn, Canvas, DisplayConfig, FontStore, HAlign, Sprite, H, W,
};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::exit;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

// BGRA Original HEXADECK Neo-Pop Palette
const PAPER_CREAM: [u8; 4] = [228, 237, 245, 255]; // #F5EDE4
const PAPER_DOT: [u8; 4] = [210, 222, 232, 255];
const BOOT_BG: [u8; 4] = [84, 64, 28, 255]; // Deep Ocean Teal
const BOOT_DOT: [u8; 4] = [110, 86, 40, 255];
const STRIP_BG: [u8; 4] = [238, 226, 206, 255]; // Cool Sky Paper
const STRIP_DOT: [u8; 4] = [214, 198, 174, 255];
const PANEL_WARM: [u8; 4] = [194, 232, 250, 255]; // Warm Sand
const PANEL_WARM_DOT: [u8; 4] = [170, 212, 238, 255];
const INK: [u8; 4] = [28, 22, 18, 255]; // #12161C Deep Slate Ink
const CARD_DARK: [u8; 4] = [48, 38, 30, 255]; // #1E2630 Midnight Slate
const CARD_MID: [u8; 4] = [68, 56, 46, 255];
const HERO_GOLD: [u8; 4] = [34, 184, 255, 255]; // #FFB822 Sunset Amber
const HERO_CORAL: [u8; 4] = [92, 86, 255, 255]; // #FF565C Arcade Coral
const HERO_TEAL: [u8; 4] = [216, 198, 28, 255]; // #1CC6D8 Electric Teal
const HERO_MINT: [u8; 4] = [132, 214, 74, 255]; // #4AD684 Arcade Mint
const WHITE: [u8; 4] = [248, 250, 252, 255];
const MUTED: [u8; 4] = [154, 148, 142, 255];

#[derive(Clone, Copy)]
struct SystemStyle {
    bg: [u8; 4],
    dot: [u8; 4],
    ray: [u8; 4],
    accent: [u8; 4],
    badge: &'static str,
}

fn style_for_system(name: &str) -> SystemStyle {
    match name {
        "psx" => SystemStyle {
            bg: [132, 82, 42, 255],
            dot: [162, 106, 56, 255],
            ray: [216, 198, 28, 38],
            accent: HERO_TEAL,
            badge: "32-BIT DISC CONSOLE",
        },
        "n64" => SystemStyle {
            bg: [68, 58, 148, 255],
            dot: [92, 78, 180, 255],
            ray: [34, 184, 255, 42],
            accent: HERO_GOLD,
            badge: "64-BIT CARTRIDGE",
        },
        "gba" | "gb" | "gbc" => SystemStyle {
            bg: [148, 66, 98, 255],
            dot: [182, 92, 128, 255],
            ray: [248, 250, 252, 34],
            accent: [232, 168, 252, 255],
            badge: "POCKET HANDHELD",
        },
        "ports" => SystemStyle {
            bg: [66, 108, 42, 255],
            dot: [90, 142, 58, 255],
            ray: [132, 214, 74, 42],
            accent: HERO_MINT,
            badge: "NATIVE PORTS & APPS",
        },
        "snes" | "nes" | "fds" => SystemStyle {
            bg: [66, 62, 178, 255],
            dot: [90, 86, 212, 255],
            ray: [34, 184, 255, 40],
            accent: HERO_CORAL,
            badge: "8/16-BIT CLASSIC",
        },
        "megadrive" | "sega32x" | "segacd" | "mastersystem" | "gamegear" => SystemStyle {
            bg: [152, 96, 36, 255],
            dot: [184, 126, 56, 255],
            ray: [216, 198, 28, 36],
            accent: HERO_TEAL,
            badge: "16-BIT BLAST",
        },
        "arcade" | "fba" | "neogeo" | "mame-libretro" | "mame-advmame" | "mame-mame4all" => SystemStyle {
            bg: [58, 118, 72, 255],
            dot: [82, 152, 98, 255],
            ray: [34, 184, 255, 40],
            accent: HERO_GOLD,
            badge: "COIN-OP ARCADE",
        },
        "retropie" => SystemStyle {
            bg: [64, 52, 46, 255],
            dot: [88, 74, 66, 255],
            ray: [216, 198, 28, 34],
            accent: HERO_TEAL,
            badge: "SYSTEM & TOOLS",
        },
        _ => SystemStyle {
            bg: [118, 84, 48, 255],
            dot: [148, 108, 66, 255],
            ray: [34, 184, 255, 36],
            accent: HERO_GOLD,
            badge: "RETRO SYSTEM",
        },
    }
}

#[derive(Clone, Serialize, Deserialize, Default)]
struct ResumeState {
    sys_name: String,
    game_idx: usize,
    in_games_view: bool,
    favorites_only: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum SfxPack {
    Scroll = 0,
    Coin = 1,
    OneUp = 2,
}

impl SfxPack {
    fn next(self) -> Self {
        match self {
            SfxPack::Scroll => SfxPack::Coin,
            SfxPack::Coin => SfxPack::OneUp,
            SfxPack::OneUp => SfxPack::Scroll,
        }
    }
    fn label(self) -> &'static str {
        match self {
            SfxPack::Scroll => "Hexa Pop",
            SfxPack::Coin => "Retro Coin",
            SfxPack::OneUp => "Power 1-Up",
        }
    }
    fn filename(self) -> &'static str {
        match self {
            SfxPack::Scroll => "scroll.wav",
            SfxPack::Coin => "coin.wav",
            SfxPack::OneUp => "1up.wav",
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
struct LauncherConfig {
    default_boot: String, // "hexadeck" or "es"
    sound_fx: bool,
    sfx_pack: SfxPack,
}

impl Default for LauncherConfig {
    fn default() -> Self {
        Self {
            default_boot: "hexadeck".into(),
            sound_fx: true,
            sfx_pack: SfxPack::Scroll,
        }
    }
}

fn load_cfg(cache_dir: &Path) -> LauncherConfig {
    let p = cache_dir.join("config.json");
    if let Ok(raw) = fs::read_to_string(&p) {
        if let Ok(c) = serde_json::from_str::<LauncherConfig>(&raw) {
            return c;
        }
    }
    LauncherConfig::default()
}

fn save_cfg(cache_dir: &Path, cfg: &LauncherConfig) {
    let _ = fs::create_dir_all(cache_dir);
    if let Ok(raw) = serde_json::to_string_pretty(cfg) {
        let _ = fs::write(cache_dir.join("config.json"), raw);
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ScreenState {
    Systems,
    Games,
    Setup,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SetupTab {
    General = 0,
    Screen = 1,
    Audio = 2,
}

impl SetupTab {
    fn next(self) -> Self {
        match self {
            SetupTab::General => SetupTab::Screen,
            SetupTab::Screen => SetupTab::Audio,
            SetupTab::Audio => SetupTab::General,
        }
    }
    fn prev(self) -> Self {
        match self {
            SetupTab::General => SetupTab::Audio,
            SetupTab::Screen => SetupTab::General,
            SetupTab::Audio => SetupTab::Screen,
        }
    }
}

fn draw_hexadeck_emblem(cv: &mut Canvas, fs: &mut FontStore, x: i32, y: i32, w: i32, h: i32, size: u16) {
    cv.draw_panel(x, y, w, h, HERO_GOLD, INK, INK, 2);
    let half = (w - 4) / 2;
    cv.fill_rect(x + 2, y + 2, half, h - 4, HERO_CORAL);
    cv.fill_rect(x + 2 + half, y + 2, 2, h - 4, INK);
    cv.draw_text_in_rect(fs, x + 2, y + 2, half, h - 4, size, true, WHITE, Some(INK), HAlign::Center, "HEXA");
    cv.draw_text_in_rect(
        fs,
        x + 4 + half,
        y + 2,
        w - 6 - half,
        h - 4,
        size,
        true,
        INK,
        None,
        HAlign::Center,
        "DECK",
    );
}

fn draw_wifi_icon(cv: &mut Canvas, wx: i32, by: i32, col: [u8; 4], slash: bool) {
    cv.fill_circle(wx, by, 1, col);
    for r in [4i32, 7, 10] {
        for dy in -r..=0 {
            for dx in -r..=r {
                let d2 = dx * dx + dy * dy;
                if d2 >= (r - 1) * (r - 1) && d2 <= r * r + 1 && dy < 0 && dx.abs() * 10 <= (-dy) * 11 {
                    cv.blend_px(wx + dx, by + dy, col, col[3]);
                }
            }
        }
    }
    if slash {
        cv.draw_line(wx - 7, by, wx + 7, by - 10, HERO_CORAL);
        cv.draw_line(wx - 7, by - 1, wx + 6, by - 10, HERO_CORAL);
    }
}

fn draw_bt_icon(cv: &mut Canvas, bx: i32, cy: i32, on: bool, connected: bool) {
    let col = if on { [255, 194, 72, 255] } else { [124, 120, 114, 255] };
    cv.draw_line(bx, cy - 6, bx, cy + 6, col);
    cv.draw_line(bx, cy - 6, bx + 4, cy - 3, col);
    cv.draw_line(bx + 4, cy - 3, bx - 3, cy + 3, col);
    cv.draw_line(bx, cy + 6, bx + 4, cy + 3, col);
    cv.draw_line(bx + 4, cy + 3, bx - 3, cy - 3, col);
    if on && connected {
        cv.fill_circle(bx + 6, cy + 4, 2, HERO_MINT);
    } else if !on {
        cv.draw_line(bx - 4, cy + 5, bx + 5, cy - 5, HERO_CORAL);
        cv.draw_line(bx - 4, cy + 4, bx + 4, cy - 5, HERO_CORAL);
    }
}

fn draw_status_icons(cv: &mut Canvas, net: sys_io::NetStatus) {
    // Divider line + Bluetooth + Wi-Fi icons in top-right header pill
    cv.fill_rect(455, 13, 1, 18, CARD_MID);
    draw_bt_icon(cv, 466, 22, net.bt_on, net.bt_connected);
    let wf_col = if net.wifi_connected {
        HERO_MINT
    } else if net.wifi_on {
        HERO_GOLD
    } else {
        [124, 120, 114, 255]
    };
    draw_wifi_icon(cv, 488, 27, wf_col, !net.wifi_on);
}

enum AudioReq {
    Refresh,
    SetVol(u8),
    ResyncBt,
    TogglePwm(bool),
    ToggleBt(bool),
    ToggleWifi(bool),
    ResetEsDefault,
}

enum AudioResp {
    State(u8, String, bool, Option<String>),
    BtState(bool, String),
    WifiState(bool, String),
}

struct AsyncAssets {
    cache_dir: PathBuf,
    sfx_dir: PathBuf,
    img_cache_dir: PathBuf,
    // RAM caches (zero stutter, completely freed when game launches!)
    sys_screen_cache: HashMap<String, Vec<u8>>,
    games_bg_cache: Option<Vec<u8>>,
    boxarts: HashMap<PathBuf, Option<Sprite>>,
    pending_boxarts: HashSet<PathBuf>,
    boxart_tx: Sender<(PathBuf, PathBuf)>,
    boxart_rx: Receiver<(PathBuf, Option<Sprite>)>,
}

impl AsyncAssets {
    fn new(sfx_dir: PathBuf, cache_dir: PathBuf) -> Self {
        let img_cache_dir = cache_dir.join("img_cache");
        let (tx_req, rx_req) = mpsc::channel::<(PathBuf, PathBuf)>();
        let (tx_res, rx_res) = mpsc::channel::<(PathBuf, Option<Sprite>)>();

        thread::spawn(move || {
            while let Ok((path, cdir)) = rx_req.recv() {
                let sp = load_scaled_sprite(&path, Some(&cdir), 162, 114, false);
                let _ = tx_res.send((path, sp));
            }
        });

        Self {
            cache_dir,
            sfx_dir,
            img_cache_dir,
            sys_screen_cache: HashMap::new(),
            games_bg_cache: None,
            boxarts: HashMap::new(),
            pending_boxarts: HashSet::new(),
            boxart_tx: tx_req,
            boxart_rx: rx_res,
        }
    }

    fn poll_loaded(&mut self) -> bool {
        let mut any = false;
        while let Ok((p, sp)) = self.boxart_rx.try_recv() {
            self.pending_boxarts.remove(&p);
            self.boxarts.insert(p, sp);
            any = true;
        }
        any
    }

    fn get_boxart_async(&mut self, path: Option<&Path>) -> Option<&Sprite> {
        let p = path?;
        if let Some(opt) = self.boxarts.get(p) {
            return opt.as_ref();
        }
        if !self.pending_boxarts.contains(p) {
            self.pending_boxarts.insert(p.to_path_buf());
            let _ = self.boxart_tx.send((p.to_path_buf(), self.img_cache_dir.clone()));
        }
        None
    }

    fn enqueue_preload(&mut self, paths: &[PathBuf]) {
        for p in paths {
            if !self.boxarts.contains_key(p) && !self.pending_boxarts.contains(p) {
                self.pending_boxarts.insert(p.clone());
                let _ = self.boxart_tx.send((p.clone(), self.img_cache_dir.clone()));
            }
        }
    }

    fn wav_path(&self, pack: SfxPack) -> PathBuf {
        self.sfx_dir.join(pack.filename())
    }

    fn launch_wav(&self) -> PathBuf {
        self.sfx_dir.join("coin.wav")
    }
}

struct App {
    systems: Vec<SystemDef>,
    sys_idx: usize,
    game_idx: usize,
    state: ScreenState,
    prev_state: ScreenState,
    favorites_only: bool,
    setup_tab: SetupTab,
    setup_row: usize,
    cfg: LauncherConfig,
    dcfg: DisplayConfig,
    base_dims: (i32, i32),
    display_dirty_apply: bool,
    audio_vol: u8,
    audio_out: String,
    pwm_mute: bool,
    setup_notice: String,
    assets: AsyncAssets,
    sfx: sys_io::SoundPlayer,
    audio_tx: Sender<AudioReq>,
    audio_rx: Receiver<AudioResp>,
    stats_cache: String,
    net_status: sys_io::NetStatus,
    last_stats_poll: Instant,
    action_exit_code: Option<i32>,
}

impl App {
    fn new(systems: Vec<SystemDef>, assets: AsyncAssets, dcfg: DisplayConfig, base_dims: (i32, i32)) -> Self {
        let cfg = load_cfg(&assets.cache_dir);
        let (audio_tx, rx_a) = mpsc::channel::<AudioReq>();
        let (tx_resp, audio_rx) = mpsc::channel::<AudioResp>();

        thread::spawn(move || {
            let (v, o, p) = sys_io::query_audio_state();
            let _ = tx_resp.send(AudioResp::State(v, o, p, None));
            while let Ok(req) = rx_a.recv() {
                match req {
                    AudioReq::Refresh => {
                        let (v, o, p) = sys_io::query_audio_state();
                        let _ = tx_resp.send(AudioResp::State(v, o, p, None));
                    }
                    AudioReq::SetVol(pct) => {
                        sys_io::set_master_volume(pct);
                    }
                    AudioReq::ResyncBt => {
                        let msg = sys_io::trigger_bt_resync();
                        let (v, o, p) = sys_io::query_audio_state();
                        let _ = tx_resp.send(AudioResp::State(v, o, p, Some(msg)));
                    }
                    AudioReq::TogglePwm(en) => {
                        sys_io::toggle_pwm_idle_mute(en);
                        let (v, o, p) = sys_io::query_audio_state();
                        let _ = tx_resp.send(AudioResp::State(
                            v,
                            o,
                            p,
                            Some(format!("PWM Idle Mute: {}", if p { "ON" } else { "OFF" })),
                        ));
                    }
                    AudioReq::ToggleBt(en) => {
                        let (bt_on, msg) = sys_io::toggle_bluetooth(en);
                        let _ = tx_resp.send(AudioResp::BtState(bt_on, msg));
                        let (v, o, p) = sys_io::query_audio_state();
                        let _ = tx_resp.send(AudioResp::State(v, o, p, None));
                    }
                    AudioReq::ToggleWifi(en) => {
                        let (wifi_on, msg) = sys_io::toggle_wifi(en);
                        let _ = tx_resp.send(AudioResp::WifiState(wifi_on, msg));
                    }
                    AudioReq::ResetEsDefault => {
                        sys_io::set_master_volume(96);
                        let msg = sys_io::trigger_bt_resync();
                        let (v, o, p) = sys_io::query_audio_state();
                        let _ = tx_resp.send(AudioResp::State(v, o, p, Some(msg)));
                    }
                }
            }
        });

        let mut sys_idx = 0;
        let mut game_idx = 0;
        let mut state = ScreenState::Systems;
        let mut favorites_only = false;

        let resume_file = PathBuf::from("/tmp/hexadeck_resume.json");
        if let Ok(raw) = fs::read_to_string(&resume_file) {
            if let Ok(rs) = serde_json::from_str::<ResumeState>(&raw) {
                if let Some(pos) = systems.iter().position(|s| s.name == rs.sys_name) {
                    sys_idx = pos;
                    game_idx = rs.game_idx;
                    favorites_only = rs.favorites_only;
                    if rs.in_games_view {
                        state = ScreenState::Games;
                    }
                }
            }
        }

        let mut app = Self {
            systems,
            sys_idx,
            game_idx,
            state,
            prev_state: ScreenState::Systems,
            favorites_only,
            setup_tab: SetupTab::General,
            setup_row: 0,
            cfg,
            dcfg,
            base_dims,
            display_dirty_apply: false,
            audio_vol: 96,
            audio_out: "Speaker".into(),
            pwm_mute: true,
            setup_notice: String::new(),
            assets,
            sfx: sys_io::SoundPlayer::new(),
            audio_tx,
            audio_rx,
            stats_cache: sys_io::system_stats_text(),
            net_status: sys_io::query_net_status(),
            last_stats_poll: Instant::now(),
            action_exit_code: None,
        };
        app.clamp_game_idx();
        app
    }

    fn visible_game_indices(&self) -> Vec<usize> {
        let Some(sys) = self.systems.get(self.sys_idx) else {
            return Vec::new();
        };
        if !self.favorites_only {
            return (0..sys.games.len()).collect();
        }
        sys.games
            .iter()
            .enumerate()
            .filter(|(_, g)| g.favorite)
            .map(|(i, _)| i)
            .collect()
    }

    fn clamp_game_idx(&mut self) {
        let count = self.visible_game_indices().len();
        if count == 0 {
            self.game_idx = 0;
        } else if self.game_idx >= count {
            self.game_idx = count - 1;
        }
    }

    fn play_scroll(&self) {
        if self.cfg.sound_fx {
            self.sfx.play(&self.assets.wav_path(self.cfg.sfx_pack));
        }
    }

    fn play_launch(&self) {
        if self.cfg.sound_fx {
            self.sfx.play(&self.assets.launch_wav());
        }
    }

    fn launch_selected_game(&mut self) {
        let vis = self.visible_game_indices();
        let Some(&real_idx) = vis.get(self.game_idx) else {
            return;
        };
        let Some(sys) = self.systems.get(self.sys_idx) else {
            return;
        };
        let Some(game) = sys.games.get(real_idx) else {
            return;
        };

        self.play_launch();
        let cmd = build_launch_command(sys, game);
        let resume = ResumeState {
            sys_name: sys.name.clone(),
            game_idx: self.game_idx,
            in_games_view: true,
            favorites_only: self.favorites_only,
        };
        if let Ok(raw) = serde_json::to_string(&resume) {
            let _ = fs::write("/tmp/hexadeck_resume.json", raw);
        }
        let _ = fs::write("/tmp/hexadeck_next_cmd", cmd);
        thread::sleep(Duration::from_millis(65));
        self.action_exit_code = Some(42);
    }

    fn poll_async(&mut self) -> bool {
        let mut changed = self.assets.poll_loaded();
        while let Ok(resp) = self.audio_rx.try_recv() {
            match resp {
                AudioResp::State(v, o, p, notice) => {
                    self.audio_vol = v;
                    self.audio_out = o;
                    self.pwm_mute = p;
                    if let Some(msg) = notice {
                        self.setup_notice = msg;
                    }
                    changed = true;
                }
                AudioResp::BtState(bt_on, msg) => {
                    self.net_status.bt_on = bt_on;
                    self.net_status = sys_io::query_net_status();
                    self.setup_notice = msg;
                    changed = true;
                }
                AudioResp::WifiState(wifi_on, msg) => {
                    self.net_status.wifi_on = wifi_on;
                    self.net_status = sys_io::query_net_status();
                    self.setup_notice = msg;
                    changed = true;
                }
            }
        }
        changed
    }

    fn handle_btn(&mut self, b: Btn) {
        match self.state {
            ScreenState::Systems => self.handle_systems_btn(b),
            ScreenState::Games => self.handle_games_btn(b),
            ScreenState::Setup => self.handle_setup_btn(b),
        }
    }

    fn handle_systems_btn(&mut self, b: Btn) {
        if self.systems.is_empty() {
            if b == Btn::Start {
                self.open_setup(ScreenState::Systems);
            }
            return;
        }
        let n = self.systems.len();
        match b {
            Btn::Left | Btn::L1 => {
                self.sys_idx = (self.sys_idx + n - 1) % n;
                self.game_idx = 0;
                self.play_scroll();
            }
            Btn::Right | Btn::R1 => {
                self.sys_idx = (self.sys_idx + 1) % n;
                self.game_idx = 0;
                self.play_scroll();
            }
            Btn::A => {
                self.play_scroll();
                self.clamp_game_idx();
                self.state = ScreenState::Games;
            }
            Btn::Y => {
                self.favorites_only = !self.favorites_only;
                self.clamp_game_idx();
                self.play_scroll();
                self.state = ScreenState::Games;
            }
            Btn::Start => self.open_setup(ScreenState::Systems),
            _ => {}
        }
    }

    fn handle_games_btn(&mut self, b: Btn) {
        let vis_len = self.visible_game_indices().len();
        let sys_len = self.systems.len();
        match b {
            Btn::Up if vis_len > 0 => {
                self.game_idx = (self.game_idx + vis_len - 1) % vis_len;
                self.play_scroll();
            }
            Btn::Down if vis_len > 0 => {
                self.game_idx = (self.game_idx + 1) % vis_len;
                self.play_scroll();
            }
            Btn::L1 if vis_len > 0 => {
                self.game_idx = self.game_idx.saturating_sub(8);
                self.play_scroll();
            }
            Btn::R1 if vis_len > 0 => {
                self.game_idx = (self.game_idx + 8).min(vis_len - 1);
                self.play_scroll();
            }
            Btn::Left if sys_len > 0 => {
                self.sys_idx = (self.sys_idx + sys_len - 1) % sys_len;
                self.game_idx = 0;
                self.clamp_game_idx();
                self.play_scroll();
            }
            Btn::Right if sys_len > 0 => {
                self.sys_idx = (self.sys_idx + 1) % sys_len;
                self.game_idx = 0;
                self.clamp_game_idx();
                self.play_scroll();
            }
            Btn::A => self.launch_selected_game(),
            Btn::B => {
                self.play_scroll();
                self.state = ScreenState::Systems;
            }
            Btn::X => {
                let vis = self.visible_game_indices();
                if let Some(&real_idx) = vis.get(self.game_idx) {
                    if let Some(sys) = self.systems.get_mut(self.sys_idx) {
                        let sys_clone = sys.clone();
                        if let Some(game) = sys.games.get_mut(real_idx) {
                            toggle_favorite_in_gamelist(&sys_clone, game);
                            self.play_scroll();
                            self.clamp_game_idx();
                        }
                    }
                }
            }
            Btn::Y => {
                self.favorites_only = !self.favorites_only;
                self.game_idx = 0;
                self.clamp_game_idx();
                self.play_scroll();
            }
            Btn::Start => self.open_setup(ScreenState::Games),
            _ => {}
        }
    }

    fn open_setup(&mut self, from: ScreenState) {
        self.prev_state = from;
        self.setup_row = 0;
        self.setup_notice.clear();
        let _ = self.audio_tx.send(AudioReq::Refresh);
        self.state = ScreenState::Setup;
        self.play_scroll();
    }

    fn setup_row_count(&self) -> usize {
        match self.setup_tab {
            SetupTab::General => 8,
            SetupTab::Screen => 6,
            SetupTab::Audio => 7,
        }
    }

    fn handle_setup_btn(&mut self, b: Btn) {
        let count = self.setup_row_count();
        match b {
            Btn::L1 => {
                self.setup_tab = self.setup_tab.prev();
                self.setup_row = 0;
                self.setup_notice.clear();
                self.play_scroll();
            }
            Btn::R1 => {
                self.setup_tab = self.setup_tab.next();
                self.setup_row = 0;
                self.setup_notice.clear();
                self.play_scroll();
            }
            Btn::Up => {
                self.setup_row = (self.setup_row + count - 1) % count;
                self.play_scroll();
            }
            Btn::Down => {
                self.setup_row = (self.setup_row + 1) % count;
                self.play_scroll();
            }
            Btn::B | Btn::Start => {
                self.play_scroll();
                self.state = self.prev_state;
            }
            Btn::Left | Btn::Right | Btn::A => match self.setup_tab {
                SetupTab::General => self.handle_setup_general(b),
                SetupTab::Screen => self.handle_setup_screen(b),
                SetupTab::Audio => self.handle_setup_audio(b),
            },
            _ => {}
        }
    }

    fn handle_setup_general(&mut self, b: Btn) {
        match self.setup_row {
            0 => {
                self.favorites_only = !self.favorites_only;
                self.game_idx = 0;
                self.clamp_game_idx();
                self.play_scroll();
            }
            1 => {
                self.cfg.default_boot = if self.cfg.default_boot == "hexadeck" {
                    "es".into()
                } else {
                    "hexadeck".into()
                };
                save_cfg(&self.assets.cache_dir, &self.cfg);
                self.play_scroll();
            }
            2 => {
                let target = !self.net_status.wifi_on;
                self.net_status.wifi_on = target;
                if !target {
                    self.net_status.wifi_connected = false;
                }
                self.setup_notice = if target {
                    "Enabling Wi-Fi Radio...".into()
                } else {
                    "Disabling Wi-Fi Radio...".into()
                };
                let _ = self.audio_tx.send(AudioReq::ToggleWifi(target));
                self.play_scroll();
            }
            3 => {
                let target = !self.net_status.bt_on;
                self.net_status.bt_on = target;
                self.setup_notice = if target {
                    "Enabling Bluetooth Radio...".into()
                } else {
                    "Disabling Bluetooth Radio...".into()
                };
                let _ = self.audio_tx.send(AudioReq::ToggleBt(target));
                self.play_scroll();
            }
            4 if b == Btn::A => {
                self.play_launch();
                self.action_exit_code = Some(11);
            }
            5 if b == Btn::A => {
                self.action_exit_code = Some(50);
            }
            6 if b == Btn::A => {
                self.action_exit_code = Some(51);
            }
            7 if b == Btn::A => {
                self.state = self.prev_state;
            }
            _ => {}
        }
    }

    fn handle_setup_screen(&mut self, b: Btn) {
        let dir = if b == Btn::Left { -1 } else { 1 };
        let step_pos = 2 * dir;
        let step_sz = 4 * dir;
        if self.dcfg.width <= 0 {
            self.dcfg.width = self.base_dims.0;
        }
        if self.dcfg.height <= 0 {
            self.dcfg.height = self.base_dims.1;
        }
        match self.setup_row {
            0 => {
                let presets = ["es_match", "fit_16_9", "full_pal", "custom"];
                let cur = presets.iter().position(|&p| p == self.dcfg.preset).unwrap_or(0);
                let nxt = if b == Btn::Left {
                    (cur + presets.len() - 1) % presets.len()
                } else {
                    (cur + 1) % presets.len()
                };
                self.dcfg.preset = presets[nxt].to_string();
                match self.dcfg.preset.as_str() {
                    "es_match" => {
                        self.dcfg.offset_x = 0;
                        self.dcfg.offset_y = 0;
                        self.dcfg.width = self.base_dims.0;
                        self.dcfg.height = self.base_dims.1;
                    }
                    "fit_16_9" => {
                        let bw = self.base_dims.0.max(320);
                        let bh = self.base_dims.1.max(200);
                        let th = (bw * 9) / 16;
                        if th <= bh {
                            self.dcfg.offset_x = 0;
                            self.dcfg.offset_y = (bh - th) / 2;
                            self.dcfg.width = bw;
                            self.dcfg.height = th;
                        } else {
                            let tw = (bh * 16) / 9;
                            self.dcfg.offset_x = (bw - tw) / 2;
                            self.dcfg.offset_y = 0;
                            self.dcfg.width = tw;
                            self.dcfg.height = bh;
                        }
                    }
                    "full_pal" => {
                        self.dcfg.offset_x = -32;
                        self.dcfg.offset_y = -18;
                        self.dcfg.width = 720;
                        self.dcfg.height = 576;
                    }
                    _ => {}
                }
            }
            1 if b != Btn::A => {
                self.dcfg.preset = "custom".into();
                self.dcfg.offset_x = (self.dcfg.offset_x + step_pos).clamp(-160, 240);
            }
            2 if b != Btn::A => {
                self.dcfg.preset = "custom".into();
                self.dcfg.offset_y = (self.dcfg.offset_y + step_pos).clamp(-160, 240);
            }
            3 if b != Btn::A => {
                self.dcfg.preset = "custom".into();
                self.dcfg.width = (self.dcfg.width + step_sz).clamp(400, 1920);
            }
            4 if b != Btn::A => {
                self.dcfg.preset = "custom".into();
                self.dcfg.height = (self.dcfg.height + step_sz).clamp(240, 1080);
            }
            5 if b == Btn::A => {
                self.dcfg = DisplayConfig {
                    preset: "es_match".into(),
                    offset_x: 0,
                    offset_y: 0,
                    width: self.base_dims.0,
                    height: self.base_dims.1,
                };
                self.setup_notice = "Screen reset to Auto / Match ES!".into();
            }
            _ => {}
        }
        save_display_cfg(&self.dcfg);
        self.display_dirty_apply = true;
        self.play_scroll();
    }

    fn handle_setup_audio(&mut self, b: Btn) {
        match self.setup_row {
            0 if b != Btn::A => {
                let delta: i32 = if b == Btn::Left { -4 } else { 4 };
                self.audio_vol = (self.audio_vol as i32 + delta).clamp(0, 100) as u8;
                let _ = self.audio_tx.send(AudioReq::SetVol(self.audio_vol));
                self.play_scroll();
            }
            1 => {
                self.cfg.sound_fx = !self.cfg.sound_fx;
                save_cfg(&self.assets.cache_dir, &self.cfg);
                if self.cfg.sound_fx {
                    self.play_scroll();
                }
            }
            2 => {
                self.cfg.sfx_pack = self.cfg.sfx_pack.next();
                save_cfg(&self.assets.cache_dir, &self.cfg);
                self.play_scroll();
            }
            3 if b == Btn::A => {
                self.sfx.play(&self.assets.wav_path(self.cfg.sfx_pack));
                self.setup_notice = format!("Playing {}...", self.cfg.sfx_pack.label());
            }
            4 if b == Btn::A => {
                self.setup_notice = "Syncing Audio & BT...".into();
                let _ = self.audio_tx.send(AudioReq::ResyncBt);
            }
            5 => {
                self.pwm_mute = !self.pwm_mute;
                let _ = self.audio_tx.send(AudioReq::TogglePwm(self.pwm_mute));
            }
            6 if b == Btn::A => {
                self.audio_vol = 96;
                self.cfg.sound_fx = true;
                self.cfg.sfx_pack = SfxPack::Scroll;
                save_cfg(&self.assets.cache_dir, &self.cfg);
                self.setup_notice = "Resetting Audio to ES Default...".into();
                let _ = self.audio_tx.send(AudioReq::ResetEsDefault);
            }
            _ => {}
        }
    }

    fn build_system_backdrop(&mut self, sys_name: &str, fs: &mut FontStore) {
        let mut tmp = Canvas::new();
        let st = style_for_system(sys_name);
        tmp.fill_halftone(0, 0, W as i32, H as i32, PAPER_CREAM, PAPER_DOT, 8);
        draw_hexadeck_emblem(&mut tmp, fs, 8, 8, 126, 28, 15);

        // Original HEXADECK Neo-Pop Hero Stage (100% distinct palette & geometry)
        tmp.draw_panel(8, 44, 496, 154, st.bg, INK, INK, 3);
        tmp.fill_halftone(10, 46, 492, 150, st.bg, st.dot, 7);
        tmp.fill_speed_rays(10, 46, 492, 150, 385, 121, st.ray, 18);

        // Bottom dock container backdrop
        tmp.draw_panel(8, 206, 496, 50, STRIP_BG, INK, INK, 2);

        // Footer bar
        tmp.fill_rect(0, 264, W as i32, 24, INK);
        tmp.fill_rect(0, 264, W as i32, 2, HERO_TEAL);
        tmp.draw_text_in_rect(
            fs,
            8,
            266,
            W as i32 - 16,
            22,
            11,
            true,
            HERO_GOLD,
            None,
            HAlign::Center,
            "[L/R] SYSTEM   [A] OPEN   [Y] FAVORITES   [START] HEXADECK SETUP",
        );

        self.assets.sys_screen_cache.insert(sys_name.to_string(), tmp.buf);
    }

    fn ensure_games_bg(&mut self, fs: &mut FontStore) {
        if self.assets.games_bg_cache.is_some() {
            return;
        }
        let mut tmp = Canvas::new();
        tmp.fill_halftone(0, 0, W as i32, H as i32, PAPER_CREAM, PAPER_DOT, 8);
        tmp.draw_panel(8, 44, 238, 212, WHITE, INK, INK, 2);
        tmp.fill_halftone(10, 46, 234, 208, [242, 246, 250, 255], [224, 230, 238, 255], 8);
        tmp.fill_diag_stripes(10, 186, 234, 68, [120, 136, 152, 14], 18, 5);
        tmp.draw_circle_ring(204, 218, 42, 34, [100, 118, 136, 16]);
        tmp.draw_circle_ring(204, 218, 26, 20, [100, 118, 136, 14]);
        tmp.fill_rect(0, 264, W as i32, 24, INK);
        tmp.fill_rect(0, 264, W as i32, 2, HERO_TEAL);
        tmp.draw_text_in_rect(
            fs,
            8,
            266,
            W as i32 - 16,
            22,
            10,
            true,
            HERO_GOLD,
            None,
            HAlign::Center,
            "[A] PLAY   [B] BACK   [X] FAV (HOLD)   [Y] FILTER   [L/R] SYSTEM   [START] SETUP",
        );
        self.assets.games_bg_cache = Some(tmp.buf);
    }

    fn render(&mut self, cv: &mut Canvas, fs: &mut FontStore) {
        if self.last_stats_poll.elapsed() >= Duration::from_secs(3) {
            self.stats_cache = sys_io::system_stats_text();
            self.net_status = sys_io::query_net_status();
            self.last_stats_poll = Instant::now();
        }
        match self.state {
            ScreenState::Systems => self.render_systems(cv, fs),
            ScreenState::Games => self.render_games(cv, fs),
            ScreenState::Setup => {
                if self.prev_state == ScreenState::Games {
                    self.render_games(cv, fs);
                } else {
                    self.render_systems(cv, fs);
                }
                self.render_setup(cv, fs);
            }
        }
    }

    fn render_systems(&mut self, cv: &mut Canvas, fs: &mut FontStore) {
        if self.systems.is_empty() {
            cv.fill_halftone(0, 0, W as i32, H as i32, PAPER_CREAM, PAPER_DOT, 8);
            draw_hexadeck_emblem(cv, fs, 8, 8, 126, 28, 15);
            cv.draw_panel(86, 104, 340, 80, HERO_GOLD, INK, INK, 4);
            cv.draw_text_in_rect(fs, 90, 108, 332, 72, 22, true, INK, None, HAlign::Center, "NO ROMS IN DECK");
            return;
        }

        let cur_name = self.systems[self.sys_idx].name.clone();
        let cur_full = self.systems[self.sys_idx].fullname.clone();
        let game_cnt = self.systems[self.sys_idx].games.len();
        let fav_cnt = self.systems[self.sys_idx].games.iter().filter(|g| g.favorite).count();
        let sys_cnt = self.systems.len();
        let st = style_for_system(&cur_name);

        if !self.assets.sys_screen_cache.contains_key(&cur_name) {
            self.build_system_backdrop(&cur_name, fs);
        }
        if let Some(bg) = self.assets.sys_screen_cache.get(&cur_name) {
            cv.load_bgra(bg);
        }

        // Top Bar Pills (perfect vertical + horizontal centering)
        cv.draw_panel(140, 8, 92, 28, HERO_TEAL, INK, INK, 2);
        cv.draw_text_in_rect(
            fs,
            142,
            10,
            88,
            24,
            13,
            true,
            INK,
            None,
            HAlign::Center,
            &format!("DECK {}/{}", self.sys_idx + 1, sys_cnt),
        );

        cv.draw_panel(238, 8, 266, 28, CARD_DARK, INK, INK, 2);
        let stats_short = self.stats_cache.trim_end_matches(" free");
        let aud_badge = format!("{} {}% | {}", self.audio_out, self.audio_vol, stats_short);
        cv.draw_text_in_rect(fs, 243, 10, 209, 24, 10, false, HERO_GOLD, None, HAlign::Center, &aud_badge);
        draw_status_icons(cv, self.net_status);

        // Left Main Console Card inside Hero Stage (with procedural hardware motif ornament)
        cv.draw_panel(20, 54, 258, 134, CARD_DARK, INK, INK, 3);
        cv.fill_rect(22, 56, 8, 130, st.accent);

        cv.draw_panel(38, 64, 148, 20, st.accent, INK, INK, 0);
        cv.draw_text_in_rect(fs, 40, 65, 144, 18, 11, true, INK, None, HAlign::Center, st.badge);
        cv.draw_console_motif(&cur_name, 238, 76, st.accent, INK, WHITE);

        let title_upper = cur_full.to_uppercase();
        let title_sz = if fs.measure_width(true, 23, &title_upper) <= 228 {
            23
        } else if fs.measure_width(true, 19, &title_upper) <= 228 {
            19
        } else {
            15
        };
        cv.draw_text_in_rect(
            fs,
            38,
            96,
            230,
            44,
            title_sz,
            true,
            WHITE,
            Some(INK),
            HAlign::Left,
            &title_upper,
        );

        cv.draw_panel(38, 152, 228, 24, CARD_MID, INK, INK, 0);
        let stats_line = format!("{} GAMES  |  {} FAVORITES  |  [A] OPEN", game_cnt, fav_cnt);
        cv.draw_text_in_rect(fs, 44, 153, 216, 22, 10, false, HERO_GOLD, None, HAlign::Center, &stats_line);

        // Right Featured Games Visual Showcase Panel (fills area with real/top console games + boxart!)
        cv.draw_panel(286, 54, 206, 134, WHITE, INK, INK, 3);
        cv.fill_rect(288, 56, 202, 22, st.accent);
        cv.fill_rect(288, 78, 202, 2, INK);
        cv.draw_text_in_rect(fs, 294, 57, 126, 20, 11, true, INK, None, HAlign::Left, "HIGHLIGHT GAMES");
        cv.draw_panel(424, 59, 60, 16, HERO_CORAL, INK, INK, 0);
        cv.draw_text_in_rect(fs, 425, 59, 58, 16, 10, true, WHITE, None, HAlign::Center, "[A] PLAY");

        let mut ranked: Vec<(bool, u32, usize)> = self.systems[self.sys_idx]
            .games
            .iter()
            .enumerate()
            .map(|(idx, g)| (g.favorite, g.playcount, idx))
            .collect();
        ranked.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)).then_with(|| a.2.cmp(&b.2)));
        let top_games: Vec<GameEntry> = ranked
            .into_iter()
            .take(2)
            .map(|(_, _, idx)| self.systems[self.sys_idx].games[idx].clone())
            .collect();

        if top_games.is_empty() {
            cv.draw_console_motif(&cur_name, 389, 122, st.accent, INK, PAPER_CREAM);
            cv.draw_text_in_rect(fs, 296, 152, 186, 22, 11, false, MUTED, None, HAlign::Center, "NO GAMES YET");
        } else {
            for (gi, fg) in top_games.iter().enumerate() {
                let ry = 85 + gi as i32 * 49;
                let card_bg = if gi == 0 { CARD_DARK } else { CARD_MID };
                cv.draw_panel(294, ry, 190, 44, card_bg, INK, INK, 1);

                // Mini visual boxart or procedural media card
                cv.fill_rect(297, ry + 3, 40, 38, INK);
                if let Some(art) = self.assets.get_boxart_async(fg.image_path.as_deref()) {
                    cv.blit_fit_in_rect(art, 298, ry + 4, 38, 36);
                } else {
                    cv.fill_halftone(298, ry + 4, 38, 36, st.bg, st.dot, 5);
                    cv.fill_rect(301, ry + 8, 32, 6, if gi == 0 { HERO_GOLD } else { st.accent });
                    cv.fill_rect(303, ry + 18, 28, 16, WHITE);
                    cv.draw_text_in_rect(fs, 304, ry + 18, 26, 16, 10, true, INK, None, HAlign::Center, &cur_name.to_uppercase());
                }

                let tcol = if gi == 0 { HERO_GOLD } else { WHITE };
                cv.draw_text_in_rect(fs, 342, ry + 4, 136, 18, 11, true, tcol, None, HAlign::Left, &fg.title);
                let sub = if !fg.genre.is_empty() {
                    format!("{}  |  {}x played", fg.genre, fg.playcount)
                } else if fg.favorite {
                    format!("Favorite  |  {}x played", fg.playcount)
                } else {
                    format!("Ready  |  {}x played", fg.playcount)
                };
                cv.draw_text_in_rect(fs, 342, ry + 23, 136, 16, 10, false, st.accent, None, HAlign::Left, &sub);
            }
        }

        // Bottom Console Carousel Dock (5-slot interactive neighbor view)
        cv.draw_text_in_rect(fs, 12, 212, 18, 38, 14, true, INK, None, HAlign::Center, "<");
        cv.draw_text_in_rect(fs, 482, 212, 18, 38, 14, true, INK, None, HAlign::Center, ">");
        let slots = sys_cnt.min(5) as isize;
        let half = slots / 2;
        let card_w = 82;
        let gap = 8;
        let total_w = slots as i32 * card_w + (slots as i32 - 1) * gap;
        let start_x = 256 - total_w / 2;
        for si in 0..slots {
            let rel = si - half;
            let idx = ((self.sys_idx as isize + rel).rem_euclid(sys_cnt as isize)) as usize;
            let sname = self.systems[idx].name.to_uppercase();
            let sst = style_for_system(&self.systems[idx].name);
            let cx = start_x + si as i32 * (card_w + gap);
            let is_cur = rel == 0;
            if is_cur {
                cv.draw_panel(cx, 204, card_w, 46, HERO_GOLD, INK, INK, 2);
                cv.fill_rect(cx + 2, 206, card_w - 4, 6, sst.accent);
                cv.draw_text_in_rect(fs, cx + 4, 213, card_w - 8, 34, 14, true, INK, None, HAlign::Center, &sname);
            } else {
                cv.draw_panel(cx, 212, card_w, 38, CARD_DARK, CARD_MID, INK, 1);
                cv.fill_rect(cx + 2, 214, card_w - 4, 4, sst.accent);
                cv.draw_text_in_rect(fs, cx + 4, 219, card_w - 8, 28, 12, true, WHITE, None, HAlign::Center, &sname);
            }
        }
    }

    fn render_games(&mut self, cv: &mut Canvas, fs: &mut FontStore) {
        self.ensure_games_bg(fs);
        if let Some(ref bg) = self.assets.games_bg_cache {
            cv.load_bgra(bg);
        }
        if self.systems.is_empty() {
            return;
        }
        let sys_name = self.systems[self.sys_idx].name.clone();
        let sys_full = self.systems[self.sys_idx].fullname.clone();
        let st = style_for_system(&sys_name);
        let vis = self.visible_game_indices();

        // Subtle low-opacity console watermark inside the game list background
        let wm_accent = [st.accent[0], st.accent[1], st.accent[2], 36];
        let wm_ink = [INK[0], INK[1], INK[2], 22];
        let wm_light = [WHITE[0], WHITE[1], WHITE[2], 26];
        cv.draw_console_motif(&sys_name, 204, 218, wm_accent, wm_ink, wm_light);

        // Top Bar: Console Badge + Stats Pill
        cv.draw_panel(8, 8, 178, 28, st.accent, INK, INK, 2);
        let hdr_sys = sys_full.to_uppercase();
        let h_sz = if fs.measure_width(true, 15, &hdr_sys) <= 166 { 15 } else { 12 };
        cv.draw_text_in_rect(fs, 12, 10, 170, 24, h_sz, true, INK, None, HAlign::Center, &hdr_sys);

        cv.draw_panel(194, 8, 310, 28, CARD_DARK, INK, INK, 2);
        let hdr_mode = if self.favorites_only { "FAVORITES" } else { "GAMES" };
        cv.draw_text_in_rect(
            fs,
            202,
            10,
            104,
            24,
            12,
            true,
            HERO_GOLD,
            None,
            HAlign::Left,
            &format!("{} ({})", hdr_mode, vis.len()),
        );
        let stats_short = self.stats_cache.trim_end_matches(" free");
        cv.draw_text_in_rect(
            fs,
            308,
            10,
            143,
            24,
            10,
            false,
            WHITE,
            None,
            HAlign::Right,
            &format!("{}% | {}", self.audio_vol, stats_short),
        );
        draw_status_icons(cv, self.net_status);

        let list_x = 12;
        let list_y = 49;
        let row_h = 22;
        let max_rows = 9;
        let has_scroll = vis.len() > max_rows;
        let row_w = if has_scroll { 223 } else { 230 };
        if vis.is_empty() {
            cv.draw_text_in_rect(fs, 14, 120, 226, 40, 14, true, INK, None, HAlign::Center, "NO FAVORITE GAMES");
        } else {
            let start = self.game_idx.saturating_sub(max_rows / 2).min(vis.len().saturating_sub(max_rows));
            for slot in 0..max_rows {
                let v_idx = start + slot;
                if v_idx >= vis.len() {
                    break;
                }
                let g = &self.systems[self.sys_idx].games[vis[v_idx]];
                let ry = list_y + slot as i32 * row_h;
                let selected = v_idx == self.game_idx;
                if selected {
                    cv.fill_rect(list_x, ry, row_w, row_h - 2, CARD_DARK);
                    cv.fill_rect(list_x, ry, 5, row_h - 2, HERO_CORAL);
                    cv.draw_rect_thick(list_x, ry, row_w, row_h - 2, 1, HERO_GOLD);
                }
                if g.favorite {
                    cv.draw_starburst(list_x + 14, ry + (row_h - 2) / 2, 6, 3, 5, HERO_GOLD, INK);
                }
                let txt_x = if g.favorite { list_x + 24 } else { list_x + 9 };
                let txt_w = row_w - (txt_x - list_x) - 6;
                let col = if selected { HERO_GOLD } else { INK };
                cv.draw_text_in_rect(fs, txt_x, ry, txt_w, row_h - 2, 11, selected, col, None, HAlign::Left, &g.title);
            }
            if has_scroll {
                let track_x = 238;
                let track_y = list_y;
                let track_h = max_rows as i32 * row_h - 2;
                cv.fill_rect(track_x, track_y, 4, track_h, [206, 214, 224, 255]);
                let thumb_h = ((max_rows as i32 * track_h) / vis.len() as i32).max(16);
                let max_start = (vis.len() - max_rows) as i32;
                let thumb_y = track_y + ((start as i32) * (track_h - thumb_h)) / max_start.max(1);
                cv.fill_rect(track_x, thumb_y, 4, thumb_h, HERO_CORAL);
            }
        }

        if let Some(&real_idx) = vis.get(self.game_idx) {
            let g: GameEntry = self.systems[self.sys_idx].games[real_idx].clone();

            cv.draw_panel(254, 44, 176, 122, CARD_DARK, INK, INK, 2);
            if let Some(art) = self.assets.get_boxart_async(g.image_path.as_deref()) {
                cv.blit_centered(art, 342, 105, 255);
            } else {
                cv.fill_halftone(258, 48, 168, 114, CARD_DARK, CARD_MID, 7);
                cv.fill_diag_stripes(258, 48, 168, 114, [255, 255, 255, 14], 16, 4);
                cv.draw_console_motif(&sys_name, 342, 86, st.accent, INK, WHITE);
                cv.draw_panel(270, 114, 144, 24, st.accent, INK, INK, 0);
                cv.draw_text_in_rect(fs, 274, 115, 136, 22, 11, true, INK, None, HAlign::Center, &g.title);
                let lbl = if g.image_path.is_some() { "LOADING BOXART..." } else { "HEXADECK ARTWORK" };
                cv.draw_text_in_rect(fs, 262, 142, 160, 16, 9, false, MUTED, None, HAlign::Center, lbl);
            }

            // Favorite Card
            cv.draw_panel(436, 44, 68, 58, CARD_DARK, INK, INK, 2);
            cv.draw_starburst(
                470,
                65,
                12,
                6,
                5,
                if g.favorite { HERO_GOLD } else { [92, 92, 96, 255] },
                INK,
            );
            cv.draw_text_in_rect(
                fs,
                438,
                81,
                64,
                18,
                10,
                true,
                if g.favorite { HERO_GOLD } else { MUTED },
                None,
                HAlign::Center,
                if g.favorite { "FAV" } else { "STD" },
            );

            // Played Card
            cv.draw_panel(436, 108, 68, 58, CARD_DARK, INK, INK, 2);
            cv.draw_text_in_rect(fs, 438, 114, 64, 16, 10, false, MUTED, None, HAlign::Center, "PLAYED");
            cv.draw_text_in_rect(fs, 438, 132, 64, 28, 16, true, WHITE, None, HAlign::Center, &format!("{}x", g.playcount));

            // Metadata Strip
            cv.draw_panel(254, 172, 250, 24, STRIP_BG, INK, INK, 0);
            cv.fill_halftone(256, 174, 246, 20, STRIP_BG, STRIP_DOT, 6);
            let p_str = if g.players.is_empty() { String::new() } else { format!(" / {}P", g.players) };
            let meta_line = if !g.genre.is_empty() || !g.developer.is_empty() {
                format!(
                    "{} / {}{}",
                    if g.genre.is_empty() { &sys_full } else { &g.genre },
                    if g.developer.is_empty() { "HEXADECK" } else { &g.developer },
                    p_str
                )
            } else {
                format!("{} / {}", sys_full, g.rom_path.file_name().unwrap_or_default().to_string_lossy())
            };
            cv.draw_text_in_rect(fs, 261, 174, 236, 20, 11, false, INK, None, HAlign::Left, &meta_line);

            // Description Card with Pixel-Exact Word Wrap
            cv.draw_panel(254, 202, 250, 54, PANEL_WARM, INK, INK, 0);
            cv.fill_halftone(256, 204, 246, 50, PANEL_WARM, PANEL_WARM_DOT, 7);
            let desc = if g.desc.is_empty() {
                format!(
                    "Press [A] to launch {} in HEXADECK Zero-RAM mode (+108 MB free RAM).",
                    g.title
                )
            } else {
                g.desc.replace('\n', " ")
            };
            let lines = fs.wrap_lines(false, 11, &desc, 234, 3);
            for (li, ltxt) in lines.iter().enumerate() {
                cv.draw_text_in_rect(fs, 262, 206 + li as i32 * 15, 234, 15, 11, false, INK, None, HAlign::Left, ltxt);
            }
        }
    }

    fn render_setup(&self, cv: &mut Canvas, fs: &mut FontStore) {
        cv.fill_rect(0, 0, W as i32, H as i32, [0, 0, 0, 160]);
        let mx = 36;
        let my = 16;
        let mw = 440;
        let mh = 256;
        cv.draw_panel(mx, my, mw, mh, PAPER_CREAM, INK, INK, 4);

        // Modal Header
        cv.fill_rect(mx + 2, my + 2, mw - 4, 32, CARD_DARK);
        cv.fill_rect(mx + 2, my + 34, mw - 4, 2, HERO_TEAL);
        cv.draw_text_in_rect(fs, mx + 14, my + 2, 198, 32, 17, true, HERO_GOLD, None, HAlign::Left, "HEXADECK SETUP");

        let tabs = [
            ("GENERAL", SetupTab::General),
            ("SCREEN", SetupTab::Screen),
            ("AUDIO", SetupTab::Audio),
        ];
        for (ti, (lbl, t)) in tabs.iter().enumerate() {
            let tx = mx + 224 + ti as i32 * 68;
            let active = self.setup_tab == *t;
            cv.fill_rect(tx, my + 7, 64, 22, if active { HERO_GOLD } else { CARD_MID });
            cv.draw_rect_thick(tx, my + 7, 64, 22, 1, if active { INK } else { HERO_TEAL });
            cv.draw_text_in_rect(
                fs,
                tx,
                my + 7,
                64,
                22,
                11,
                true,
                if active { INK } else { WHITE },
                None,
                HAlign::Center,
                lbl,
            );
        }

        let sub_info = match self.setup_tab {
            SetupTab::General => "HEXADECK Configuration & Power Management".into(),
            SetupTab::Screen => format!(
                "Active Viewport: {} -> X:{} Y:{} ({}x{})",
                self.dcfg.preset,
                self.dcfg.offset_x,
                self.dcfg.offset_y,
                if self.dcfg.width > 0 { self.dcfg.width } else { self.base_dims.0 },
                if self.dcfg.height > 0 { self.dcfg.height } else { self.base_dims.1 },
            ),
            SetupTab::Audio => format!(
                "Active Output: {} | Volume: {}% | Default: Match ES",
                self.audio_out, self.audio_vol
            ),
        };
        cv.fill_rect(mx + 12, my + 42, mw - 24, 21, STRIP_BG);
        cv.draw_rect_thick(mx + 12, my + 42, mw - 24, 21, 1, INK);
        cv.draw_text_in_rect(fs, mx + 16, my + 42, mw - 32, 21, 10, true, INK, None, HAlign::Center, &sub_info);

        let rows: Vec<(String, String)> = match self.setup_tab {
            SetupTab::General => vec![
                ("Favorites Filter Only".into(), if self.favorites_only { "ON".into() } else { "OFF".into() }),
                (
                    "Default Boot Launcher".into(),
                    if self.cfg.default_boot == "hexadeck" { "HEXADECK".into() } else { "EmulationStation".into() },
                ),
                (
                    "Wi-Fi Radio".into(),
                    if self.net_status.wifi_connected {
                        "ON (Connected)".into()
                    } else if self.net_status.wifi_on {
                        "ON (Standby)".into()
                    } else {
                        "OFF".into()
                    },
                ),
                (
                    "Bluetooth Radio".into(),
                    if self.net_status.bt_on {
                        if self.net_status.bt_connected { "ON (Connected)".into() } else { "ON".into() }
                    } else {
                        "OFF".into()
                    },
                ),
                ("Switch to EmulationStation Now".into(), "[A] Switch".into()),
                ("Safe Reboot System".into(), "[A] Reboot".into()),
                ("Safe Shutdown (Power Off)".into(), "[A] Shutdown".into()),
                ("Close HEXADECK SETUP".into(), "[B] Close".into()),
            ],
            SetupTab::Screen => vec![
                ("Display Calibration Preset".into(), match self.dcfg.preset.as_str() {
                    "fit_16_9" => "Fit 16:9 (HDMI)".into(),
                    "full_pal" => "Full PAL (720x576)".into(),
                    "custom" => "Custom Tuning".into(),
                    _ => "Auto / Match ES".into(),
                }),
                ("Horizontal Position (Offset X)".into(), format!("{} px", self.dcfg.offset_x)),
                ("Vertical Position (Offset Y)".into(), format!("{} px", self.dcfg.offset_y)),
                ("Viewport Width".into(), format!("{} px", if self.dcfg.width > 0 { self.dcfg.width } else { self.base_dims.0 })),
                ("Viewport Height".into(), format!("{} px", if self.dcfg.height > 0 { self.dcfg.height } else { self.base_dims.1 })),
                ("Reset to Auto / Match ES".into(), "[A] Reset".into()),
            ],
            SetupTab::Audio => vec![
                ("Master Volume (Headphone)".into(), format!("{}%", self.audio_vol)),
                ("Launcher Menu Sound FX".into(), if self.cfg.sound_fx { "ON".into() } else { "OFF".into() }),
                ("Menu Click Sound Pack".into(), self.cfg.sfx_pack.label().into()),
                ("Test Click Sound Effect".into(), "[A] Play".into()),
                ("Re-Sync Audio / Bluetooth TWS".into(), "[A] Run Sync".into()),
                ("PWM Anti-Hiss (Idle Mute)".into(), if self.pwm_mute { "ON".into() } else { "OFF".into() }),
                ("Reset Audio to ES Default".into(), "[A] Reset 96%".into()),
            ],
        };

        let stride = if rows.len() > 7 { 20 } else { 23 };
        let row_h = if rows.len() > 7 { 19 } else { 21 };
        for (idx, (lbl, val)) in rows.iter().enumerate() {
            let ry = my + 68 + idx as i32 * stride;
            let sel = idx == self.setup_row;
            if sel {
                cv.fill_rect(mx + 12, ry, mw - 24, row_h, CARD_DARK);
                cv.fill_rect(mx + 12, ry, 5, row_h, HERO_TEAL);
                cv.draw_rect_thick(mx + 12, ry, mw - 24, row_h, 1, HERO_GOLD);
            }
            let lcol = if sel { WHITE } else { INK };
            let vcol = if sel { HERO_GOLD } else { HERO_CORAL };
            cv.draw_text_in_rect(fs, mx + 24, ry, 256, row_h, 11, sel, lcol, None, HAlign::Left, lbl);
            cv.draw_text_in_rect(fs, mx + 282, ry, mw - 302, row_h, 11, true, vcol, None, HAlign::Right, val);
        }

        let foot = if !self.setup_notice.is_empty() {
            self.setup_notice.as_str()
        } else {
            "[L1/R1] Tab   [L/R] Adjust   [A] Select   [B] Close"
        };
        cv.fill_rect(mx + 2, my + mh - 24, mw - 4, 22, INK);
        cv.draw_text_in_rect(fs, mx + 8, my + mh - 24, mw - 16, 22, 10, true, HERO_GOLD, None, HAlign::Center, foot);
    }
}

fn render_boot_selector(
    cv: &mut Canvas,
    fs: &mut FontStore,
    sel: usize,
    secs_left: Option<u64>,
) {
    cv.fill_halftone(0, 0, W as i32, H as i32, BOOT_BG, BOOT_DOT, 7);
    cv.fill_speed_rays(0, 0, W as i32, H as i32, 256, 144, [255, 255, 255, 24], 18);
    cv.draw_rect_thick(0, 0, W as i32, H as i32, 4, INK);

    cv.draw_panel(28, 14, 456, 42, HERO_GOLD, INK, INK, 4);
    draw_hexadeck_emblem(cv, fs, 36, 20, 132, 30, 17);
    cv.draw_text_in_rect(fs, 176, 18, 296, 34, 19, true, INK, None, HAlign::Center, "BOOT SELECTOR");

    let cards = [
        (
            "HEXADECK OS",
            "Neo-Pop Handheld OS (< 8 MB In-Game) • Shared ROM & Boxart",
            HERO_TEAL,
        ),
        (
            "EMULATIONSTATION",
            "Classic RetroPie Frontend • Standard Full Theme",
            MUTED,
        ),
    ];

    for (idx, (title, sub, badge_col)) in cards.iter().enumerate() {
        let cy = 72 + idx as i32 * 76;
        let active = idx == sel;
        let fill = if active { WHITE } else { [214, 218, 224, 240] };
        cv.draw_panel(28, cy, 456, 64, fill, if active { HERO_GOLD } else { INK }, INK, 4);
        cv.fill_rect(30, cy + 2, 12, 60, *badge_col);

        let motif_sys = if idx == 0 { "gba" } else { "arcade" };
        cv.draw_console_motif(motif_sys, 68, cy + 32, *badge_col, INK, WHITE);

        if active {
            cv.draw_starburst(452, cy + 32, 20, 13, 9, HERO_CORAL, INK);
            cv.draw_text_in_rect(fs, 434, cy + 16, 36, 32, 10, true, WHITE, Some(INK), HAlign::Center, "PICK");
        }

        cv.draw_text_in_rect(
            fs,
            98,
            cy + 8,
            326,
            26,
            18,
            true,
            if active { INK } else { CARD_DARK },
            None,
            HAlign::Left,
            title,
        );
        cv.draw_text_in_rect(fs, 98, cy + 36, 326, 20, 11, false, CARD_DARK, None, HAlign::Left, sub);
    }

    cv.draw_panel(28, 232, 456, 36, CARD_DARK, HERO_GOLD, INK, 2);
    let msg = match secs_left {
        Some(s) => format!("AUTO-BOOTING IN {}s  (PRESS D-PAD TO CANCEL)", s),
        None => "TIMER PAUSED — PRESS [A] OR [START] TO LAUNCH".to_string(),
    };
    cv.draw_text_in_rect(fs, 36, 234, 440, 32, 11, true, HERO_GOLD, None, HAlign::Center, &msg);
}

fn run_boot_phase(
    fb: &mut Option<sys_io::Framebuffer>,
    evdev: &mut sys_io::EvdevReader,
    fs: &mut FontStore,
    cv: &mut Canvas,
    sfx: &sys_io::SoundPlayer,
    sfx_dir: &Path,
    cache_dir: &Path,
) -> bool {
    let mut cfg = load_cfg(cache_dir);
    let mut sel = if cfg.default_boot == "es" { 1usize } else { 0usize };
    let start_t = Instant::now();
    let mut timer_active = true;
    let mut last_rendered_sec: Option<u64> = Some(99);
    let mut dirty = true;

    loop {
        let btns = evdev.poll();
        for b in btns {
            timer_active = false;
            dirty = true;
            match b {
                Btn::Up | Btn::Down | Btn::Left | Btn::Right => {
                    sel = 1 - sel;
                    if cfg.sound_fx {
                        sfx.play(&sfx_dir.join(cfg.sfx_pack.filename()));
                    }
                }
                Btn::A | Btn::Start => {
                    cfg.default_boot = if sel == 0 { "hexadeck".into() } else { "es".into() };
                    save_cfg(cache_dir, &cfg);
                    return sel == 0;
                }
                _ => {}
            }
        }

        let secs_left = if timer_active {
            let el = start_t.elapsed().as_secs();
            if el >= 4 {
                return sel == 0;
            }
            Some(4 - el)
        } else {
            None
        };

        if secs_left != last_rendered_sec {
            last_rendered_sec = secs_left;
            dirty = true;
        }
        if dirty {
            dirty = false;
            render_boot_selector(cv, fs, sel, secs_left);
            if let Some(ref mut f) = fb {
                f.present(&cv.buf);
            }
        }
        thread::sleep(Duration::from_millis(16));
    }
}

fn build_selftest_systems() -> Vec<SystemDef> {
    vec![
        SystemDef {
            name: "gba".into(),
            fullname: "Game Boy Advance".into(),
            rom_path: PathBuf::from("/home/pi/RetroPie/roms/gba"),
            extensions: vec![".gba".into()],
            command: "runcommand %ROM%".into(),
            games: vec![GameEntry {
                title: "Pokemon Emerald".into(),
                rom_path: PathBuf::from("/home/pi/RetroPie/roms/gba/Pokemon Emerald.gba"),
                image_path: None,
                desc: "Petualangan Hoenn di Game Boy Advance.".into(),
                genre: "RPG".into(),
                players: "1".into(),
                developer: "Game Freak".into(),
                rating: 0.9,
                favorite: true,
                playcount: 4,
            }],
        },
        SystemDef {
            name: "n64".into(),
            fullname: "Nintendo 64".into(),
            rom_path: PathBuf::from("/home/pi/RetroPie/roms/n64"),
            extensions: vec![".n64".into()],
            command: "runcommand %ROM%".into(),
            games: vec![GameEntry {
                title: "FIFA - Road to World Cup 98".into(),
                rom_path: PathBuf::from("/home/pi/RetroPie/roms/n64/fifa98.n64"),
                image_path: None,
                desc: "Sepak bola klasik N64 dengan tambahan +108 MB RAM bebas.".into(),
                genre: "Sports".into(),
                players: "1-4".into(),
                developer: "EA Sports".into(),
                rating: 0.85,
                favorite: true,
                playcount: 7,
            }],
        },
        SystemDef {
            name: "psx".into(),
            fullname: "PlayStation".into(),
            rom_path: PathBuf::from("/home/pi/RetroPie/roms/psx"),
            extensions: vec![".chd".into()],
            command: "runcommand %ROM%".into(),
            games: vec![
                GameEntry {
                    title: "Crash Bandicoot 3: Warped".into(),
                    rom_path: PathBuf::from("/home/pi/RetroPie/roms/psx/crash3.chd"),
                    image_path: None,
                    desc: "Aksi platformer klasik PlayStation dari Naughty Dog melintasi waktu.".into(),
                    genre: "Platformer".into(),
                    players: "1".into(),
                    developer: "Naughty Dog".into(),
                    rating: 0.95,
                    favorite: true,
                    playcount: 12,
                },
                GameEntry {
                    title: "No Fear Downhill Mountain Bike".into(),
                    rom_path: PathBuf::from("/home/pi/RetroPie/roms/psx/nofear.chd"),
                    image_path: None,
                    desc: "Balap sepeda downhill ekstrem PS1.".into(),
                    genre: "Racing".into(),
                    players: "1-2".into(),
                    developer: "Codemasters".into(),
                    rating: 0.8,
                    favorite: false,
                    playcount: 3,
                },
                GameEntry {
                    title: "Winning Eleven 2002".into(),
                    rom_path: PathBuf::from("/home/pi/RetroPie/roms/psx/we2002.chd"),
                    image_path: None,
                    desc: "Sepak bola legendaris PlayStation 1.".into(),
                    genre: "Sports".into(),
                    players: "1-2".into(),
                    developer: "Konami".into(),
                    rating: 0.95,
                    favorite: true,
                    playcount: 19,
                },
            ],
        },
        SystemDef {
            name: "ports".into(),
            fullname: "Ports".into(),
            rom_path: PathBuf::from("/home/pi/RetroPie/roms/ports"),
            extensions: vec![".sh".into()],
            command: "bash %ROM%".into(),
            games: vec![
                GameEntry {
                    title: "PocketGCS".into(),
                    rom_path: PathBuf::from("/home/pi/RetroPie/roms/ports/PocketGCS.sh"),
                    image_path: None,
                    desc: "Ground Control Station UAV berbasis Rust.".into(),
                    genre: "Utility".into(),
                    players: "1".into(),
                    developer: "Hexa404".into(),
                    rating: 1.0,
                    favorite: true,
                    playcount: 10,
                },
                GameEntry {
                    title: "Serial Logger".into(),
                    rom_path: PathBuf::from("/home/pi/RetroPie/roms/ports/SerialLogger.sh"),
                    image_path: None,
                    desc: "PLX-DAQ Serial Logger & Excel Exporter.".into(),
                    genre: "Utility".into(),
                    players: "1".into(),
                    developer: "Hexa404".into(),
                    rating: 1.0,
                    favorite: true,
                    playcount: 5,
                },
            ],
        },
    ]
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let cache_dir = default_cache_dir();
    let mut sfx_dir = cache_dir.join("sfx");
    let mut boot_menu_mode = false;
    let mut boot_and_run = false;
    let mut self_test_dir: Option<PathBuf> = None;

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--theme" | "--sfx" if i + 1 < args.len() => {
                sfx_dir = PathBuf::from(&args[i + 1]);
                i += 2;
            }
            "--boot-menu" => {
                boot_menu_mode = true;
                i += 1;
            }
            "--boot-and-run" => {
                boot_and_run = true;
                i += 1;
            }
            "--self-test" => {
                self_test_dir = Some(args.get(i + 1).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("selftest_out")));
                i += 2;
            }
            _ => i += 1,
        }
    }

    ensure_builtin_sfx(&sfx_dir);
    let dcfg = load_display_cfg();

    if let Some(out_dir) = self_test_dir {
        let _ = fs::create_dir_all(&out_dir);
        let mut cv = Canvas::new();
        let mut fs = FontStore::new();
        let assets = AsyncAssets::new(sfx_dir, out_dir.join("cache"));

        render_boot_selector(&mut cv, &mut fs, 0, Some(4));
        cv.export_png(&out_dir.join("01_hexadeck_boot.png")).unwrap();

        let mut app = App::new(build_selftest_systems(), assets, dcfg, (678, 542));
        app.sys_idx = 2;
        app.state = ScreenState::Systems;
        app.render(&mut cv, &mut fs);
        cv.export_png(&out_dir.join("02_hexadeck_systems.png")).unwrap();

        app.sys_idx = 2;
        app.game_idx = 0;
        app.state = ScreenState::Games;
        app.render(&mut cv, &mut fs);
        cv.export_png(&out_dir.join("03_hexadeck_games.png")).unwrap();

        app.prev_state = ScreenState::Games;
        app.state = ScreenState::Setup;
        app.setup_tab = SetupTab::General;
        app.render(&mut cv, &mut fs);
        cv.export_png(&out_dir.join("04_setup_umum.png")).unwrap();

        app.setup_tab = SetupTab::Screen;
        app.render(&mut cv, &mut fs);
        cv.export_png(&out_dir.join("05_setup_layar.png")).unwrap();

        app.setup_tab = SetupTab::Audio;
        app.render(&mut cv, &mut fs);
        cv.export_png(&out_dir.join("06_setup_audio.png")).unwrap();
        println!("SELFTEST_HEXADECK_OK");
        return;
    }

    let exit_code: i32 = {
        let mut fb = sys_io::Framebuffer::open(&dcfg);
        let base_dims = fb.as_ref().map(|f| f.base_dims()).unwrap_or((678, 542));
        let mut evdev = sys_io::EvdevReader::open_all();
        let mut fs = FontStore::new();
        let mut cv = Canvas::new();
        let sfx = sys_io::SoundPlayer::new();

        // Preload RetroPie ROM database on background thread during Boot Selector!
        let (tx_sys, rx_sys) = mpsc::channel::<Vec<SystemDef>>();
        if !boot_menu_mode {
            thread::spawn(move || {
                let _ = tx_sys.send(load_retropie_systems());
            });
        }

        if boot_menu_mode {
            let pick_hex = run_boot_phase(&mut fb, &mut evdev, &mut fs, &mut cv, &sfx, &sfx_dir, &cache_dir);
            drop(fb);
            drop(evdev);
            exit(if pick_hex { 10 } else { 11 });
        }

        if boot_and_run {
            let pick_hex = run_boot_phase(&mut fb, &mut evdev, &mut fs, &mut cv, &sfx, &sfx_dir, &cache_dir);
            if !pick_hex {
                // Drop fb & evdev cleanly before exiting with 11 to EmulationStation!
                drop(fb);
                drop(evdev);
                exit(11);
            }
        }

        let systems = rx_sys.recv().unwrap_or_default();
        let mut assets = AsyncAssets::new(sfx_dir, cache_dir);

        // Enqueue boxarts asynchronously in background so UI appears at 0 ms and scrolling never stutters
        let mut preload_paths: Vec<PathBuf> = Vec::new();
        for sys in &systems {
            for g in sys.games.iter().take(16) {
                if let Some(ref ip) = g.image_path {
                    preload_paths.push(ip.clone());
                }
            }
        }
        assets.enqueue_preload(&preload_paths);

        let mut app = App::new(systems, assets, dcfg, base_dims);
        // Immediately render first frame into backbuffer -> zero gap transition from Boot Selector!
        let mut dirty = true;
        loop {
            let btns = evdev.poll();
            if !btns.is_empty() {
                dirty = true;
            }
            for b in btns {
                app.handle_btn(b);
                if app.action_exit_code.is_some() {
                    break;
                }
            }
            if app.poll_async() {
                dirty = true;
            }
            if app.display_dirty_apply {
                app.display_dirty_apply = false;
                if let Some(ref mut f) = fb {
                    f.apply_display_cfg(&app.dcfg);
                }
            }
            if let Some(code) = app.action_exit_code {
                break code;
            }
            if app.last_stats_poll.elapsed() >= Duration::from_secs(3) {
                dirty = true;
            }
            if dirty {
                dirty = false;
                app.render(&mut cv, &mut fs);
                if let Some(ref mut f) = fb {
                    f.present(&cv.buf);
                }
            }
            thread::sleep(Duration::from_millis(16));
        }
    };
    exit(exit_code);
}
