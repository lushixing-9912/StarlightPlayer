use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, CursorIcon, Frame, Id, Layout, Margin,
    Order, Painter, PointerButton, Pos2, Rect, RichText, ScrollArea, Sense, Stroke, Ui,
    UiBuilder, Vec2, ViewportCommand, WindowLevel,
};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::config::{AppConfig, AppPaths};
use crate::icons::{draw_icon, Icon};
use crate::media::{
    collect_media, collect_queue, format_size, format_time, same_path, sibling_subtitles,
    MediaItem, SubtitleCandidate, AUDIO_EXTS, SUB_EXTS, VIDEO_EXTS,
};
use crate::mpv::{Mpv, PlayerEvent, TrackInfo, MPV_END_FILE_REASON_EOF, MPV_END_FILE_REASON_ERROR};
use crate::render::{add_video_callback, GlVideo};
use crate::theme::{self, alpha};
use crate::widgets::{
    drag_area, ellipsize, icon_button, menu_entry, play_button, switch, text_button,
    volume_slider,
};

const SPEEDS: [f64; 7] = [0.5, 0.75, 1.0, 1.25, 1.5, 2.0, 3.0];
const TOP_H: f32 = 42.0;
const CTRL_H: f32 = 78.0;
const MENU_W: f32 = 236.0;
const SUBMENU_W: f32 = 244.0;
const MENU_ROW_H: f32 = 30.0;

#[derive(Clone)]
struct Osd {
    text: String,
    icon: Option<Icon>,
    start: Instant,
    dur: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum MenuPage {
    Main,
    Speed,
    Loop,
    Audio,
    Subtitle,
    Sync,
}

#[derive(Clone, Debug)]
enum MenuAction {
    TogglePlay,
    Prev,
    Next,
    SetSpeed(f64),
    SetLoop(u8),
    SetAudio(i64),
    SetSub(Option<i64>),
    AdjustSubDelay(f64),
    ResetSubDelay,
    AdjustAudioDelay(f64),
    ResetAudioDelay,
    SetPointA,
    SetPointB,
    ClearAB,
    AddSub(PathBuf),
    PickSub,
    Snapshot,
    ToggleFullscreen,
    TogglePin,
    TogglePlaylist,
    OpenSettings,
}

#[derive(Clone, Debug)]
enum MenuRow {
    Action {
        label: String,
        selected: bool,
        shortcut: Option<&'static str>,
        action: MenuAction,
    },
    Sub {
        label: String,
        page: MenuPage,
    },
    Sep,
    Header(String),
}

#[derive(Clone, Copy)]
struct TrackPopup {
    page: MenuPage,
    anchor: Pos2,
}

enum PlaylistAction {
    Play(usize),
    Remove(usize),
    AddFiles,
    AddFolder,
    Clear,
}

fn loop_icon(mode: u8) -> Icon {
    match mode {
        1 => Icon::LoopAll,
        2 => Icon::LoopOne,
        _ => Icon::LoopOff,
    }
}

fn loop_name(mode: u8) -> &'static str {
    match mode {
        1 => "列表循环",
        2 => "单曲循环",
        _ => "不循环",
    }
}

fn parse_xy(text: &str) -> Option<Pos2> {
    let head = text.trim().split('#').next()?.trim();
    let mut it = head.split(|c: char| c == ',' || c.is_whitespace()).filter(|s| !s.is_empty());
    let x: f32 = it.next()?.parse().ok()?;
    let y: f32 = it.next()?.parse().ok()?;
    if x.is_finite() && y.is_finite() { Some(pos2(x, y)) } else { None }
}

fn parse_drag(text: &str) -> Option<(Pos2, Pos2)> {
    let head = text.trim().split('#').next()?.trim();
    let (a, b) = head.split_once('>')?;
    Some((parse_xy(a)?, parse_xy(b)?))
}

pub struct StarlightApp {
    paths: AppPaths,
    cfg: AppConfig,
    mpv: Option<Mpv>,
    video: Option<Arc<Mutex<GlVideo>>>,
    logo_tex: Option<egui::TextureHandle>,
    engine_error: Option<String>,

    playlist: Vec<MediaItem>,
    current: Option<usize>,
    selected: Option<usize>,
    scroll_to_current: bool,

    time_pos: f64,
    duration: f64,
    paused: bool,
    ended: bool,
    volume: f64,
    muted: bool,
    speed: f64,
    expected_video: bool,
    file_loaded: bool,
    has_video: bool,

    tracks: Vec<TrackInfo>,
    sibling_subs: Vec<SubtitleCandidate>,
    pending_subs: Vec<PathBuf>,

    seek_drag: Option<f64>,
    hover_seek: Option<f64>,
    speed_menu_open: bool,
    speed_btn_rect: Rect,
    speed_menu_rect: Rect,

    settings_open: bool,
    settings_anim: f32,
    settings_card_rect: Rect,

    context_menu: Option<Pos2>,
    menu_sub: Option<MenuPage>,
    menu_sub_y: f32,
    last_context_rect: Rect,
    last_sub_rect: Rect,
    track_popup: Option<TrackPopup>,
    audio_btn_rect: Rect,
    sub_btn_rect: Rect,

    playlist_open: bool,
    playlist_anim: f32,
    pl_drag_from: Option<usize>,
    pl_drag_target: Option<usize>,
    pl_resize: Option<(f32, f32)>,
    pl_row_rects: Vec<Rect>,
    pl_handle_rect: Rect,

    sub_delay: f64,
    audio_delay: f64,
    ab_a: Option<f64>,
    ab_b: Option<f64>,
    pending_resume: Option<f64>,
    cursor_hidden: bool,
    fullscreen: bool,
    always_on_top: bool,
    controls_alpha: f32,
    last_mouse_active: Instant,
    osd: Option<Osd>,
    started: Instant,
    last_volume_osd: Instant,
    last_stage_rect: Rect,
    last_screen_w: f32,
    last_screen_h: f32,

    test_dir: Option<PathBuf>,
    test_pointer: Option<Pos2>,
    test_last_click: String,
    test_click_release: Option<Pos2>,
    test_last_rclick: String,
    test_rclick_release: Option<Pos2>,
    test_last_key: String,
    test_key_release: Option<egui::Key>,
    test_drag_stage: u8,
    test_drag_start: Pos2,
    test_drag_end: Pos2,
    test_drag_last: String,
    set_resume_rect: Rect,
    last_state_write: Instant,
}

impl StarlightApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        paths: AppPaths,
        cfg: AppConfig,
        startup_files: Vec<PathBuf>,
    ) -> Self {
        theme::setup(&cc.egui_ctx);
        let mut engine_error = None;
        let mut mpv = None;
        let mut video = None;
        match Mpv::new(&cfg.hwdec) {
            Ok(mut m) => {
                if cc.gl.is_none() {
                    m.shutdown(false);
                    engine_error = Some("当前图形后端不支持 OpenGL 视频渲染。".to_string());
                } else if let Err(e) = m.create_render_context() {
                    m.shutdown(false);
                    engine_error = Some(e);
                } else {
                    if let Some((ctx, rf, uf)) = m.render_handles() {
                        video = Some(Arc::new(Mutex::new(GlVideo::new(ctx, rf, uf))));
                    }
                    mpv = Some(m);
                }
            }
            Err(e) => engine_error = Some(e),
        }

        let logo_tex = image::load_from_memory(include_bytes!("../assets/app.png"))
            .ok()
            .map(|img| {
                let rgba = img.to_rgba8();
                let (w, h) = rgba.dimensions();
                let pixels = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], rgba.as_raw());
                cc.egui_ctx.load_texture("starlight_logo", pixels, egui::TextureOptions::LINEAR)
            });

        let now = Instant::now();
        let mut app = Self {
            paths,
            cfg,
            mpv,
            video,
            logo_tex,
            engine_error,
            playlist: Vec::new(),
            current: None,
            selected: None,
            scroll_to_current: false,
            time_pos: 0.0,
            duration: 0.0,
            paused: true,
            ended: false,
            volume: 80.0,
            muted: false,
            speed: 1.0,
            expected_video: false,
            file_loaded: false,
            has_video: false,
            tracks: Vec::new(),
            sibling_subs: Vec::new(),
            pending_subs: Vec::new(),
            seek_drag: None,
            hover_seek: None,
            speed_menu_open: false,
            speed_btn_rect: Rect::NOTHING,
            speed_menu_rect: Rect::NOTHING,
            settings_open: false,
            settings_anim: 0.0,
            settings_card_rect: Rect::NOTHING,
            context_menu: None,
            menu_sub: None,
            menu_sub_y: 0.0,
            last_context_rect: Rect::NOTHING,
            last_sub_rect: Rect::NOTHING,
            track_popup: None,
            audio_btn_rect: Rect::NOTHING,
            sub_btn_rect: Rect::NOTHING,
            playlist_open: true,
            playlist_anim: 1.0,
            pl_drag_from: None,
            pl_drag_target: None,
            pl_resize: None,
            pl_row_rects: Vec::new(),
            pl_handle_rect: Rect::NOTHING,
            sub_delay: 0.0,
            audio_delay: 0.0,
            ab_a: None,
            ab_b: None,
            pending_resume: None,
            cursor_hidden: false,
            fullscreen: false,
            always_on_top: false,
            controls_alpha: 1.0,
            last_mouse_active: now,
            osd: None,
            started: now,
            last_volume_osd: now - Duration::from_secs(10),
            last_stage_rect: Rect::NOTHING,
            last_screen_w: 1280.0,
            last_screen_h: 780.0,
            test_dir: std::env::var_os("STARLIGHT_TEST_DIR").map(PathBuf::from),
            test_pointer: None,
            test_last_click: String::new(),
            test_click_release: None,
            test_last_rclick: String::new(),
            test_rclick_release: None,
            test_last_key: String::new(),
            test_key_release: None,
            test_drag_stage: 0,
            test_drag_start: Pos2::ZERO,
            test_drag_end: Pos2::ZERO,
            test_drag_last: String::new(),
            set_resume_rect: Rect::NOTHING,
            last_state_write: now - Duration::from_secs(2),
        };
        app.volume = app.cfg.volume.clamp(0.0, 100.0);
        app.muted = app.cfg.muted;
        app.playlist_open = app.cfg.playlist_open;
        app.cfg.playlist_width = app.cfg.playlist_width.clamp(252.0, 460.0);
        app.always_on_top = app.cfg.always_on_top;
        app.playlist_anim = if app.playlist_open { 1.0 } else { 0.0 };
        if let Some(m) = app.mpv.as_ref() {
            m.set_volume(app.volume);
            m.set_mute(app.muted);
            m.set_speed(1.0);
            m.set_paused(true);
        }
        if !startup_files.is_empty() {
            app.open_paths(startup_files);
        }
        app
    }

    fn save_config(&mut self) {
        self.cfg.volume = self.volume;
        self.cfg.muted = self.muted;
        self.cfg.always_on_top = self.always_on_top;
        self.cfg.playlist_open = self.playlist_open;
        self.cfg.save(&self.paths);
    }

    fn remember_current_progress(&mut self) {
        let Some(i) = self.current else { return };
        let Some(item) = self.playlist.get(i) else { return };
        let key = item.path.to_string_lossy().to_string();
        if self.ended || !self.file_loaded || self.duration <= 0.0 {
            if self.ended {
                self.cfg.forget_progress(&key);
            }
            return;
        }
        self.cfg.remember_progress(&key, self.time_pos, self.duration);
    }

    fn forget_current_progress(&mut self) {
        if let Some(i) = self.current {
            if let Some(item) = self.playlist.get(i) {
                let key = item.path.to_string_lossy().to_string();
                self.cfg.forget_progress(&key);
            }
        }
    }

    fn set_osd(&mut self, text: impl Into<String>, icon: Option<Icon>) {
        self.osd = Some(Osd {
            text: text.into(),
            icon,
            start: Instant::now(),
            dur: 1.7,
        });
    }

    fn is_playing(&self) -> bool {
        self.current.is_some() && !self.paused && !self.ended
    }

    fn current_item(&self) -> Option<&MediaItem> {
        self.current.and_then(|i| self.playlist.get(i))
    }

    /// 打开文件/文件夹/拖入媒体：默认替换队列，收录同目录剧集并立即播放。
    fn open_paths(&mut self, paths: Vec<PathBuf>) {
        let dirs_and_media: Vec<PathBuf> = paths
            .iter()
            .filter(|p| p.is_dir() || (p.is_file() && crate::media::is_media_path(p)))
            .cloned()
            .collect();
        let dropped_subs: Vec<PathBuf> = paths
            .iter()
            .filter(|p| p.is_file() && crate::media::is_subtitle_path(p))
            .cloned()
            .collect();

        if dirs_and_media.is_empty() {
            if !dropped_subs.is_empty() && self.current.is_some() {
                self.add_subtitle_files(&dropped_subs);
            } else {
                self.set_osd("没有找到可播放的媒体文件", Some(Icon::Video));
            }
            return;
        }

        let queue = collect_queue(&dirs_and_media, self.cfg.auto_load_folder);
        if queue.items.is_empty() {
            self.set_osd("没有找到可播放的媒体文件", Some(Icon::Video));
            return;
        }
        self.remember_current_progress();
        let len = queue.items.len();
        self.playlist = queue.items;
        self.current = None;
        self.selected = None;
        self.pl_drag_from = None;
        self.pl_drag_target = None;
        self.pending_resume = None;
        self.tracks.clear();
        self.sibling_subs.clear();
        self.pending_subs = dropped_subs;
        // 多文件队列自动展开等待列表（侧边停靠，不遮挡视频）
        self.playlist_open = len > 1;
        self.playlist_anim = if self.playlist_open { 1.0 } else { 0.0 };
        let target = queue.target.clone();
        let idx = target
            .as_ref()
            .and_then(|t| self.playlist.iter().position(|m| same_path(&m.path, t)))
            .unwrap_or(0);
        self.play_index(idx);
        if len > 1 {
            self.set_osd(format!("已加载 {len} 项播放队列"), Some(Icon::Playlist));
        }
    }

    /// 播放列表里的“添加文件/添加文件夹”：追加到现有队列。
    fn append_paths(&mut self, paths: Vec<PathBuf>, play_first: bool) {
        let items = collect_media(&paths);
        if items.is_empty() {
            self.set_osd("没有找到可播放的媒体文件", Some(Icon::Video));
            return;
        }
        let before = self.playlist.len();
        let mut added = 0usize;
        for item in items {
            if self.playlist.iter().any(|x| same_path(&x.path, &item.path)) {
                continue;
            }
            self.playlist.push(item);
            added += 1;
        }
        if added == 0 {
            self.set_osd("这些文件已经在播放列表里了", Some(Icon::Playlist));
            return;
        }
        if self.playlist.len() > 1 {
            self.playlist_open = true;
        }
        if play_first || before == 0 {
            self.play_index(before);
        } else {
            self.set_osd(format!("已添加 {added} 项到播放列表"), Some(Icon::Plus));
        }
    }

    fn play_index(&mut self, i: usize) {
        if i >= self.playlist.len() {
            return;
        }
        if self.mpv.is_none() {
            self.set_osd(
                self.engine_error
                    .clone()
                    .unwrap_or_else(|| "播放引擎未就绪".to_string()),
                Some(Icon::Video),
            );
            return;
        }
        self.remember_current_progress();
        let item = self.playlist[i].clone();
        let key = item.path.to_string_lossy().to_string();
        self.pending_resume = self.cfg.progress_of(&key);
        self.sub_delay = 0.0;
        self.audio_delay = 0.0;
        self.reset_ab_loop();
        self.current = Some(i);
        self.selected = Some(i);
        self.scroll_to_current = true;
        self.expected_video = item.is_video;
        self.file_loaded = false;
        self.has_video = false;
        self.time_pos = 0.0;
        self.duration = 0.0;
        self.ended = false;
        self.seek_drag = None;
        self.hover_seek = None;
        self.paused = false;
        self.tracks.clear();
        self.sibling_subs = if item.is_video {
            sibling_subtitles(&item.path)
        } else {
            Vec::new()
        };
        self.context_menu = None;
        self.menu_sub = None;
        self.track_popup = None;
        self.cfg.push_recent(&item.path.to_string_lossy());
        if let Some(m) = self.mpv.as_ref() {
            m.set_paused(false);
            let _ = m.set_double("sub-delay", 0.0);
            let _ = m.set_double("audio-delay", 0.0);
            if let Err(e) = m.load_file(&item.path) {
                self.ended = true;
                self.paused = true;
                self.file_loaded = true;
                self.set_osd(format!("无法播放：{e}"), Some(Icon::Video));
            } else {
                // 保险：某些情况下 loadfile 会继承上一次 pause 状态，再显式置为播放
                let _ = m.set_paused(false);
            }
        }
    }

    fn play_next(&mut self, auto: bool) {
        if self.playlist.is_empty() {
            return;
        }
        if let Some(cur) = self.current {
            if cur + 1 < self.playlist.len() {
                self.play_index(cur + 1);
            } else if auto && self.cfg.loop_mode == 1 {
                self.play_index(0);
            } else if !auto {
                self.play_index(0);
            } else {
                self.ended = true;
                self.paused = true;
            }
        } else {
            self.play_index(0);
        }
    }

    fn play_prev(&mut self) {
        if self.playlist.is_empty() {
            return;
        }
        let cur = self.current.unwrap_or(0);
        if cur > 0 {
            self.play_index(cur - 1);
        } else {
            self.play_index(self.playlist.len() - 1);
        }
    }

    fn toggle_play(&mut self) {
        if self.current.is_none() {
            if !self.playlist.is_empty() {
                self.play_index(0);
            } else {
                self.open_files_dialog();
            }
            return;
        }
        if self.ended {
            if let Some(c) = self.current {
                self.play_index(c);
            }
            return;
        }
        if let Some(m) = self.mpv.as_ref() {
            let now_playing = m.toggle_pause();
            self.paused = !now_playing;
            self.last_mouse_active = Instant::now();
            if now_playing {
                self.set_osd("播放", Some(Icon::Play));
            } else {
                self.set_osd("暂停", Some(Icon::Pause));
                self.remember_current_progress();
            }
        }
    }

    fn stop_playback(&mut self) {
        if let Some(m) = self.mpv.as_ref() {
            m.stop();
        }
        self.reset_ab_loop();
        self.current = None;
        self.selected = None;
        self.time_pos = 0.0;
        self.duration = 0.0;
        self.paused = true;
        self.ended = true;
        self.has_video = false;
        self.file_loaded = false;
        self.expected_video = false;
        self.seek_drag = None;
        self.tracks.clear();
        self.sibling_subs.clear();
    }

    fn seek_to(&mut self, t: f64) {
        if self.duration <= 0.0 || self.ended {
            return;
        }
        let target = t.clamp(0.0, self.duration);
        if let Some(m) = self.mpv.as_ref() {
            m.seek_absolute(target);
            self.time_pos = target;
            self.hover_seek = None;
            self.set_osd(format_time(target), None);
        }
    }

    fn seek_by(&mut self, delta: f64) {
        if self.current.is_none() {
            return;
        }
        if self.ended {
            if let Some(c) = self.current {
                self.play_index(c);
            }
            return;
        }
        if let Some(m) = self.mpv.as_ref() {
            m.seek_relative(delta);
            self.time_pos = (self.time_pos + delta).clamp(0.0, self.duration.max(0.0));
            let sign = if delta >= 0.0 { "+" } else { "" };
            self.set_osd(format!("{sign}{delta:.0} 秒"), Some(Icon::Next));
        }
    }

    fn set_volume(&mut self, v: f64, with_osd: bool) {
        self.volume = v.clamp(0.0, 100.0);
        if self.volume > 0.0 {
            self.muted = false;
        }
        if let Some(m) = self.mpv.as_ref() {
            m.set_volume(self.volume);
            m.set_mute(self.muted);
        }
        if with_osd {
            let now = Instant::now();
            if now.duration_since(self.last_volume_osd).as_millis() > 55 || self.volume == 0.0 || self.volume == 100.0 {
                self.last_volume_osd = now;
                self.set_osd(
                    format!("音量 {}%", self.volume.round() as i32),
                    Some(if self.muted || self.volume <= 0.0 {
                        Icon::VolumeMute
                    } else if self.volume < 50.0 {
                        Icon::VolumeLow
                    } else {
                        Icon::VolumeHigh
                    }),
                );
            }
        }
    }

    fn toggle_mute(&mut self) {
        self.muted = !self.muted;
        if let Some(m) = self.mpv.as_ref() {
            m.set_mute(self.muted);
        }
        self.set_osd(
            if self.muted { "已静音".to_string() } else { format!("音量 {}%", self.volume.round() as i32) },
            Some(if self.muted { Icon::VolumeMute } else { Icon::VolumeHigh }),
        );
    }

    fn set_speed(&mut self, s: f64) {
        self.speed = s.clamp(0.25, 4.0);
        if let Some(m) = self.mpv.as_ref() {
            m.set_speed(self.speed);
        }
        self.set_osd(format!("播放速度 {:.2}×", self.speed), Some(Icon::Next));
    }

    fn cycle_loop(&mut self) {
        self.cfg.loop_mode = (self.cfg.loop_mode + 1) % 3;
        self.set_osd(format!("循环：{}", loop_name(self.cfg.loop_mode)), Some(loop_icon(self.cfg.loop_mode)));
    }

    fn reset_ab_loop(&mut self) {
        self.ab_a = None;
        self.ab_b = None;
        if let Some(m) = self.mpv.as_ref() {
            let _ = m.set_property_str("ab-loop-a", "no");
            let _ = m.set_property_str("ab-loop-b", "no");
        }
    }

    fn set_ab_point(&mut self, is_b: bool) {
        if self.current.is_none() || !self.file_loaded || self.ended {
            self.set_osd("请先播放文件再设置 A-B 循环", Some(Icon::LoopAll));
            return;
        }
        let t = self.time_pos.max(0.0);
        if !is_b {
            if self.duration > 0.0 && t > self.duration - 0.2 {
                self.set_osd("当前位置太靠近结尾，无法设为 A 点", Some(Icon::LoopAll));
                return;
            }
            let mut cleared_b = false;
            if let Some(b) = self.ab_b {
                if b <= t + 0.2 {
                    self.ab_b = None;
                    if let Some(m) = self.mpv.as_ref() {
                        let _ = m.set_property_str("ab-loop-b", "no");
                    }
                    cleared_b = true;
                }
            }
            self.ab_a = Some(t);
            if let Some(m) = self.mpv.as_ref() {
                let _ = m.set_double("ab-loop-a", t);
            }
            let msg = if cleared_b {
                format!("A 点 {} · 原 B 点已清除", format_time(t))
            } else {
                format!("A 点 {} · 按 ] 设置 B 点", format_time(t))
            };
            self.set_osd(msg, Some(Icon::LoopAll));
        } else {
            let Some(a) = self.ab_a else {
                self.set_osd("请先设置 A 点（[ 键或右键菜单）", Some(Icon::LoopAll));
                return;
            };
            if t <= a + 0.2 {
                self.set_osd("B 点需晚于 A 点 0.2 秒以上", Some(Icon::LoopAll));
                return;
            }
            self.ab_b = Some(t);
            if let Some(m) = self.mpv.as_ref() {
                let _ = m.set_double("ab-loop-b", t);
            }
            self.set_osd(format!("A-B 循环：{} → {}", format_time(a), format_time(t)), Some(Icon::LoopAll));
        }
    }

    fn clear_ab_loop(&mut self) {
        if self.ab_a.is_none() && self.ab_b.is_none() {
            self.set_osd("未设置 A-B 循环", Some(Icon::LoopAll));
            return;
        }
        self.reset_ab_loop();
        self.set_osd("已清除 A-B 循环", Some(Icon::LoopAll));
    }

    fn refresh_tracks(&mut self) {
        if let Some(m) = self.mpv.as_ref() {
            self.tracks = m.get_tracks();
        }
    }

    fn audio_tracks(&self) -> Vec<TrackInfo> {
        self.tracks.iter().filter(|t| t.kind == "audio").cloned().collect()
    }

    fn sub_tracks(&self) -> Vec<TrackInfo> {
        self.tracks.iter().filter(|t| t.kind == "sub").cloned().collect()
    }

    fn select_audio(&mut self, id: i64) {
        if let Some(m) = self.mpv.as_ref() {
            if let Err(e) = m.set_audio_track(id) {
                self.set_osd(format!("切换音轨失败：{e}"), Some(Icon::Audio));
            } else {
                self.refresh_tracks();
                let label = self.audio_tracks().into_iter().find(|t| t.id == id).map(|t| t.label()).unwrap_or_else(|| format!("音轨 #{id}"));
                self.set_osd(format!("音轨：{label}"), Some(Icon::Audio));
            }
        }
    }

    fn select_subtitle(&mut self, id: Option<i64>) {
        if let Some(m) = self.mpv.as_ref() {
            if let Err(e) = m.set_subtitle_track(id) {
                self.set_osd(format!("切换字幕失败：{e}"), Some(Icon::Subtitles));
            } else {
                self.refresh_tracks();
                match id {
                    None => self.set_osd("字幕已关闭", Some(Icon::Subtitles)),
                    Some(sid) => {
                        let label = self.sub_tracks().into_iter().find(|t| t.id == sid).map(|t| t.label()).unwrap_or_else(|| format!("字幕 #{sid}"));
                        self.set_osd(format!("字幕：{label}"), Some(Icon::Subtitles));
                    }
                }
            }
        }
    }

    fn add_external_subtitle(&mut self, path: &PathBuf, select: bool) {
        if self.current.is_none() {
            self.set_osd("请先打开视频再加载字幕", Some(Icon::Subtitles));
            return;
        }
        if select {
            let wanted = std::fs::canonicalize(path).unwrap_or_else(|_| path.clone());
            if let Some(existing) = self.sub_tracks().into_iter().find(|t| {
                t.external
                    && !t.external_filename.is_empty()
                    && std::fs::canonicalize(&t.external_filename).unwrap_or_else(|_| PathBuf::from(&t.external_filename)) == wanted
            }) {
                self.select_subtitle(Some(existing.id));
                return;
            }
        }
        let path_str = path.to_string_lossy().to_string();
        let res = if let Some(m) = self.mpv.as_ref() {
            if select { m.add_subtitle(&path_str) } else { m.add_subtitle_auto(&path_str) }
        } else {
            Err("播放引擎未就绪".to_string())
        };
        match res {
            Ok(()) => {
                self.refresh_tracks();
                if select {
                    let name = path.file_name().and_then(|s| s.to_str()).unwrap_or("外部字幕");
                    self.set_osd(format!("已加载字幕：{name}"), Some(Icon::Subtitles));
                }
            }
            Err(e) => self.set_osd(format!("加载字幕失败：{e}"), Some(Icon::Subtitles)),
        }
    }

    fn add_subtitle_files(&mut self, paths: &[PathBuf]) {
        for (idx, p) in paths.iter().enumerate() {
            let select = idx + 1 == paths.len();
            self.add_external_subtitle(p, select);
        }
    }

    fn attach_initial_subtitles(&mut self) {
        let pending: Vec<PathBuf> = self.pending_subs.drain(..).collect();
        if !pending.is_empty() {
            for p in pending.iter() {
                let _ = self.add_external_subtitle(p, false);
            }
            if let Some(last) = pending.last() {
                let s = last.to_string_lossy().to_string();
                if let Some(m) = self.mpv.as_ref() {
                    let _ = m.add_subtitle(&s);
                }
            }
        }
        // 与视频同名的外挂字幕：默认优先挂载第一个，其余加入轨道列表供菜单选择
        let auto_subs: Vec<PathBuf> = self
            .sibling_subs
            .iter()
            .filter(|c| c.matches_media)
            .map(|c| c.path.clone())
            .collect();
        if !auto_subs.is_empty() {
            for (idx, p) in auto_subs.iter().enumerate() {
                let s = p.to_string_lossy().to_string();
                if let Some(m) = self.mpv.as_ref() {
                    if idx == 0 && pending.is_empty() {
                        let _ = m.add_subtitle(&s);
                    } else {
                        let _ = m.add_subtitle_auto(&s);
                    }
                }
            }
        }
        self.refresh_tracks();
    }

    fn cycle_sub(&mut self) {
        if let Some(m) = self.mpv.as_ref() {
            m.cycle_sub();
            self.refresh_tracks();
            let label = self.sub_tracks().into_iter().find(|t| t.selected).map(|t| t.label());
            match label {
                Some(l) => self.set_osd(format!("字幕：{l}"), Some(Icon::Subtitles)),
                None => self.set_osd("字幕：关闭", Some(Icon::Subtitles)),
            }
        }
    }

    fn cycle_audio(&mut self) {
        let list = self.audio_tracks();
        if list.is_empty() {
            self.set_osd("当前媒体没有可切换的音轨", Some(Icon::Audio));
            return;
        }
        let idx = list.iter().position(|t| t.selected).unwrap_or(0);
        let next = list[(idx + 1) % list.len()].id;
        self.select_audio(next);
    }

    fn pick_subtitle_dialog(&mut self) {
        if self.current.is_none() {
            self.set_osd("请先打开视频再加载字幕", Some(Icon::Subtitles));
            return;
        }
        let exts: Vec<&str> = SUB_EXTS.to_vec();
        if let Some(path) = rfd::FileDialog::new()
            .set_title("加载外部字幕")
            .add_filter("字幕文件", &exts)
            .add_filter("所有文件", &["*"])
            .pick_file()
        {
            self.add_external_subtitle(&path, true);
        }
    }

    fn set_fullscreen(&mut self, ctx: &egui::Context, on: bool) {
        self.fullscreen = on;
        ctx.send_viewport_cmd(ViewportCommand::Fullscreen(on));
        if on {
            self.last_mouse_active = Instant::now();
        } else if self.cursor_hidden {
            ctx.send_viewport_cmd(ViewportCommand::CursorVisible(true));
            self.cursor_hidden = false;
        }
    }

    fn set_always_on_top(&mut self, ctx: &egui::Context, on: bool) {
        self.always_on_top = on;
        self.cfg.always_on_top = on;
        ctx.send_viewport_cmd(ViewportCommand::WindowLevel(if on {
            WindowLevel::AlwaysOnTop
        } else {
            WindowLevel::Normal
        }));
        self.set_osd(if on { "窗口已置顶" } else { "已取消置顶" }, Some(Icon::Pin));
    }

    fn snapshot(&mut self) {
        if self.current.is_none() {
            return;
        }
        let dir = std::env::var_os("USERPROFILE")
            .map(PathBuf::from)
            .map(|p| p.join("Pictures").join("StarlightPlayer"))
            .unwrap_or_else(|| std::env::temp_dir().join("StarlightPlayer"));
        let stamp = chrono::Local::now().format("%Y%m%d_%H%M%S");
        let path = dir.join(format!("星光照_{stamp}.png"));
        if let Some(m) = self.mpv.as_ref() {
            match m.snapshot(&path) {
                Ok(()) => self.set_osd(format!("截图已保存：{}", path.display()), Some(Icon::Snapshot)),
                Err(e) => self.set_osd(format!("截图失败：{e}"), Some(Icon::Snapshot)),
            }
        }
    }

    fn open_files_dialog(&mut self) {
        let all: Vec<&str> = VIDEO_EXTS.iter().chain(AUDIO_EXTS.iter()).copied().collect();
        let files = rfd::FileDialog::new()
            .set_title("打开媒体文件")
            .add_filter("媒体文件", &all)
            .add_filter("所有文件", &["*"])
            .pick_files();
        if let Some(paths) = files {
            self.open_paths(paths);
        }
    }

    fn open_folder_dialog(&mut self) {
        if let Some(dir) = rfd::FileDialog::new().set_title("打开文件夹").pick_folder() {
            self.open_paths(vec![dir]);
        }
    }

    fn add_files_clicked(&mut self) {
        let all: Vec<&str> = VIDEO_EXTS.iter().chain(AUDIO_EXTS.iter()).copied().collect();
        let files = rfd::FileDialog::new()
            .set_title("添加媒体文件")
            .add_filter("媒体文件", &all)
            .add_filter("所有文件", &["*"])
            .pick_files();
        if let Some(paths) = files {
            let was_empty = self.playlist.is_empty();
            self.append_paths(paths, was_empty);
        }
    }

    fn add_folder_clicked(&mut self) {
        if let Some(dir) = rfd::FileDialog::new().set_title("添加文件夹").pick_folder() {
            let was_empty = self.playlist.is_empty();
            self.append_paths(vec![dir], was_empty);
        }
    }

    fn remove_index(&mut self, i: usize) {
        if i >= self.playlist.len() {
            return;
        }
        let was_current = self.current == Some(i);
        if was_current {
            self.remember_current_progress();
            self.current = None;
        }
        let removed_name = self.playlist[i].file_name();
        self.playlist.remove(i);
        self.selected = None;
        self.pl_drag_from = None;
        self.pl_drag_target = None;
        if self.playlist.is_empty() {
            self.pl_row_rects.clear();
            self.stop_playback();
            self.set_osd(format!("已移除：{removed_name}"), Some(Icon::Trash));
            return;
        }
        if was_current {
            let next = i.min(self.playlist.len() - 1);
            self.play_index(next);
        } else if let Some(c) = self.current {
            if c > i {
                self.current = Some(c - 1);
            }
        }
        self.set_osd(format!("已移除：{removed_name}"), Some(Icon::Trash));
    }

    /// 拖动排序：insert 是移除前的插入位置（0..=len）。
    fn move_playlist(&mut self, from: usize, insert: usize) {
        let len = self.playlist.len();
        if from >= len {
            return;
        }
        let to = if insert > from { insert.min(len) - 1 } else { insert.min(len) };
        if to == from || to >= len {
            return;
        }
        let name = self.playlist[from].file_name();
        let item = self.playlist.remove(from);
        self.playlist.insert(to, item);
        if let Some(c) = self.current {
            self.current = Some(if c == from {
                to
            } else if from < c && to >= c {
                c - 1
            } else if from > c && to <= c {
                c + 1
            } else {
                c
            });
        }
        self.selected = Some(to);
        self.set_osd(format!("已移动：{name} → 第 {} 项", to + 1), Some(Icon::Playlist));
    }

    fn clear_playlist(&mut self) {
        self.remember_current_progress();
        self.playlist.clear();
        self.pl_drag_from = None;
        self.pl_drag_target = None;
        self.pl_row_rects.clear();
        self.stop_playback();
        self.set_osd("播放列表已清空", Some(Icon::Trash));
    }

    fn handle_events(&mut self, events: Vec<PlayerEvent>) {
        for ev in events {
            match ev {
                PlayerEvent::FileLoaded => {
                    self.file_loaded = true;
                    self.ended = false;
                    self.attach_initial_subtitles();
                    if let Some(m) = self.mpv.as_ref() {
                        let _ = m.set_paused(false);
                    }
                    self.paused = false;
                }
                PlayerEvent::PlaybackRestart => {
                    self.file_loaded = true;
                    self.refresh_tracks();
                }
                PlayerEvent::EndFile { reason, error } => {
                    if reason == MPV_END_FILE_REASON_EOF {
                        self.handle_eof();
                    } else if reason == MPV_END_FILE_REASON_ERROR {
                        self.file_loaded = true;
                        self.ended = true;
                        self.paused = true;
                        let title = self
                            .current
                            .and_then(|i| self.playlist.get(i))
                            .map(|m| m.title.clone())
                            .unwrap_or_else(|| "媒体".to_string());
                        self.set_osd(format!("无法播放 {title}（错误 {error}）"), Some(Icon::Video));
                    }
                }
            }
        }
    }

    fn handle_eof(&mut self) {
        self.forget_current_progress();
        self.pending_resume = None;
        let cur = self.current.unwrap_or(0);
        match self.cfg.loop_mode {
            2 => {
                self.play_index(cur);
                self.set_osd("单曲循环：重新播放", Some(Icon::LoopOne));
            }
            1 => {
                self.play_next(true);
            }
            _ => {
                if self.cfg.auto_next && cur + 1 < self.playlist.len() {
                    self.play_index(cur + 1);
                } else {
                    self.ended = true;
                    self.paused = true;
                    self.file_loaded = true;
                }
            }
        }
    }

    fn pump_mpv(&mut self) {
        let mut events = Vec::new();
        if let Some(m) = self.mpv.as_ref() {
            events = m.poll_events();
        }
        if !events.is_empty() {
            self.handle_events(events);
        }
        let Some(m) = self.mpv.as_ref() else { return };
        if let Some(t) = m.get_double("time-pos") {
            if self.seek_drag.is_none() {
                self.time_pos = t.max(0.0);
            }
        }
        if let Some(d) = m.get_double("duration") {
            if d.is_finite() && d > 0.0 {
                self.duration = d;
            }
        }
        if let Some(p) = m.get_flag("pause") {
            if self.current.is_some() && !self.ended {
                self.paused = p;
            }
        }
        if let Some(v) = m.get_double("volume") {
            self.volume = v.clamp(0.0, 100.0);
        }
        if let Some(mu) = m.get_flag("mute") {
            self.muted = mu;
        }
        if let Some(s) = m.get_double("speed") {
            if s > 0.0 {
                self.speed = s;
            }
        }
        let w = m.get_i64("width").unwrap_or(0);
        let h = m.get_i64("height").unwrap_or(0);
        self.has_video = self.expected_video && w > 0 && h > 0 && self.current.is_some();
        // 续播：等时长就绪后再定位，避免在 duration 未知时被 mpv 忽略或夹到 0
        if self.file_loaded && !self.ended && self.duration > 0.0 {
            if let Some(t) = self.pending_resume.take() {
                if t > 3.0 && t < self.duration - 3.0 {
                    if let Some(m) = self.mpv.as_ref() {
                        m.seek_absolute(t);
                        self.time_pos = t;
                        self.set_osd(format!("已从 {} 继续播放", format_time(t)), Some(Icon::Play));
                    }
                }
            }
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let keys = ctx.input(|i| {
            (
                i.key_pressed(egui::Key::Space) || i.key_pressed(egui::Key::K),
                i.key_pressed(egui::Key::ArrowLeft),
                i.key_pressed(egui::Key::ArrowRight),
                i.key_pressed(egui::Key::ArrowUp),
                i.key_pressed(egui::Key::ArrowDown),
                i.key_pressed(egui::Key::M),
                i.key_pressed(egui::Key::F) || i.key_pressed(egui::Key::F11),
                i.key_pressed(egui::Key::Escape),
                i.key_pressed(egui::Key::O),
                i.key_pressed(egui::Key::P),
                i.key_pressed(egui::Key::S),
                i.key_pressed(egui::Key::C),
                i.key_pressed(egui::Key::A),
                i.key_pressed(egui::Key::L),
                i.key_pressed(egui::Key::T),
                i.key_pressed(egui::Key::Home),
                i.key_pressed(egui::Key::End),
                i.key_pressed(egui::Key::Comma),
                i.key_pressed(egui::Key::Period),
                i.key_pressed(egui::Key::OpenBracket),
                i.key_pressed(egui::Key::CloseBracket),
                i.key_pressed(egui::Key::Backslash),
                i.modifiers.shift,
                i.modifiers.ctrl,
            )
        });
        let (space, left, right, up, down, mkey, fkey, esc, okey, pkey, skey, ckey, akey, lkey, tkey, home, end, frame_back, frame_fwd, ab_a_key, ab_b_key, ab_clear_key, shift, ctrl) = keys;

        if esc {
            if self.settings_open {
                self.settings_open = false;
                return;
            }
            if self.context_menu.is_some() {
                self.context_menu = None;
                self.menu_sub = None;
                return;
            }
            if self.track_popup.is_some() {
                self.track_popup = None;
                return;
            }
            if self.speed_menu_open {
                self.speed_menu_open = false;
                return;
            }
            if self.fullscreen {
                self.set_fullscreen(ctx, false);
                return;
            }
        }
        if self.settings_open {
            return;
        }
        let any_shortcut = space || left || right || up || down || mkey || fkey || okey || pkey || skey || ckey || akey || lkey || tkey || home || end || frame_back || frame_fwd || ab_a_key || ab_b_key || ab_clear_key;
        if any_shortcut && (self.context_menu.is_some() || self.track_popup.is_some() || self.speed_menu_open) {
            self.context_menu = None;
            self.menu_sub = None;
            self.track_popup = None;
            self.speed_menu_open = false;
        }
        if okey && ctrl {
            if shift {
                self.open_folder_dialog();
            } else {
                self.open_files_dialog();
            }
            return;
        }
        if space {
            self.toggle_play();
        }
        if left {
            self.seek_by(if shift { -30.0 } else { -5.0 });
        }
        if right {
            self.seek_by(if shift { 30.0 } else { 5.0 });
        }
        if up {
            self.set_volume(self.volume + 5.0, true);
        }
        if down {
            self.set_volume(self.volume - 5.0, true);
        }
        if mkey {
            self.toggle_mute();
        }
        if fkey {
            let cur = self.fullscreen;
            self.set_fullscreen(ctx, !cur);
        }
        if pkey {
            self.playlist_open = !self.playlist_open;
            self.cfg.playlist_open = self.playlist_open;
        }
        if skey {
            self.snapshot();
        }
        if ckey {
            self.cycle_sub();
        }
        if akey {
            self.cycle_audio();
        }
        if lkey {
            self.cycle_loop();
        }
        if ab_a_key {
            self.set_ab_point(false);
        }
        if ab_b_key {
            self.set_ab_point(true);
        }
        if ab_clear_key {
            self.clear_ab_loop();
        }
        if tkey {
            let on = !self.always_on_top;
            self.set_always_on_top(ctx, on);
        }
        if home {
            self.seek_to(0.0);
        }
        if end {
            self.seek_to(self.duration);
        }
        if frame_back || frame_fwd {
            if self.current.is_some() && self.file_loaded && !self.ended {
                if let Some(m) = self.mpv.as_ref() {
                    let cmd = if frame_fwd { "frame-step" } else { "frame-back-step" };
                    if m.command(&[cmd]).is_ok() {
                        self.set_osd(if frame_fwd { "下一帧" } else { "上一帧" }, Some(if frame_fwd { Icon::Next } else { Icon::Prev }));
                    }
                }
            }
        }
    }

    // ── 菜单数据与动作 ─────────────────────────────────────────────

    fn menu_rows_for_page(&self, page: MenuPage) -> Vec<MenuRow> {
        match page {
            MenuPage::Main => vec![
                MenuRow::Action {
                    label: if self.is_playing() { "暂停".into() } else { "播放".into() },
                    selected: false,
                    shortcut: Some("Space"),
                    action: MenuAction::TogglePlay,
                },
                MenuRow::Action { label: "上一集".into(), selected: false, shortcut: None, action: MenuAction::Prev },
                MenuRow::Action { label: "下一集".into(), selected: false, shortcut: None, action: MenuAction::Next },
                MenuRow::Sep,
                MenuRow::Sub { label: "播放速度".into(), page: MenuPage::Speed },
                MenuRow::Sub { label: "循环与 A-B".into(), page: MenuPage::Loop },
                MenuRow::Sub { label: "音轨".into(), page: MenuPage::Audio },
                MenuRow::Sub { label: "字幕".into(), page: MenuPage::Subtitle },
                MenuRow::Sub { label: "音画同步".into(), page: MenuPage::Sync },
                MenuRow::Sep,
                MenuRow::Action { label: "截图".into(), selected: false, shortcut: Some("S"), action: MenuAction::Snapshot },
                MenuRow::Action {
                    label: if self.fullscreen { "退出全屏".into() } else { "全屏".into() },
                    selected: false,
                    shortcut: Some("F"),
                    action: MenuAction::ToggleFullscreen,
                },
                MenuRow::Action { label: "窗口置顶".into(), selected: self.always_on_top, shortcut: None, action: MenuAction::TogglePin },
                MenuRow::Action { label: "播放列表".into(), selected: self.playlist_open, shortcut: Some("P"), action: MenuAction::TogglePlaylist },
                MenuRow::Action { label: "设置…".into(), selected: false, shortcut: None, action: MenuAction::OpenSettings },
            ],
            MenuPage::Speed => SPEEDS
                .iter()
                .map(|s| MenuRow::Action {
                    label: format!("{s:.2}×").trim_end_matches('0').trim_end_matches('.').to_string() + if (*s - 1.0).abs() < 0.001 { "（正常）" } else { "" },
                    selected: (self.speed - *s).abs() < 0.011,
                    shortcut: None,
                    action: MenuAction::SetSpeed(*s),
                })
                .collect(),
            MenuPage::Loop => {
                let mut rows: Vec<MenuRow> = [(0u8, "不循环"), (1, "列表循环"), (2, "单曲循环")]
                    .iter()
                    .map(|(m, label)| MenuRow::Action {
                        label: (*label).into(),
                        selected: self.cfg.loop_mode == *m,
                        shortcut: None,
                        action: MenuAction::SetLoop(*m),
                    })
                    .collect();
                let ab_status = match (self.ab_a, self.ab_b) {
                    (Some(a), Some(b)) => format!("运行中：{} → {}", format_time(a), format_time(b)),
                    (Some(a), None) => format!("A 点 {} · 等待设置 B 点", format_time(a)),
                    _ => "未设置 A-B 循环".into(),
                };
                rows.push(MenuRow::Sep);
                rows.push(MenuRow::Header("A-B 循环".into()));
                rows.push(MenuRow::Action {
                    label: "将当前位置设为 A 点".into(),
                    selected: self.ab_a.is_some(),
                    shortcut: Some("["),
                    action: MenuAction::SetPointA,
                });
                rows.push(MenuRow::Action {
                    label: "将当前位置设为 B 点".into(),
                    selected: self.ab_b.is_some(),
                    shortcut: Some("]"),
                    action: MenuAction::SetPointB,
                });
                rows.push(MenuRow::Action {
                    label: "清除 A-B 循环".into(),
                    selected: false,
                    shortcut: Some("\\"),
                    action: MenuAction::ClearAB,
                });
                rows.push(MenuRow::Header(ab_status));
                rows
            }
            MenuPage::Audio => {
                let list = self.audio_tracks();
                if list.is_empty() {
                    vec![MenuRow::Header("无可用音轨".into())]
                } else {
                    list.iter()
                        .map(|t| MenuRow::Action {
                            label: t.label(),
                            selected: t.selected,
                            shortcut: None,
                            action: MenuAction::SetAudio(t.id),
                        })
                        .collect()
                }
            }
            MenuPage::Subtitle => {
                let mut rows = Vec::new();
                let subs = self.sub_tracks();
                let active_sub = subs.iter().find(|t| t.selected);
                rows.push(MenuRow::Action {
                    label: "关闭字幕".into(),
                    selected: active_sub.is_none(),
                    shortcut: None,
                    action: MenuAction::SetSub(None),
                });
                for t in subs.iter() {
                    rows.push(MenuRow::Action {
                        label: t.label(),
                        selected: t.selected,
                        shortcut: None,
                        action: MenuAction::SetSub(Some(t.id)),
                    });
                }
                rows.push(MenuRow::Sep);
                rows.push(MenuRow::Action {
                    label: "加载外部字幕…".into(),
                    selected: false,
                    shortcut: None,
                    action: MenuAction::PickSub,
                });
                if !self.sibling_subs.is_empty() {
                    rows.push(MenuRow::Sep);
                    rows.push(MenuRow::Header("同目录字幕".into()));
                    let active_name = active_sub.and_then(|t| {
                        if t.external && !t.external_filename.is_empty() {
                            PathBuf::from(&t.external_filename)
                                .file_name()
                                .and_then(|s| s.to_str())
                                .map(|s| s.to_string())
                        } else {
                            None
                        }
                    });
                    for c in self.sibling_subs.iter().take(12) {
                        rows.push(MenuRow::Action {
                            label: c.name.clone(),
                            selected: active_name.as_deref() == Some(c.name.as_str()),
                            shortcut: None,
                            action: MenuAction::AddSub(c.path.clone()),
                        });
                    }
                }
                rows
            }
            MenuPage::Sync => vec![
                MenuRow::Header(format!("字幕延迟：{:+.1} 秒", self.sub_delay)),
                MenuRow::Action { label: "字幕提前 0.5 秒".into(), selected: false, shortcut: None, action: MenuAction::AdjustSubDelay(-0.5) },
                MenuRow::Action { label: "字幕延后 0.5 秒".into(), selected: false, shortcut: None, action: MenuAction::AdjustSubDelay(0.5) },
                MenuRow::Action { label: "重置字幕延迟".into(), selected: self.sub_delay.abs() < 0.05, shortcut: None, action: MenuAction::ResetSubDelay },
                MenuRow::Sep,
                MenuRow::Header(format!("音频延迟：{:+.1} 秒", self.audio_delay)),
                MenuRow::Action { label: "音频提前 0.5 秒".into(), selected: false, shortcut: None, action: MenuAction::AdjustAudioDelay(-0.5) },
                MenuRow::Action { label: "音频延后 0.5 秒".into(), selected: false, shortcut: None, action: MenuAction::AdjustAudioDelay(0.5) },
                MenuRow::Action { label: "重置音频延迟".into(), selected: self.audio_delay.abs() < 0.05, shortcut: None, action: MenuAction::ResetAudioDelay },
            ],
        }
    }

    fn exec_menu_action(&mut self, ctx: &egui::Context, screen: Rect, action: MenuAction) {
        let _ = screen;
        match action {
            MenuAction::TogglePlay => self.toggle_play(),
            MenuAction::Prev => self.play_prev(),
            MenuAction::Next => self.play_next(false),
            MenuAction::SetSpeed(s) => self.set_speed(s),
            MenuAction::SetLoop(m) => {
                self.cfg.loop_mode = m % 3;
                self.set_osd(format!("循环：{}", loop_name(self.cfg.loop_mode)), Some(loop_icon(self.cfg.loop_mode)));
            }
            MenuAction::SetAudio(id) => self.select_audio(id),
            MenuAction::SetSub(id) => self.select_subtitle(id),
            MenuAction::AdjustSubDelay(d) => {
                if self.current.is_some() {
                    self.sub_delay = (self.sub_delay + d).clamp(-30.0, 30.0);
                    if let Some(m) = self.mpv.as_ref() {
                        m.set_double("sub-delay", self.sub_delay);
                    }
                    self.set_osd(format!("字幕延迟 {:+.1} 秒", self.sub_delay), Some(Icon::Subtitles));
                }
            }
            MenuAction::ResetSubDelay => {
                self.sub_delay = 0.0;
                if let Some(m) = self.mpv.as_ref() {
                    m.set_double("sub-delay", 0.0);
                }
                self.set_osd("字幕延迟已重置", Some(Icon::Subtitles));
            }
            MenuAction::AdjustAudioDelay(d) => {
                if self.current.is_some() {
                    self.audio_delay = (self.audio_delay + d).clamp(-30.0, 30.0);
                    if let Some(m) = self.mpv.as_ref() {
                        m.set_double("audio-delay", self.audio_delay);
                    }
                    self.set_osd(format!("音频延迟 {:+.1} 秒", self.audio_delay), Some(Icon::Audio));
                }
            }
            MenuAction::ResetAudioDelay => {
                self.audio_delay = 0.0;
                if let Some(m) = self.mpv.as_ref() {
                    m.set_double("audio-delay", 0.0);
                }
                self.set_osd("音频延迟已重置", Some(Icon::Audio));
            }
            MenuAction::SetPointA => self.set_ab_point(false),
            MenuAction::SetPointB => self.set_ab_point(true),
            MenuAction::ClearAB => self.clear_ab_loop(),
            MenuAction::AddSub(path) => self.add_external_subtitle(&path, true),
            MenuAction::PickSub => self.pick_subtitle_dialog(),
            MenuAction::Snapshot => self.snapshot(),
            MenuAction::ToggleFullscreen => {
                let on = !self.fullscreen;
                self.set_fullscreen(ctx, on);
            }
            MenuAction::TogglePin => {
                let on = !self.always_on_top;
                self.set_always_on_top(ctx, on);
            }
            MenuAction::TogglePlaylist => {
                self.playlist_open = !self.playlist_open;
                self.cfg.playlist_open = self.playlist_open;
            }
            MenuAction::OpenSettings => {
                self.settings_open = true;
                self.speed_menu_open = false;
            }
        }
    }

    fn open_context_menu(&mut self, pos: Pos2, screen: Rect) {
        
        self.refresh_tracks();
        self.speed_menu_open = false;
        self.track_popup = None;
        let main_h = self.menu_height(&self.menu_rows_for_page(MenuPage::Main));
        let x = pos.x.min(screen.right() - MENU_W - 6.0).max(screen.left() + 6.0);
        let y = pos.y.min((screen.bottom() - main_h - 6.0).max(screen.top() + 6.0)).max(screen.top() + 6.0);
        self.context_menu = Some(pos2(x, y));
        self.menu_sub = None;
    }

    fn menu_height(&self, rows: &[MenuRow]) -> f32 {
        let mut h = 12.0;
        for r in rows {
            match r {
                MenuRow::Sep => h += 9.0,
                MenuRow::Header(_) => h += 24.0,
                _ => h += MENU_ROW_H + 1.0,
            }
        }
        h.min(440.0)
    }

    // ── 舞台与页面 ─────────────────────────────────────────────────

    fn draw_stage(&mut self, ui: &mut Ui, rect: Rect) {
        let p = ui.painter_at(rect);
        if let Some(i) = self.current {
            let is_video = self.playlist.get(i).map(|m| m.is_video).unwrap_or(false);
            if is_video {
                p.rect_filled(rect, 0, Color32::BLACK);
                if self.has_video {
                    if let Some(v) = self.video.clone() {
                        add_video_callback(ui, rect, v);
                    }
                } else if self.ended {
                    self.draw_ended_stage(&p, rect, i);
                } else {
                    self.draw_loading_stage(&p, rect, i);
                }
                if self.ended && self.has_video {
                    let label = "播放结束 · 点击画面重播";
                    let font = theme::body(12.5);
                    let galley = p.layout_no_wrap(label.to_string(), font.clone(), theme::TEXT_SOFT);
                    let w = galley.size().x + 26.0;
                    let r = Rect::from_center_size(pos2(rect.center().x, rect.bottom() - 34.0), Vec2::new(w, 30.0));
                    p.rect_filled(r, CornerRadius::same(6), alpha(theme::BG1, 220));
                    p.rect_stroke(r, CornerRadius::same(6), Stroke::new(1.0, theme::BORDER), egui::StrokeKind::Inside);
                    p.text(r.center(), Align2::CENTER_CENTER, label, font, theme::TEXT_SOFT);
                }
            } else {
                self.draw_audio_stage(&p, rect, i);
            }
        } else {
            self.draw_welcome(ui, &p, rect);
        }
    }

    fn draw_ended_stage(&self, p: &Painter, rect: Rect, idx: usize) {
        p.rect_filled(rect, 0, theme::BG0);
        let title = self.playlist.get(idx).map(|m| m.file_name()).unwrap_or_default();
        let c = rect.center();
        let circle = Rect::from_center_size(pos2(c.x, c.y - 38.0), Vec2::splat(52.0));
        p.rect_filled(circle, CornerRadius::same(26), theme::SURFACE);
        p.rect_stroke(circle, CornerRadius::same(26), Stroke::new(1.0, theme::BORDER_HI), egui::StrokeKind::Inside);
        draw_icon(p, Rect::from_center_size(circle.center(), Vec2::splat(22.0)), Icon::Play, theme::TEXT_SOFT, 1.8);
        p.text(pos2(c.x, c.y + 8.0), Align2::CENTER_CENTER, "播放结束", theme::body(13.5), theme::TEXT_SOFT);
        let t = ellipsize(p, &title, &theme::body(11.5), (rect.width() - 80.0).max(100.0));
        p.text(pos2(c.x, c.y + 32.0), Align2::CENTER_CENTER, t, theme::body(11.5), theme::FAINT);
        p.text(pos2(c.x, c.y + 54.0), Align2::CENTER_CENTER, "点击画面重播", theme::body(11.0), theme::MUTED);
    }

    fn draw_loading_stage(&self, p: &Painter, rect: Rect, idx: usize) {
        p.rect_filled(rect, 0, theme::BG0);
        let title = self.playlist.get(idx).map(|m| m.file_name()).unwrap_or_default();
        let c = rect.center();
        draw_icon(p, Rect::from_center_size(pos2(c.x, c.y - 42.0), Vec2::splat(34.0)), Icon::Play, theme::MUTED, 1.6);
        let dots = ((self.started.elapsed().as_millis() / 380) % 3 + 1) as usize;
        let label = format!("正在打开{}", ".".repeat(dots));
        p.text(pos2(c.x, c.y + 2.0), Align2::CENTER_CENTER, label, theme::body(13.5), theme::TEXT_SOFT);
        let t = ellipsize(p, &title, &theme::body(11.5), (rect.width() - 80.0).max(100.0));
        p.text(pos2(c.x, c.y + 24.0), Align2::CENTER_CENTER, t, theme::body(11.5), theme::FAINT);
    }

    fn draw_welcome(&mut self, ui: &mut Ui, p: &Painter, rect: Rect) {
        p.rect_filled(rect, 0, theme::BG0);
        let cx = rect.center().x;
        let base_y = rect.center().y - 54.0;
        let logo = Rect::from_center_size(pos2(cx, base_y - 96.0), Vec2::splat(58.0));
        if let Some(tex) = self.logo_tex.as_ref() {
            // 直接使用与 exe / 快捷方式同源的 app.png，保证品牌图标处处一致
            p.image(
                tex.id(),
                logo,
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                Color32::WHITE,
            );
        } else {
            p.rect_filled(logo, CornerRadius::same(13), theme::SURFACE);
            p.rect_stroke(logo, CornerRadius::same(13), Stroke::new(1.0, theme::BORDER_HI), egui::StrokeKind::Inside);
            draw_icon(p, Rect::from_center_size(logo.center(), Vec2::new(34.0, 42.0)), Icon::Sparkle, theme::ACCENT, 1.6);
        }

        p.text(pos2(cx, base_y - 42.0), Align2::CENTER_CENTER, "星光播放器", theme::bold(24.0), theme::TEXT);
        p.text(
            pos2(cx, base_y - 14.0),
            Align2::CENTER_CENTER,
            "把视频、音频或文件夹拖到这里，松开即可播放",
            theme::body(12.8),
            theme::MUTED,
        );

        let mut open_file = false;
        let mut open_folder = false;
        let bw = 132.0;
        let gap = 10.0;
        let total = bw * 2.0 + gap;
        let btn_y = base_y + 20.0;
        let left_rect = Rect::from_min_size(pos2(cx - total * 0.5, btn_y), Vec2::new(bw, 38.0));
        let right_rect = Rect::from_min_size(pos2(cx - total * 0.5 + bw + gap, btn_y), Vec2::new(bw, 38.0));
        ui.scope_builder(UiBuilder::new().max_rect(left_rect), |ui| {
            if text_button(ui, "打开文件", Some(Icon::Folder), true, Some(bw), 38.0).clicked() {
                open_file = true;
            }
        });
        ui.scope_builder(UiBuilder::new().max_rect(right_rect), |ui| {
            if text_button(ui, "打开文件夹", Some(Icon::Folder), false, Some(bw), 38.0).clicked() {
                open_folder = true;
            }
        });

        if let Some(err) = self.engine_error.clone() {
            p.text(
                pos2(cx, btn_y + 58.0),
                Align2::CENTER_CENTER,
                ellipsize(p, &format!("播放引擎不可用：{err}"), &theme::body(11.5), rect.width() - 80.0),
                theme::body(11.5),
                theme::DANGER,
            );
        } else {
            p.text(
                pos2(cx, btn_y + 56.0),
                Align2::CENTER_CENTER,
                "MP4 / MKV / WebM / MOV / MP3 / FLAC 等常见格式",
                theme::body(11.0),
                theme::FAINT,
            );
        }

        // 最近播放
        if self.cfg.save_recent && !self.cfg.recent.is_empty() {
            let card_w = 520.0_f32.min(rect.width() - 80.0);
            let card_top = btn_y + 96.0;
            let max_rows = 4usize.min(self.cfg.recent.len());
            let card_h = 34.0 + max_rows as f32 * 34.0;
            let card = Rect::from_min_size(pos2(cx - card_w * 0.5, card_top), Vec2::new(card_w, card_h));
            if card.bottom() < rect.bottom() - 48.0 {
                p.text(pos2(card.left() + 4.0, card.top() + 12.0), Align2::LEFT_CENTER, "最近播放", theme::bold(11.5), theme::MUTED);
                let mut recent_click: Option<PathBuf> = None;
                for (ri, path_str) in self.cfg.recent.iter().take(max_rows).enumerate() {
                    let row_rect = Rect::from_min_size(
                        pos2(card.left(), card.top() + 28.0 + ri as f32 * 34.0),
                        Vec2::new(card_w, 32.0),
                    );
                    let resp = ui.interact(row_rect, Id::new(("welcome_recent", ri)), Sense::click());
                    let h = if resp.hovered() { 1.0 } else { 0.0 };
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    if h > 0.0 {
                        p.rect_filled(row_rect, CornerRadius::same(5), alpha(theme::SURFACE_HI, 160));
                    }
                    let path = PathBuf::from(path_str);
                    let fname = path.file_name().and_then(|s| s.to_str()).unwrap_or(path_str);
                    draw_icon(p, Rect::from_center_size(pos2(row_rect.left() + 16.0, row_rect.center().y), Vec2::splat(14.0)), Icon::Video, theme::MUTED, 1.5);
                    let name = ellipsize(p, fname, &theme::body(12.2), card_w - 70.0);
                    p.text(pos2(row_rect.left() + 32.0, row_rect.center().y), Align2::LEFT_CENTER, name, theme::body(12.2), theme::TEXT_SOFT);
                    let dir = path.parent().and_then(|d| d.file_name()).and_then(|s| s.to_str()).unwrap_or("");
                    let d = ellipsize(p, dir, &theme::body(10.5), 110.0);
                    p.text(pos2(row_rect.right() - 8.0, row_rect.center().y), Align2::RIGHT_CENTER, d, theme::body(10.5), theme::FAINT);
                    if resp.clicked() {
                        recent_click = Some(path);
                    }
                }
                if let Some(path) = recent_click {
                    if path.exists() {
                        self.open_paths(vec![path]);
                    } else {
                        self.set_osd("文件已不存在", Some(Icon::Video));
                    }
                }
            }
        }

        if open_file {
            self.open_files_dialog();
        } else if open_folder {
            self.open_folder_dialog();
        }
        p.text(
            pos2(cx, rect.bottom() - 24.0),
            Align2::CENTER_CENTER,
            "Ctrl+O 打开文件  ·  Ctrl+Shift+O 打开文件夹  ·  播放时右键画面可切换音轨 / 字幕 / 同步 / A-B",
            theme::body(10.6),
            theme::FAINT,
        );
    }

    fn draw_audio_stage(&mut self, p: &Painter, rect: Rect, idx: usize) {
        p.rect_filled(rect, 0, theme::BG0);
        let Some(item) = self.playlist.get(idx) else { return };
        let cx = rect.center().x;
        let cy = rect.center().y - 18.0;
        // 简洁唱片占位：低对比卡片，不做旋转星轨/频谱动画
        let art = Rect::from_center_size(pos2(cx, cy - 64.0), Vec2::splat(108.0));
        p.rect_filled(art, CornerRadius::same(10), theme::SURFACE);
        p.rect_stroke(art, CornerRadius::same(10), Stroke::new(1.0, theme::BORDER), egui::StrokeKind::Inside);
        draw_icon(p, Rect::from_center_size(art.center(), Vec2::splat(44.0)), Icon::Music, theme::MUTED, 1.6);

        let title = ellipsize(p, &item.title, &theme::bold(19.0), (rect.width() - 120.0).max(160.0));
        p.text(pos2(cx, cy + 14.0), Align2::CENTER_CENTER, title, theme::bold(19.0), theme::TEXT);
        let meta = format!("{} · {}", item.ext.to_ascii_uppercase(), format_size(item.size));
        p.text(pos2(cx, cy + 40.0), Align2::CENTER_CENTER, meta, theme::body(11.8), theme::MUTED);
        let status = if self.ended {
            "播放结束"
        } else if self.paused {
            "已暂停"
        } else {
            "正在播放"
        };
        let dot_color = if self.paused || self.ended { theme::FAINT } else { theme::ACCENT };
        p.circle_filled(pos2(cx - 26.0, cy + 64.0), 3.0, dot_color);
        p.text(pos2(cx - 18.0, cy + 64.0), Align2::LEFT_CENTER, status, theme::body(11.5), theme::TEXT_SOFT);
    }

    fn draw_topbar(&mut self, ui: &mut Ui, screen: Rect) {
        if self.fullscreen {
            return;
        }
        let top_rect = Rect::from_min_size(screen.min, Vec2::new(screen.width(), TOP_H));
        let cur_title = self
            .current
            .and_then(|i| self.playlist.get(i).map(|m| (i, m.file_name())))
            .map(|(i, name)| {
                if self.playlist.len() > 1 {
                    format!("{name}  ·  {}/{}", i + 1, self.playlist.len())
                } else {
                    name
                }
            })
            .unwrap_or_default();
        let playlist_open = self.playlist_open;
        let settings_open = self.settings_open;
        let always_on_top = self.always_on_top;
        let maximized = ui.ctx().input(|i| i.viewport().maximized.unwrap_or(false));
        let mut act_pin = false;
        let mut act_settings = false;
        let mut act_playlist = false;
        let mut act_min = false;
        let mut act_max = false;
        let mut act_close = false;

        let right_w = 232.0_f32;
        let drag_rect = Rect::from_min_max(pos2(top_rect.left(), top_rect.top()), pos2(top_rect.right() - right_w, top_rect.bottom()));
        let _ = drag_area(ui, drag_rect);

        ui.scope_builder(
            UiBuilder::new().id_salt("topbar").max_rect(top_rect).layout(Layout::top_down(Align::Min)),
            |ui| {
                let p = ui.painter().clone();
                p.rect_filled(top_rect, 0, theme::BG1);
                p.line_segment([pos2(top_rect.left(), top_rect.bottom() - 0.5), pos2(top_rect.right(), top_rect.bottom() - 0.5)], Stroke::new(1.0, theme::BORDER));

                // 品牌
                let logo = Rect::from_center_size(pos2(top_rect.left() + 23.0, top_rect.center().y), Vec2::splat(19.0));
                p.rect_filled(logo, CornerRadius::same(5), alpha(theme::ACCENT, 32));
                draw_icon(&p, Rect::from_center_size(logo.center(), Vec2::splat(12.0)), Icon::Sparkle, theme::ACCENT, 1.5);
                p.text(pos2(top_rect.left() + 38.0, top_rect.center().y), Align2::LEFT_CENTER, "星光播放器", theme::bold(13.2), theme::TEXT_SOFT);

                // 居中文件名
                if !cur_title.is_empty() && screen.width() > 760.0 {
                    let left_limit = top_rect.left() + 136.0;
                    let right_limit = top_rect.right() - right_w - 16.0;
                    let center_x = ((left_limit + right_limit) * 0.5).min((left_limit + right_limit) * 0.5);
                    let max_w = (right_limit - left_limit).max(80.0);
                    let title = ellipsize(&p, &cur_title, &theme::body(12.2), max_w);
                    p.text(pos2(center_x, top_rect.center().y), Align2::CENTER_CENTER, title, theme::body(12.2), theme::MUTED);
                }

                // 右侧窗口按钮
                let br_rect = Rect::from_min_max(
                    pos2(top_rect.right() - right_w + 8.0, top_rect.top() + 5.0),
                    pos2(top_rect.right() - 8.0, top_rect.bottom() - 5.0),
                );
                ui.scope_builder(
                    UiBuilder::new().id_salt("topbar_btns").max_rect(br_rect).layout(Layout::right_to_left(Align::Center)),
                    |ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        if icon_button(ui, Icon::Close, 28.0, false, true).on_hover_text("关闭").clicked() { act_close = true; }
                        if icon_button(ui, if maximized { Icon::Restore } else { Icon::Max }, 28.0, false, false).on_hover_text(if maximized { "还原" } else { "最大化" }).clicked() { act_max = true; }
                        if icon_button(ui, Icon::Min, 28.0, false, false).on_hover_text("最小化").clicked() { act_min = true; }
                        // 分隔线
                        ui.add_space(3.0);
                        let sep = ui.allocate_exact_size(Vec2::new(1.0, 18.0), Sense::hover()).0;
                        ui.painter().rect_filled(sep, 0, theme::BORDER);
                        ui.add_space(3.0);
                        if icon_button(ui, Icon::Playlist, 28.0, playlist_open, false).on_hover_text("播放列表 (P)").clicked() { act_playlist = true; }
                        if icon_button(ui, Icon::Settings, 28.0, settings_open, false).on_hover_text("设置").clicked() { act_settings = true; }
                        if icon_button(ui, Icon::Pin, 28.0, always_on_top, false).on_hover_text("窗口置顶 (T)").clicked() { act_pin = true; }
                    },
                );
            },
        );

        if act_close {
            ui.ctx().send_viewport_cmd(ViewportCommand::Close);
        } else if act_min {
            ui.ctx().send_viewport_cmd(ViewportCommand::Minimized(true));
        } else if act_max {
            ui.ctx().send_viewport_cmd(ViewportCommand::Maximized(!maximized));
        } else if act_playlist {
            self.playlist_open = !self.playlist_open;
            self.cfg.playlist_open = self.playlist_open;
        } else if act_settings {
            self.settings_open = !self.settings_open;
            self.context_menu = None;
            self.track_popup = None;
            self.speed_menu_open = false;
        } else if act_pin {
            let on = !self.always_on_top;
            self.set_always_on_top(ui.ctx(), on);
        }
    }

    fn draw_controls(&mut self, ui: &mut Ui, screen: Rect) {
        if self.current.is_none() {
            return;
        }
        let alpha_mul = if self.fullscreen { self.controls_alpha.clamp(0.0, 1.0) } else { 1.0 };
        if alpha_mul < 0.02 {
            return;
        }
        let bar = Rect::from_min_max(pos2(screen.left(), screen.bottom() - CTRL_H), pos2(screen.right(), screen.bottom()));
                let fullscreen = self.fullscreen;
        let playing = self.is_playing();
        let playlist_open = self.playlist_open;
        let speed_menu_open = self.speed_menu_open;
        let audio_popup = matches!(self.track_popup.map(|p| p.page), Some(MenuPage::Audio));
        let sub_popup = matches!(self.track_popup.map(|p| p.page), Some(MenuPage::Subtitle));

        let mut act_prev = false;
        let mut act_play = false;
        let mut act_next = false;
        let mut act_loop = false;
        let mut act_speed = false;
        let mut act_audio = false;
        let mut act_sub = false;
        let mut act_mute = false;
        let mut vol_changed: Option<f64> = None;
        let mut act_snapshot = false;
        let mut act_playlist = false;
        let mut act_fullscreen = false;
        let mut seek_action: Option<f64> = None;
        let mut new_seek_drag = self.seek_drag;
        let mut new_hover_seek = self.hover_seek;
        let time_pos = self.time_pos;
        let duration = self.duration;
        let volume = self.volume;
        let muted = self.muted;
        let speed = self.speed;
        let loop_mode = self.cfg.loop_mode;
        let ab_a = self.ab_a;
        let ab_b = self.ab_b;
        let fullscreen_state = self.fullscreen;

        // 进度条（独立交互区，位于控制栏顶部）
        let seek_rect = Rect::from_min_max(
            pos2(bar.left() + 14.0, bar.top() + 4.0),
            pos2(bar.right() - 14.0, bar.top() + 22.0),
        );
        let seek_resp = ui.interact(seek_rect, Id::new("seek_bar"), Sense::click_and_drag());
        if duration > 0.0 {
            let track_x0 = seek_rect.left() + 5.0;
            let track_x1 = seek_rect.right() - 5.0;
            let x_to_t = |x: f32| (((x - track_x0) / (track_x1 - track_x0)).clamp(0.0, 1.0) as f64) * duration;
            if let Some(pos) = seek_resp.hover_pos().or_else(|| if seek_resp.dragged() { seek_resp.interact_pointer_pos() } else { None }) {
                if seek_resp.hovered() || seek_resp.dragged() {
                    new_hover_seek = Some(x_to_t(pos.x));
                }
            }
            if seek_resp.dragged() || seek_resp.clicked() {
                if let Some(pos) = seek_resp.interact_pointer_pos() {
                    new_seek_drag = Some(x_to_t(pos.x));
                }
            }
            if seek_resp.drag_stopped() || (seek_resp.clicked() && !seek_resp.dragged()) {
                if let Some(t) = new_seek_drag.take() {
                    seek_action = Some(t);
                }
            }
        } else {
            new_hover_seek = None;
            new_seek_drag = None;
        }
        self.seek_drag = new_seek_drag;
        self.hover_seek = new_hover_seek;

        let shown_t = self.seek_drag.unwrap_or(time_pos);
        let shown_t = if duration > 0.0 { shown_t.clamp(0.0, duration) } else { 0.0 };

        // 布局: 左侧播放+时间, 右侧工具
        let row_top = bar.top() + 28.0;
        let row_h = 42.0;
        let left_cluster = Rect::from_min_max(pos2(bar.left() + 12.0, row_top), pos2(bar.left() + 322.0, row_top + row_h));
        let right_total = 30.0 + 4.0 + 56.0 + 4.0 + 48.0 + 4.0 + 48.0 + 4.0 + 30.0 + 4.0 + 80.0 + 10.0 + 30.0 + 4.0 + 30.0 + 4.0 + 30.0;
        let right_start = bar.right() - 12.0 - right_total;

        // 绘制控制栏背景与进度条
        ui.scope_builder(UiBuilder::new().id_salt("controls").max_rect(bar).layout(Layout::top_down(Align::Min)), |ui| {
            ui.multiply_opacity(alpha_mul);
            let p = ui.painter().clone();
            p.rect_filled(bar, 0, if fullscreen { alpha(theme::BG1, 242) } else { theme::BG1 });
            p.line_segment([pos2(bar.left(), bar.top() + 0.5), pos2(bar.right(), bar.top() + 0.5)], Stroke::new(1.0, theme::BORDER));

            // 进度条
            let track_y = seek_rect.center().y;
            let x0 = seek_rect.left() + 5.0;
            let x1 = seek_rect.right() - 5.0;
            p.rect_filled(Rect::from_min_max(pos2(x0, track_y - 1.5), pos2(x1, track_y + 1.5)), CornerRadius::same(2), alpha(theme::TEXT, 30));
            if duration > 0.0 {
                let px = x0 + ((shown_t / duration) as f32).clamp(0.0, 1.0) * (x1 - x0);
                p.rect_filled(Rect::from_min_max(pos2(x0, track_y - 1.5), pos2(px, track_y + 1.5)), CornerRadius::same(2), theme::ACCENT);
                // A-B 循环区间：进度条上高亮区间并标出 A/B 起点，便于确认当前循环范围
                let to_x = |t: f64| x0 + ((t / duration) as f32).clamp(0.0, 1.0) * (x1 - x0);
                let tick_col = Color32::from_rgb(224, 229, 236);
                if let Some(a) = ab_a {
                    let ax = to_x(a);
                    if let Some(b) = ab_b {
                        let bx = to_x(b);
                        if bx > ax + 1.0 {
                            p.rect_filled(Rect::from_min_max(pos2(ax, track_y - 4.0), pos2(bx, track_y + 4.0)), CornerRadius::same(2), alpha(theme::ACCENT, 68));
                        }
                        p.line_segment([pos2(bx, track_y - 6.0), pos2(bx, track_y + 6.0)], Stroke::new(1.5, tick_col));
                    }
                    p.line_segment([pos2(ax, track_y - 6.0), pos2(ax, track_y + 6.0)], Stroke::new(1.5, tick_col));
                }
                let hot = seek_resp.hovered() || seek_resp.dragged();
                p.circle_filled(pos2(px, track_y), if hot { 5.0 } else { 3.6 }, Color32::from_rgb(224, 229, 236));
            }
            if let Some(ht) = new_hover_seek {
                if duration > 0.0 {
                    let hx = x0 + ((ht / duration) as f32).clamp(0.0, 1.0) * (x1 - x0);
                    let label = format_time(ht);
                    let galley = p.layout_no_wrap(label.clone(), theme::mono(10.5), theme::TEXT);
                    let bw = galley.size().x + 14.0;
                    let bx = hx.min(seek_rect.right() - bw * 0.5).max(seek_rect.left() + bw * 0.5);
                    let bubble = Rect::from_center_size(pos2(bx, bar.top() - 10.0), Vec2::new(bw, 22.0));
                    p.rect_filled(bubble, CornerRadius::same(4), theme::SURFACE_ACTIVE);
                    p.rect_stroke(bubble, CornerRadius::same(4), Stroke::new(1.0, theme::BORDER_HI), egui::StrokeKind::Inside);
                    p.text(bubble.center(), Align2::CENTER_CENTER, label, theme::mono(10.5), theme::TEXT);
                }
            }

            // 左侧播放组
            ui.scope_builder(
                UiBuilder::new().id_salt("ctrl_left").max_rect(left_cluster).layout(Layout::left_to_right(Align::Center)),
                |ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    if icon_button(ui, Icon::Prev, 32.0, false, false).on_hover_text("上一集").clicked() { act_prev = true; }
                    if play_button(ui, playing, 38.0).on_hover_text(if playing { "暂停 (空格)" } else { "播放 (空格)" }).clicked() { act_play = true; }
                    if icon_button(ui, Icon::Next, 32.0, false, false).on_hover_text("下一集").clicked() { act_next = true; }
                    ui.add_space(10.0);
                    let time_text = format!("{} / {}", format_time(shown_t), if duration > 0.0 { format_time(duration) } else { "--:--".to_string() });
                    ui.label(RichText::new(time_text).font(theme::mono(11.2)).color(theme::TEXT_SOFT));
                },
            );

            // 右侧工具组：手动定位每个控件，固定宽度自适应最小窗口
            let mut x = right_start;
            let place = |ui: &mut Ui, x: &mut f32, w: f32, h: f32, add: &mut dyn FnMut(&mut Ui)| {
                let r = Rect::from_min_size(pos2(*x, row_top + (row_h - h) * 0.5), Vec2::new(w, h));
                ui.scope_builder(UiBuilder::new().max_rect(r).layout(Layout::left_to_right(Align::Center)), |ui| add(ui));
                *x += w + 4.0;
            };
            // loop icon 30
            place(ui, &mut x, 30.0, 28.0, &mut |ui| {
                if icon_button(ui, loop_icon(loop_mode), 28.0, loop_mode != 0, false).on_hover_text(format!("循环：{} (L)", loop_name(loop_mode))).clicked() { act_loop = true; }
            });
            // speed 56
            place(ui, &mut x, 56.0, 28.0, &mut |ui| {
                let label = format!("{:.2}×", speed);
                if text_button(ui, &label, None, speed_menu_open, Some(56.0), 28.0).on_hover_text("播放速度").clicked() { act_speed = true; }
            });
            // 音轨 48
            place(ui, &mut x, 48.0, 28.0, &mut |ui| {
                if text_button(ui, "音轨", None, audio_popup, Some(48.0), 28.0).on_hover_text("选择音轨").clicked() { act_audio = true; }
            });
            // 字幕 48
            place(ui, &mut x, 48.0, 28.0, &mut |ui| {
                if text_button(ui, "字幕", None, sub_popup, Some(48.0), 28.0).on_hover_text("选择字幕 / 加载外部字幕").clicked() { act_sub = true; }
            });
            let audio_rect = Rect::from_min_size(pos2(x - 4.0 - 48.0 - 4.0 - 48.0 - 4.0 - 56.0 - 4.0 - 30.0 + 0.0, row_top), Vec2::new(1.0, 1.0));
            let _ = audio_rect;
            // mute 30
            place(ui, &mut x, 30.0, 28.0, &mut |ui| {
                let ic = if muted || volume <= 0.0 { Icon::VolumeMute } else if volume < 50.0 { Icon::VolumeLow } else { Icon::VolumeHigh };
                if icon_button(ui, ic, 28.0, muted, false).on_hover_text("静音 (M)").clicked() { act_mute = true; }
            });
            // volume 80
            {
                let vr = Rect::from_min_size(pos2(x, row_top + (row_h - 24.0) * 0.5), Vec2::new(80.0, 24.0));
                ui.scope_builder(UiBuilder::new().max_rect(vr).layout(Layout::left_to_right(Align::Center)), |ui| {
                    let mut v = volume;
                    if volume_slider(ui, &mut v, 80.0) {
                        vol_changed = Some(v);
                    }
                });
                x += 80.0 + 10.0;
            }
            // snapshot 30
            place(ui, &mut x, 30.0, 28.0, &mut |ui| {
                if icon_button(ui, Icon::Snapshot, 28.0, false, false).on_hover_text("截图 (S)").clicked() { act_snapshot = true; }
            });
            // playlist 30
            place(ui, &mut x, 30.0, 28.0, &mut |ui| {
                if icon_button(ui, Icon::Playlist, 28.0, playlist_open, false).on_hover_text("播放列表 (P)").clicked() { act_playlist = true; }
            });
            // fullscreen 30
            place(ui, &mut x, 30.0, 28.0, &mut |ui| {
                if icon_button(ui, if fullscreen_state { Icon::ExitFullscreen } else { Icon::Fullscreen }, 28.0, false, false).on_hover_text(if fullscreen_state { "退出全屏 (Esc)" } else { "全屏 (F)" }).clicked() { act_fullscreen = true; }
            });
        });

        // 记录底部按钮位置用于弹层锚点（按布局公式反推）
        let speed_x = right_start + 30.0 + 4.0;
        let audio_x = speed_x + 56.0 + 4.0;
        let sub_x = audio_x + 48.0 + 4.0;
        self.speed_btn_rect = Rect::from_min_size(pos2(speed_x, row_top + 7.0), Vec2::new(56.0, 28.0));
        self.audio_btn_rect = Rect::from_min_size(pos2(audio_x, row_top + 7.0), Vec2::new(48.0, 28.0));
        self.sub_btn_rect = Rect::from_min_size(pos2(sub_x, row_top + 7.0), Vec2::new(48.0, 28.0));

        if let Some(t) = seek_action {
            self.seek_to(t);
        }
        if act_prev {
            self.play_prev();
        } else if act_next {
            self.play_next(false);
        } else if act_play {
            self.toggle_play();
        } else if act_loop {
            self.cycle_loop();
        } else if act_speed {
            self.context_menu = None;
            self.track_popup = None;
            self.speed_menu_open = !self.speed_menu_open;
        } else if act_audio {
            self.context_menu = None;
            self.speed_menu_open = false;
            self.track_popup = if audio_popup { None } else { self.refresh_tracks(); Some(TrackPopup { page: MenuPage::Audio, anchor: self.audio_btn_rect.center() }) };
        } else if act_sub {
            self.context_menu = None;
            self.speed_menu_open = false;
            self.track_popup = if sub_popup { None } else { self.refresh_tracks(); Some(TrackPopup { page: MenuPage::Subtitle, anchor: self.sub_btn_rect.center() }) };
        } else if act_mute {
            self.toggle_mute();
        } else if let Some(v) = vol_changed {
            self.set_volume(v, true);
        } else if act_snapshot {
            self.snapshot();
        } else if act_playlist {
            self.playlist_open = !self.playlist_open;
            self.cfg.playlist_open = self.playlist_open;
        } else if act_fullscreen {
            let on = !self.fullscreen;
            self.set_fullscreen(ui.ctx(), on);
        }
            }

    fn draw_playlist(&mut self, ui: &mut Ui, panel: Rect, full_w: f32) {
        if self.playlist_anim < 0.01 || panel.width() < 8.0 {
            return;
        }
        let open_alpha = self.playlist_anim.clamp(0.0, 1.0);
        let current = self.current;
        let selected = self.selected;
        let mut action: Option<PlaylistAction> = None;
        let mut next_scroll = self.scroll_to_current;
        let title = "播放列表".to_string();
        let count_text = format!("{} 项", self.playlist.len());
        let item_snapshot: Vec<(String, String, String, u64, bool)> = self
            .playlist
            .iter()
            .map(|m| (m.title.clone(), m.file_name(), m.ext.to_ascii_uppercase(), m.size, m.is_video))
            .collect();
        let mut drag_from = self.pl_drag_from;
        let mut drag_target = self.pl_drag_target;
        let mut drag_commit: Option<(usize, usize)> = None;
        let mut row_rects: Vec<Rect> = Vec::new();
        let list_top = panel.top() + 42.0;

        ui.scope_builder(
            UiBuilder::new().id_salt("playlist_dock").max_rect(panel).layout(Layout::top_down(Align::Min)),
            |ui| {
                ui.set_clip_rect(panel);
                ui.multiply_opacity(open_alpha);
                let p = ui.painter().clone();
                p.rect_filled(panel, 0, theme::BG1);
                p.line_segment([pos2(panel.left() + 0.5, panel.top()), pos2(panel.left() + 0.5, panel.bottom())], Stroke::new(1.0, theme::BORDER));

                // 顶部标题栏
                let header = Rect::from_min_size(panel.min, Vec2::new(panel.width(), 42.0));
                p.line_segment([pos2(header.left(), header.bottom() - 0.5), pos2(header.right(), header.bottom() - 0.5)], Stroke::new(1.0, theme::BORDER));
                let tx = panel.left() + 14.0;
                p.text(pos2(tx, header.center().y), Align2::LEFT_CENTER, &title, theme::bold(13.0), theme::TEXT_SOFT);
                p.text(pos2(tx + 68.0, header.center().y + 1.0), Align2::LEFT_CENTER, &count_text, theme::body(11.0), theme::MUTED);
                ui.scope_builder(
                    UiBuilder::new().id_salt("pl_header_btns").max_rect(Rect::from_min_max(pos2(panel.right() - 116.0, header.top() + 7.0), pos2(panel.right() - 6.0, header.bottom() - 6.0))).layout(Layout::right_to_left(Align::Center)),
                    |ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        if icon_button(ui, Icon::Trash, 27.0, false, false).on_hover_text("清空播放列表").clicked() { action = Some(PlaylistAction::Clear); }
                        if icon_button(ui, Icon::Folder, 27.0, false, false).on_hover_text("添加文件夹").clicked() { action = Some(PlaylistAction::AddFolder); }
                        if icon_button(ui, Icon::Plus, 27.0, false, false).on_hover_text("添加文件").clicked() { action = Some(PlaylistAction::AddFiles); }
                    },
                );

                if item_snapshot.is_empty() {
                    let c = panel.center();
                    draw_icon(&p, Rect::from_center_size(pos2(c.x, c.y - 26.0), Vec2::splat(28.0)), Icon::Playlist, theme::FAINT, 1.5);
                    p.text(pos2(c.x, c.y + 6.0), Align2::CENTER_CENTER, "播放列表为空", theme::body(12.2), theme::MUTED);
                    p.text(pos2(c.x, c.y + 26.0), Align2::CENTER_CENTER, "拖入视频或文件夹即可开始播放", theme::body(10.8), theme::FAINT);
                } else {
                    let list_rect = Rect::from_min_max(pos2(panel.left(), header.bottom()), pos2(panel.right(), panel.bottom()));
                    let mut drag_released = false;
                    ui.scope_builder(UiBuilder::new().id_salt("pl_list").max_rect(list_rect), |ui| {
                        ScrollArea::vertical().id_salt("playlist_scroll").auto_shrink([false, false]).show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 1.0;
                            for (i, (_title, fname, ext, size, is_video)) in item_snapshot.iter().enumerate() {
                                let row_w = (list_rect.width() - 10.0).max(40.0);
                                let (row_rect, resp) = ui.allocate_exact_size(Vec2::new(row_w, 50.0), Sense::click_and_drag());
                                row_rects.push(row_rect);
                                let is_cur = current == Some(i);
                                let is_sel = selected == Some(i) || is_cur;
                                let is_drag_src = drag_from == Some(i);
                                let del_rect = Rect::from_min_max(
                                    pos2(row_rect.right() - 32.0, row_rect.top() + 12.0),
                                    pos2(row_rect.right() - 6.0, row_rect.bottom() - 12.0),
                                );
                                let del_resp = ui.interact(del_rect, Id::new(("pl_del", i)), Sense::click());
                                let del_hov = del_resp.hovered();
                                let hov = resp.hovered();
                                if del_hov || (hov && drag_from.is_none()) {
                                    ui.ctx().set_cursor_icon(if drag_from.is_some() { CursorIcon::Grabbing } else { CursorIcon::PointingHand });
                                }
                                if resp.drag_started() {
                                    drag_from = Some(i);
                                    drag_target = Some(i);
                                }
                                if resp.drag_stopped() && drag_from.is_some() {
                                    drag_released = true;
                                }
                                let painter = ui.painter().clone();
                                if is_drag_src {
                                    painter.rect_filled(row_rect, CornerRadius::same(4), alpha(theme::SURFACE_ACTIVE, 170));
                                    painter.rect_stroke(row_rect.shrink(0.5), CornerRadius::same(4), Stroke::new(1.0, alpha(theme::ACCENT, 120)), egui::StrokeKind::Inside);
                                } else if is_sel {
                                    painter.rect_filled(row_rect, CornerRadius::same(4), alpha(theme::ACCENT, 28));
                                    painter.rect_filled(Rect::from_min_max(row_rect.min, pos2(row_rect.left() + 2.0, row_rect.bottom())), 0, theme::ACCENT);
                                } else if hov {
                                    painter.rect_filled(row_rect, CornerRadius::same(4), alpha(theme::SURFACE_HI, 170));
                                }
                                // 序号/正在播放标记
                                let idx_x = row_rect.left() + 22.0;
                                if is_cur {
                                    draw_icon(&painter, Rect::from_center_size(pos2(idx_x, row_rect.center().y), Vec2::splat(12.0)), Icon::Play, theme::ACCENT, 1.6);
                                } else {
                                    painter.text(pos2(idx_x, row_rect.center().y), Align2::CENTER_CENTER, format!("{:02}", i + 1), theme::mono(10.0), theme::FAINT);
                                }
                                let max_w = row_rect.width() - 22.0 - 14.0 - 34.0;
                                let disp = ellipsize(&painter, fname, &theme::body(12.4), max_w);
                                let text_col = if is_cur { theme::TEXT } else { theme::TEXT_SOFT };
                                painter.text(pos2(row_rect.left() + 36.0, row_rect.center().y - 8.0), Align2::LEFT_CENTER, disp, theme::body(12.4), text_col);
                                let meta = format!("{} · {}", ext, format_size(*size));
                                painter.text(pos2(row_rect.left() + 36.0, row_rect.center().y + 10.0), Align2::LEFT_CENTER, meta, theme::body(10.2), theme::FAINT);
                                // 单条移除按钮：常驻淡显，悬停变危险色，不增加行内拥挤感
                                let del_col = if del_hov { theme::DANGER } else { alpha(theme::FAINT, 150) };
                                draw_icon(&painter, Rect::from_center_size(del_rect.center(), Vec2::splat(12.0)), Icon::Close, del_col, 1.6);
                                let _ = is_video;
                                if del_resp.clicked() {
                                    action = Some(PlaylistAction::Remove(i));
                                } else if resp.clicked() && drag_from.is_none() {
                                    action = Some(PlaylistAction::Play(i));
                                }
                                if next_scroll && is_cur {
                                    ui.scroll_to_rect(row_rect, Some(Align::Center));
                                }
                            }
                            // 拖动排序：根据指针在行中心的位置计算插入点（自动适配滚动后的可见行）
                            if drag_from.is_some() {
                                if let Some(pp) = ui.ctx().input(|inp| inp.pointer.interact_pos().or(inp.pointer.latest_pos())) {
                                    let mut t = row_rects.len();
                                    for (k, r) in row_rects.iter().enumerate() {
                                        if pp.y < r.center().y {
                                            t = k;
                                            break;
                                        }
                                    }
                                    drag_target = Some(t);
                                }
                                if let (Some(_f), Some(t)) = (drag_from, drag_target) {
                                    let y = if t == 0 {
                                        row_rects.first().map(|r| r.top()).unwrap_or(list_top)
                                    } else if t >= row_rects.len() {
                                        row_rects.last().map(|r| r.bottom()).unwrap_or(list_top)
                                    } else {
                                        row_rects[t].top()
                                    };
                                    ui.painter().line_segment(
                                        [pos2(list_rect.left() + 8.0, y), pos2(list_rect.right() - 12.0, y)],
                                        Stroke::new(2.0, theme::ACCENT),
                                    );
                                    ui.painter().circle_filled(pos2(list_rect.left() + 8.0, y), 2.5, theme::ACCENT);
                                }
                            }
                        });
                    });
                    if drag_from.is_some() && drag_released {
                        if let (Some(f), Some(t)) = (drag_from, drag_target) {
                            drag_commit = Some((f, t));
                        }
                        drag_from = None;
                        drag_target = None;
                    }
                    next_scroll = false;
                }
            },
        );
        let _ = full_w;
        self.scroll_to_current = next_scroll;
        self.pl_drag_from = drag_from;
        self.pl_drag_target = drag_target;
        self.pl_row_rects = if item_snapshot.is_empty() { Vec::new() } else { row_rects };
        if let Some((f, t)) = drag_commit {
            self.move_playlist(f, t);
            return;
        }
        if let Some(a) = action {
            match a {
                PlaylistAction::Play(i) => self.play_index(i),
                PlaylistAction::Remove(i) => self.remove_index(i),
                PlaylistAction::AddFiles => self.add_files_clicked(),
                PlaylistAction::AddFolder => self.add_folder_clicked(),
                PlaylistAction::Clear => self.clear_playlist(),
            }
        }
    }

    fn draw_osd(&mut self, ctx: &egui::Context, screen: Rect) {
        let Some(osd) = self.osd.clone() else { return };
        let elapsed = osd.start.elapsed().as_secs_f32();
        if elapsed > osd.dur {
            self.osd = None;
            return;
        }
        let a = if elapsed > osd.dur - 0.3 { ((osd.dur - elapsed) / 0.3).clamp(0.0, 1.0) } else { 1.0 };
        let font = theme::body(12.4);
        let icon_w = if osd.icon.is_some() { 18.0 } else { 0.0 };
        let est_text_w: f32 = osd
            .text
            .chars()
            .map(|c| if c.is_ascii() { 7.2 } else { 12.6 })
            .sum();
        let w = (est_text_w + icon_w + 26.0).min(screen.width() - 24.0);
        let y = if self.fullscreen { screen.top() + 22.0 } else { screen.top() + TOP_H + 14.0 };
        let rect = Rect::from_center_size(pos2(screen.center().x, y + 15.0), Vec2::new(w, 32.0));
        egui::Area::new(Id::new("osd_area"))
            .order(Order::Foreground)
            .fixed_pos(rect.min)
            .interactable(false)
            .show(ctx, |ui| {
                ui.multiply_opacity(a);
                let p = ui.painter().clone();
                p.rect_filled(rect, CornerRadius::same(6), alpha(theme::SURFACE, 238));
                p.rect_stroke(rect, CornerRadius::same(6), Stroke::new(1.0, theme::BORDER_HI), egui::StrokeKind::Inside);
                let mut x = rect.left() + 13.0;
                if let Some(ic) = osd.icon {
                    draw_icon(&p, Rect::from_center_size(pos2(x + 7.0, rect.center().y), Vec2::splat(14.0)), ic, theme::ACCENT, 1.5);
                    x += 18.0;
                }
                p.text(pos2(x, rect.center().y), Align2::LEFT_CENTER, ellipsize(&p, &osd.text, &font, rect.width() - (x - rect.left()) - 12.0), font, theme::TEXT);
            });
    }

    fn draw_drop_overlay(&self, ui: &Ui, screen: Rect) {
        let p = ui.painter();
        p.rect_filled(screen, 0, alpha(theme::BG0, 215));
        let box_rect = Rect::from_center_size(screen.center(), Vec2::new(430.0_f32.min(screen.width() - 60.0), 168.0));
        p.rect_filled(box_rect, CornerRadius::same(10), alpha(theme::SURFACE, 230));
        p.rect_stroke(box_rect, CornerRadius::same(10), Stroke::new(1.5, alpha(theme::ACCENT, 170)), egui::StrokeKind::Inside);
        let c = box_rect.center();
        draw_icon(p, Rect::from_center_size(pos2(c.x, c.y - 38.0), Vec2::splat(26.0)), Icon::Plus, theme::ACCENT, 1.7);
        p.text(pos2(c.x, c.y + 2.0), Align2::CENTER_CENTER, "松开以播放", theme::bold(16.0), theme::TEXT);
        p.text(pos2(c.x, c.y + 28.0), Align2::CENTER_CENTER, "同目录的其余剧集会自动加入待播列表", theme::body(11.8), theme::MUTED);
    }

    fn draw_speed_menu(&mut self, ctx: &egui::Context, screen: Rect) {
        if !self.speed_menu_open {
            return;
        }
        let rows: Vec<MenuRow> = self.menu_rows_for_page(MenuPage::Speed);
        let h = self.menu_height(&rows);
        let anchor = if self.speed_btn_rect != Rect::NOTHING { self.speed_btn_rect.center() } else { screen.center() };
        let x = (anchor.x - 62.0).min(screen.right() - 124.0 - 6.0).max(screen.left() + 6.0);
        let y = (anchor.y - h - 8.0).max(screen.top() + 6.0);
        let rect = Rect::from_min_size(pos2(x, y), Vec2::new(124.0, h));
        self.speed_menu_rect = rect;
        let mut action: Option<MenuAction> = None;
        let mut close = false;

        egui::Area::new(Id::new("speed_menu_backdrop"))
            .order(Order::Foreground)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let (r, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
                let _ = r;
                if resp.clicked() {
                    close = true;
                }
            });
        egui::Area::new(Id::new("speed_menu_area"))
            .order(Order::Foreground)
            .fixed_pos(rect.min)
            .show(ctx, |ui| {
                Frame::new()
                    .fill(theme::SURFACE)
                    .stroke(Stroke::new(1.0, theme::BORDER_HI))
                    .corner_radius(CornerRadius::same(7))
                    .inner_margin(Margin::same(6))
                    .shadow(egui::epaint::Shadow { offset: [0, 6], blur: 18, spread: 0, color: Color32::from_black_alpha(120) })
                    .show(ui, |ui| {
                        ui.set_width(112.0);
                        ui.spacing_mut().item_spacing.y = 1.0;
                        for row in &rows {
                            if let MenuRow::Action { label, selected, action: act, .. } = row {
                                if menu_entry(ui, label, *selected, None, false, 112.0, 29.0).clicked() {
                                    action = Some(act.clone());
                                    close = true;
                                }
                            }
                        }
                    });
            });

        if close {
            self.speed_menu_open = false;
        }
        if let Some(a) = action {
            self.speed_menu_open = false;
            self.exec_menu_action(ctx, screen, a);
        }
    }

    fn draw_context_menu(&mut self, ctx: &egui::Context, screen: Rect) {
        let Some(pos) = self.context_menu else { return };
        let main_rows = self.menu_rows_for_page(MenuPage::Main);
        let main_h = self.menu_height(&main_rows);
        let main_rect = Rect::from_min_size(pos, Vec2::new(MENU_W, main_h));
        self.last_context_rect = main_rect;
        self.last_sub_rect = Rect::NOTHING;
        let mut hovered_any_main = false;
        let mut hovered_sub_row: Option<(MenuPage, f32)> = None;
        let mut main_action: Option<MenuAction> = None;
        let mut close = false;

        egui::Area::new(Id::new("ctx_backdrop"))
            .order(Order::Foreground)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let (_, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
                if resp.clicked() || resp.secondary_clicked() {
                    
                    close = true;
                }
            });

        egui::Area::new(Id::new("ctx_main"))
            .order(Order::Foreground)
            .fixed_pos(main_rect.min)
            .show(ctx, |ui| {
                Frame::new()
                    .fill(theme::SURFACE)
                    .stroke(Stroke::new(1.0, theme::BORDER_HI))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::same(6))
                    .shadow(egui::epaint::Shadow { offset: [0, 8], blur: 22, spread: 0, color: Color32::from_black_alpha(140) })
                    .show(ui, |ui| {
                        ui.set_width(MENU_W - 12.0);
                        ui.spacing_mut().item_spacing.y = 1.0;
                        for row in &main_rows {
                            match row {
                                MenuRow::Sep => {
                                    let (r, _) = ui.allocate_exact_size(Vec2::new(MENU_W - 12.0, 8.0), Sense::hover());
                                    ui.painter().line_segment([pos2(r.left() + 8.0, r.center().y), pos2(r.right() - 8.0, r.center().y)], Stroke::new(1.0, theme::BORDER));
                                }
                                MenuRow::Header(t) => {
                                    let (r, _) = ui.allocate_exact_size(Vec2::new(MENU_W - 12.0, 23.0), Sense::hover());
                                    ui.painter().text(pos2(r.left() + 10.0, r.center().y), Align2::LEFT_CENTER, t, theme::body(10.8), theme::FAINT);
                                }
                                MenuRow::Action { label, selected, shortcut, action } => {
                                    let resp = menu_entry(ui, label, *selected, *shortcut, false, MENU_W - 12.0, MENU_ROW_H);
                                    if resp.hovered() { hovered_any_main = true; }
                                    if resp.clicked() { main_action = Some(action.clone()); close = true; }
                                }
                                MenuRow::Sub { label, page } => {
                                    let is_open = self.menu_sub == Some(*page);
                                    let resp = menu_entry(ui, label, is_open, None, true, MENU_W - 12.0, MENU_ROW_H);
                                    if resp.hovered() || resp.clicked() {
                                        hovered_any_main = true;
                                        hovered_sub_row = Some((*page, resp.rect.top()));
                                    }
                                }
                            }
                        }
                    });
            });

        if let Some((page, top)) = hovered_sub_row {
            if self.menu_sub != Some(page) {
                self.menu_sub = Some(page);
            }
            self.menu_sub_y = top;
        } else if hovered_any_main {
            self.menu_sub = None;
        }

        if let Some(page) = self.menu_sub {
            let rows = self.menu_rows_for_page(page);
            let h = self.menu_height(&rows);
            let sx = if main_rect.right() + SUBMENU_W + 4.0 <= screen.right() { main_rect.right() + 2.0 } else { (main_rect.left() - SUBMENU_W - 2.0).max(screen.left() + 4.0) };
            let sy = self.menu_sub_y.min(screen.bottom() - h - 6.0).max(screen.top() + 6.0);
            let sub_rect = Rect::from_min_size(pos2(sx, sy), Vec2::new(SUBMENU_W, h));
            self.last_sub_rect = sub_rect;
            let mut sub_action: Option<MenuAction> = None;
            let mut sub_hover = false;
            egui::Area::new(Id::new("ctx_sub"))
                .order(Order::Foreground)
                .fixed_pos(sub_rect.min)
                .default_size(Vec2::new(SUBMENU_W, h))
                .show(ctx, |ui| {
                    Frame::new()
                        .fill(theme::SURFACE)
                        .stroke(Stroke::new(1.0, theme::BORDER_HI))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::same(6))
                        .shadow(egui::epaint::Shadow { offset: [0, 8], blur: 22, spread: 0, color: Color32::from_black_alpha(140) })
                        .show(ui, |ui| {
                            ui.set_width(SUBMENU_W - 12.0);
                            ui.spacing_mut().item_spacing.y = 1.0;
                            let max_scroll = (h - 12.0).max(20.0);
                            ui.set_height(max_scroll);
                            ScrollArea::vertical().id_salt(("ctx_sub_scroll", page as u8)).max_height(max_scroll).auto_shrink([false, true]).show(ui, |ui| {
                                for row in &rows {
                                    match row {
                                        MenuRow::Sep => {
                                            let (r, _) = ui.allocate_exact_size(Vec2::new(SUBMENU_W - 12.0, 8.0), Sense::hover());
                                            ui.painter().line_segment([pos2(r.left() + 8.0, r.center().y), pos2(r.right() - 8.0, r.center().y)], Stroke::new(1.0, theme::BORDER));
                                        }
                                        MenuRow::Header(t) => {
                                            let (r, _) = ui.allocate_exact_size(Vec2::new(SUBMENU_W - 12.0, 23.0), Sense::hover());
                                            ui.painter().text(pos2(r.left() + 10.0, r.center().y), Align2::LEFT_CENTER, t, theme::body(10.8), theme::FAINT);
                                        }
                                        MenuRow::Action { label, selected, action, .. } => {
                                            let resp = menu_entry(ui, label, *selected, None, false, SUBMENU_W - 12.0, MENU_ROW_H);
                                            if resp.hovered() { sub_hover = true; }
                                            if resp.clicked() {  sub_action = Some(action.clone()); close = true; }
                                        }
                                        MenuRow::Sub { .. } => {}
                                    }
                                }
                            });
                        });
                });
            let _ = sub_hover;
            if let Some(a) = sub_action {
                main_action = Some(a);
            }
        }

        if close || main_action.is_some() {
            self.context_menu = None;
            self.menu_sub = None;
        }
        if let Some(a) = main_action {
            self.exec_menu_action(ctx, screen, a);
        }
    }

    fn draw_track_popup(&mut self, ctx: &egui::Context, screen: Rect) {
        let Some(pop) = self.track_popup else { return };
        let page = pop.page;
        let rows = self.menu_rows_for_page(page);
        let content_h = self.menu_height(&rows);
        let w = SUBMENU_W;
        let h = content_h;
        let x = (pop.anchor.x - w * 0.5).min(screen.right() - w - 6.0).max(screen.left() + 6.0);
        let y = (pop.anchor.y - 44.0 - h).max(screen.top() + 8.0).min(screen.bottom() - h - 8.0);
        let rect = Rect::from_min_size(pos2(x, y), Vec2::new(w, h));
        let mut action: Option<MenuAction> = None;
        let mut close = false;

        egui::Area::new(Id::new("track_popup_backdrop"))
            .order(Order::Foreground)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let (_, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
                if resp.clicked() || resp.secondary_clicked() {
                    
                    close = true;
                }
            });
        egui::Area::new(Id::new("track_popup_area"))
            .order(Order::Foreground)
            .fixed_pos(rect.min)
            .default_size(Vec2::new(w, h))
            .show(ctx, |ui| {
                Frame::new()
                    .fill(theme::SURFACE)
                    .stroke(Stroke::new(1.0, theme::BORDER_HI))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::same(6))
                    .shadow(egui::epaint::Shadow { offset: [0, 8], blur: 22, spread: 0, color: Color32::from_black_alpha(140) })
                    .show(ui, |ui| {
                        ui.set_width(w - 12.0);
                        ui.spacing_mut().item_spacing.y = 1.0;
                        let max_scroll = (h - 12.0).max(20.0);
                        ui.set_height(max_scroll);
                        ScrollArea::vertical().id_salt(("track_popup_scroll", page as u8)).max_height(max_scroll).auto_shrink([false, true]).show(ui, |ui| {
                            for row in &rows {
                                match row {
                                    MenuRow::Sep => {
                                        let (r, _) = ui.allocate_exact_size(Vec2::new(w - 12.0, 8.0), Sense::hover());
                                        ui.painter().line_segment([pos2(r.left() + 8.0, r.center().y), pos2(r.right() - 8.0, r.center().y)], Stroke::new(1.0, theme::BORDER));
                                    }
                                    MenuRow::Header(t) => {
                                        let (r, _) = ui.allocate_exact_size(Vec2::new(w - 12.0, 23.0), Sense::hover());
                                        ui.painter().text(pos2(r.left() + 10.0, r.center().y), Align2::LEFT_CENTER, t, theme::body(10.8), theme::FAINT);
                                    }
                                    MenuRow::Action { label, selected, action: act, .. } => {
                                        let resp = menu_entry(ui, label, *selected, None, false, w - 12.0, MENU_ROW_H);
                                        if resp.clicked() {
                                            
                                            action = Some(act.clone());
                                            close = true;
                                        }
                                    }
                                    MenuRow::Sub { .. } => {}
                                }
                            }
                        });
                    });
            });

        if close {
            
            self.track_popup = None;
        }
        if let Some(a) = action {
            
            self.track_popup = None;
            self.exec_menu_action(ctx, screen, a);
        }
    }

    fn draw_settings(&mut self, ctx: &egui::Context, screen: Rect) {
        if self.settings_anim < 0.01 {
            return;
        }
        let anim = self.settings_anim;
        let interactive = self.settings_open;
        let mut close_clicked = false;

        egui::Area::new(Id::new("settings_backdrop"))
            .order(Order::Foreground)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let (r, resp) = ui.allocate_exact_size(screen.size(), if interactive { Sense::click() } else { Sense::hover() });
                ui.painter().rect_filled(r, 0, Color32::from_rgba_unmultiplied(6, 8, 11, (160.0 * anim) as u8));
                if interactive && resp.clicked() {
                    close_clicked = true;
                }
            });

        let mut auto_next = self.cfg.auto_next;
        let mut loop_mode = self.cfg.loop_mode;
        let mut save_recent = self.cfg.save_recent;
        let mut auto_load_folder = self.cfg.auto_load_folder;
        let mut resume_enabled = self.cfg.resume_enabled;
        let mut clear_progress = false;
        let mut always_on_top = self.always_on_top;
        let mut hwdec = self.cfg.hwdec.clone();
        let mut clear_recent = false;
        let mut done_clicked = false;
        let mut dirty = false;

        let card_size = Vec2::new(500.0_f32.min(screen.width() - 36.0), 604.0_f32.min(screen.height() - 36.0));
        let card_pos = screen.center() - card_size * 0.5;

        let area_resp = egui::Area::new(Id::new("settings_card"))
            .order(Order::Foreground)
            .fixed_pos(card_pos)
            .show(ctx, |ui| {
                ui.multiply_opacity(anim);
                Frame::new()
                    .fill(theme::SURFACE)
                    .stroke(Stroke::new(1.0, theme::BORDER_HI))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::same(20))
                    .shadow(egui::epaint::Shadow { offset: [0, 12], blur: 32, spread: 0, color: Color32::from_black_alpha(130) })
                    .show(ui, |ui| {
                        ui.set_width(card_size.x - 40.0);
                        ui.set_min_height(card_size.y - 40.0);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("设置").font(theme::bold(18.0)).color(theme::TEXT));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if icon_button(ui, Icon::Close, 30.0, false, false).on_hover_text("关闭").clicked() {
                                    done_clicked = true;
                                }
                            });
                        });
                        ui.add_space(6.0);
                        let line = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover()).0;
                        ui.painter().rect_filled(line, 0, theme::BORDER);

                        ScrollArea::vertical().id_salt("settings_scroll").auto_shrink([false, false]).max_height((card_size.y - 40.0 - 88.0).max(180.0)).show(ui, |ui| {
                            ui.add_space(10.0);
                            section_label(ui, "播放");
                            setting_toggle_row(ui, "自动播放下一集", "当前文件播完后，按列表顺序继续", &mut auto_next);
                            ui.add_space(4.0);
                            setting_toggle_row(ui, "自动加载同目录媒体", "打开单个文件时，把同目录其他剧集按自然顺序加入待播列表", &mut auto_load_folder);
                            ui.add_space(4.0);
                            self.set_resume_rect = setting_toggle_row(ui, "记住播放进度", "再次打开同一个视频时，从上次停下的位置继续播放", &mut resume_enabled);
                            if resume_enabled {
                                ui.horizontal(|ui| {
                                    if text_button(ui, "清除续播记录", Some(Icon::Trash), false, Some(118.0), 28.0).clicked() {
                                        clear_progress = true;
                                    }
                                });
                            }
                            ui.add_space(8.0);
                            setting_label_row(ui, "循环模式", "列表循环 / 单曲循环 / 不循环");
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                for (m, label) in [(0u8, "不循环"), (1, "列表循环"), (2, "单曲循环")] {
                                    let selected = loop_mode == m;
                                    if text_button(ui, label, None, selected, Some(92.0), 30.0).clicked() {
                                        loop_mode = m;
                                    }
                                }
                            });
                            ui.add_space(8.0);
                            setting_toggle_row(ui, "记住最近播放", "在欢迎页显示最近打开过的媒体", &mut save_recent);
                            if save_recent {
                                ui.horizontal(|ui| {
                                    if text_button(ui, "清空最近记录", Some(Icon::Trash), false, Some(118.0), 28.0).clicked() {
                                        clear_recent = true;
                                    }
                                });
                            }

                            ui.add_space(12.0);
                            section_label(ui, "窗口与引擎");
                            setting_toggle_row(ui, "窗口置顶", "让播放器始终显示在其他窗口之上（T）", &mut always_on_top);
                            ui.add_space(8.0);
                            setting_label_row(ui, "硬件解码", "下次启动星光播放器后生效");
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                for (val, label) in [("auto-safe", "自动（推荐）"), ("no", "关闭（兼容）")] {
                                    let selected = hwdec == val;
                                    if text_button(ui, label, None, selected, Some(118.0), 30.0).clicked() {
                                        hwdec = val.to_string();
                                    }
                                }
                            });

                            ui.add_space(14.0);
                            section_label(ui, "快捷键与鼠标");
                            ui.add_space(2.0);
                            for (k, desc) in [
                                ("Space", "播放 / 暂停"),
                                ("← / →", "快退 / 快进 5 秒（Shift 30 秒）"),
                                ("↑ / ↓", "音量 +5 / -5"),
                                ("M / F", "静音 / 全屏"),
                                ("Ctrl+O", "打开文件（加 Shift 打开文件夹）"),
                                ("P / S", "播放列表 / 截图"),
                                ("C / A", "切换字幕轨道 / 音轨"),
                                ("L / T", "循环模式 / 窗口置顶"),
                                ("[ / ] / \\", "A 点 / B 点 / 清除 A-B 循环"),
                                (", / .", "逐帧后退 / 前进（自动暂停）"),
                                ("滚轮 / 双击画面", "调整音量 / 切换全屏"),
                                ("右键画面", "音轨、字幕、音画同步、循环与 A-B、倍速等菜单"),
                            ] {
                                ui.horizontal(|ui| {
                                    let (kr, _) = ui.allocate_exact_size(Vec2::new(82.0, 22.0), Sense::hover());
                                    let p = ui.painter();
                                    p.rect_filled(kr, CornerRadius::same(4), theme::BG1);
                                    p.rect_stroke(kr, CornerRadius::same(4), Stroke::new(1.0, theme::BORDER), egui::StrokeKind::Inside);
                                    p.text(kr.center(), Align2::CENTER_CENTER, k, theme::mono(10.2), theme::TEXT_SOFT);
                                    ui.label(RichText::new(desc).font(theme::body(11.8)).color(theme::TEXT_SOFT));
                                });
                            }
                            ui.add_space(10.0);
                        });

                        ui.horizontal(|ui| {
                            ui.label(RichText::new(concat!("星光播放器 v", env!("CARGO_PKG_VERSION"), " · libmpv 内核")).font(theme::body(10.8)).color(theme::MUTED));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if text_button(ui, "完成", None, true, Some(84.0), 32.0).clicked() {
                                    done_clicked = true;
                                }
                            });
                        });
                    });
            });

        self.settings_card_rect = area_resp.response.rect;

        if auto_next != self.cfg.auto_next {
            self.cfg.auto_next = auto_next;
            dirty = true;
        }
        if auto_load_folder != self.cfg.auto_load_folder {
            self.cfg.auto_load_folder = auto_load_folder;
            dirty = true;
        }
        if resume_enabled != self.cfg.resume_enabled {
            self.cfg.resume_enabled = resume_enabled;
            dirty = true;
            self.set_osd(if resume_enabled { "已开启播放进度记忆" } else { "已关闭播放进度记忆" }, Some(Icon::Play));
        }
        if clear_progress {
            self.cfg.progress.clear();
            self.pending_resume = None;
            dirty = true;
            self.set_osd("续播记录已清空", Some(Icon::Trash));
        }
        if loop_mode != self.cfg.loop_mode {
            self.cfg.loop_mode = loop_mode;
            dirty = true;
        }
        if save_recent != self.cfg.save_recent {
            self.cfg.save_recent = save_recent;
            dirty = true;
            if !save_recent {
                self.cfg.recent.clear();
            }
        }
        if clear_recent {
            self.cfg.recent.clear();
            dirty = true;
            self.set_osd("最近播放记录已清空", Some(Icon::Trash));
        }
        if always_on_top != self.always_on_top {
            self.set_always_on_top(ctx, always_on_top);
            dirty = true;
        }
        if hwdec != self.cfg.hwdec {
            self.cfg.hwdec = hwdec;
            dirty = true;
            self.set_osd("硬件解码设置将在下次启动生效", Some(Icon::Settings));
        }
        if dirty {
            self.save_config();
        }
        if done_clicked || close_clicked {
            self.settings_open = false;
            self.save_config();
        }
    }

    fn write_test_state(&mut self) {
        let Some(dir) = self.test_dir.clone() else { return };
        let now = Instant::now();
        if now.duration_since(self.last_state_write).as_millis() < 180 {
            return;
        }
        self.last_state_write = now;
        let audio: Vec<_> = self
            .tracks
            .iter()
            .filter(|t| t.kind == "audio")
            .map(|t| serde_json::json!({"id": t.id, "label": t.label(), "selected": t.selected, "lang": t.lang, "title": t.title, "codec": t.codec}))
            .collect();
        let subs: Vec<_> = self
            .tracks
            .iter()
            .filter(|t| t.kind == "sub")
            .map(|t| serde_json::json!({"id": t.id, "label": t.label(), "selected": t.selected, "external": t.external, "file": t.external_filename}))
            .collect();
        let r = self.last_stage_rect;
        let state = serde_json::json!({
            "paused": self.paused,
            "playing": self.is_playing(),
            "ended": self.ended,
            "file_loaded": self.file_loaded,
            "has_video": self.has_video,
            "time_pos": self.time_pos,
            "duration": self.duration,
            "volume": self.volume,
            "muted": self.muted,
            "speed": self.speed,
            "current": self.current_item().map(|m| m.file_name()),
            "current_index": self.current,
            "playlist_len": self.playlist.len(),
            "playlist": self.playlist.iter().map(|m| m.file_name()).collect::<Vec<_>>(),
            "playlist_open": self.playlist_open,
            "playlist_width": self.cfg.playlist_width,
            "playlist_rows": self.pl_row_rects.iter().map(|r| [r.left(), r.top(), r.width(), r.height()]).collect::<Vec<_>>(),
            "pl_handle": [self.pl_handle_rect.left(), self.pl_handle_rect.top(), self.pl_handle_rect.width(), self.pl_handle_rect.height()],
            "sub_delay": self.sub_delay,
            "audio_delay": self.audio_delay,
            "ab_a": self.ab_a,
            "ab_b": self.ab_b,
            "mpv_ab_a": self.mpv.as_ref().and_then(|m| m.get_double("ab-loop-a")),
            "mpv_ab_b": self.mpv.as_ref().and_then(|m| m.get_double("ab-loop-b")),
            "progress_count": self.cfg.progress.len(),
            "resume_enabled": self.cfg.resume_enabled,
            "cursor_hidden": self.cursor_hidden,
            "osd_text": self.osd.as_ref().map(|o| o.text.clone()).unwrap_or_default(),
            "set_resume_rect": [self.set_resume_rect.left(), self.set_resume_rect.top(), self.set_resume_rect.width(), self.set_resume_rect.height()],
            "fullscreen": self.fullscreen,
            "controls_alpha": self.controls_alpha,
            "loop_mode": self.cfg.loop_mode,
            "tracks": {
                "audio": audio,
                "subtitle": subs,
            },
            "sibling_subs": self.sibling_subs.iter().map(|c| c.name.clone()).collect::<Vec<_>>(),
            "context_menu": self.context_menu.is_some(),
            "context_sub": self.menu_sub.map(|p| format!("{p:?}")),
            "track_popup": self.track_popup.map(|p| format!("{:?}", p.page)),
            "settings_open": self.settings_open,
            "stage": [r.left(), r.top(), r.width(), r.height()],
            "screen": [self.last_screen_w, self.last_screen_h],
            "context_rect": [self.last_context_rect.left(), self.last_context_rect.top(), self.last_context_rect.width(), self.last_context_rect.height()],
            "sub_rect": [self.last_sub_rect.left(), self.last_sub_rect.top(), self.last_sub_rect.width(), self.last_sub_rect.height()],
            "audio_btn": [self.audio_btn_rect.left(), self.audio_btn_rect.top(), self.audio_btn_rect.width(), self.audio_btn_rect.height()],
            "sub_btn": [self.sub_btn_rect.left(), self.sub_btn_rect.top(), self.sub_btn_rect.width(), self.sub_btn_rect.height()],
            "speed_btn": [self.speed_btn_rect.left(), self.speed_btn_rect.top(), self.speed_btn_rect.width(), self.speed_btn_rect.height()],
            "auto_load_folder": self.cfg.auto_load_folder,
        });
        let _ = std::fs::write(dir.join("state.json"), state.to_string());
    }
}

impl eframe::App for StarlightApp {
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        let Some(dir) = self.test_dir.clone() else { return };
        if self.test_drag_stage > 0 {
            let stage = self.test_drag_stage;
            if stage == 1 {
                let p = self.test_drag_start;
                raw_input.events.push(egui::Event::PointerMoved(p));
                raw_input.events.push(egui::Event::PointerButton {
                    pos: p,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                });
                self.test_drag_stage = 2;
            } else if stage == 2 {
                let mid = Pos2::new(
                    (self.test_drag_start.x + self.test_drag_end.x) * 0.5,
                    (self.test_drag_start.y + self.test_drag_end.y) * 0.5,
                );
                raw_input.events.push(egui::Event::PointerMoved(mid));
                self.test_drag_stage = 3;
            } else {
                let p = self.test_drag_end;
                raw_input.events.push(egui::Event::PointerMoved(p));
                raw_input.events.push(egui::Event::PointerButton {
                    pos: p,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                });
                self.test_drag_stage = 0;
            }
            self.test_pointer = Some(self.test_drag_end);
            ctx.request_repaint();
            return;
        }
        if let Ok(txt) = std::fs::read_to_string(dir.join("drag.request")) {
            let t = txt.trim().to_string();
            if !t.is_empty() && t != self.test_drag_last {
                if let Some((a, b)) = parse_drag(&t) {
                    self.test_drag_last = t;
                    self.test_drag_start = a;
                    self.test_drag_end = b;
                    self.test_drag_stage = 1;
                    ctx.request_repaint();
                }
            }
        }
        if let Ok(txt) = std::fs::read_to_string(dir.join("pointer.request")) {
            if txt.trim() == "clear" {
                self.test_pointer = None;
            } else if let Some(p) = parse_xy(&txt) {
                self.test_pointer = Some(p);
            }
        }
        if let Some(p) = self.test_click_release.take() {
            
            raw_input.events.push(egui::Event::PointerMoved(p));
            raw_input.events.push(egui::Event::PointerButton {
                pos: p,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            });
            ctx.request_repaint();
        } else if let Ok(txt) = std::fs::read_to_string(dir.join("click.request")) {
            let t = txt.trim().to_string();
            if !t.is_empty() && t != self.test_last_click {
                
                if let Some(p) = parse_xy(&t) {
                    self.test_last_click = t;
                    self.test_pointer = Some(p);
                    raw_input.events.push(egui::Event::PointerMoved(p));
                    raw_input.events.push(egui::Event::PointerButton {
                        pos: p,
                        button: egui::PointerButton::Primary,
                        pressed: true,
                        modifiers: egui::Modifiers::NONE,
                    });
                    self.test_click_release = Some(p);
                    ctx.request_repaint();
                }
            }
        }
        if let Some(p) = self.test_rclick_release.take() {
            
            raw_input.events.push(egui::Event::PointerMoved(p));
            raw_input.events.push(egui::Event::PointerButton {
                pos: p,
                button: egui::PointerButton::Secondary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            });
            ctx.request_repaint();
        } else if let Ok(txt) = std::fs::read_to_string(dir.join("rclick.request")) {
            let t = txt.trim().to_string();
            if !t.is_empty() && t != self.test_last_rclick {
                
                if let Some(p) = parse_xy(&t) {
                    self.test_last_rclick = t;
                    self.test_pointer = Some(p);
                    raw_input.events.push(egui::Event::PointerMoved(p));
                    raw_input.events.push(egui::Event::PointerButton {
                        pos: p,
                        button: egui::PointerButton::Secondary,
                        pressed: true,
                        modifiers: egui::Modifiers::NONE,
                    });
                    self.test_rclick_release = Some(p);
                    ctx.request_repaint();
                }
            }
        }
        if let Some(p) = self.test_pointer {
            raw_input.events.push(egui::Event::PointerMoved(p));
        }
        let wheel_req = dir.join("wheel.request");
        if let Ok(txt) = std::fs::read_to_string(&wheel_req) {
            let _ = std::fs::remove_file(&wheel_req);
            let head = txt.trim().split('#').next().unwrap_or("").trim();
            if let Ok(dy) = head.parse::<f32>() {
                raw_input.events.push(egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: Vec2::new(0.0, dy),
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Unknown,
                    modifiers: egui::Modifiers::NONE,
                });
                ctx.request_repaint();
            }
        }
        if let Some(k) = self.test_key_release.take() {
            raw_input.events.push(egui::Event::Key {
                key: k,
                physical_key: None,
                pressed: false,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            });
            ctx.request_repaint();
        }
        if let Ok(txt) = std::fs::read_to_string(dir.join("key.request")) {
            let t = txt.trim().to_string();
            if !t.is_empty() && t != self.test_last_key {
                let name = t.split('#').next().unwrap_or("").trim().to_ascii_lowercase();
                let key = match name.as_str() {
                    "space" => Some(egui::Key::Space),
                    "left" => Some(egui::Key::ArrowLeft),
                    "right" => Some(egui::Key::ArrowRight),
                    "up" => Some(egui::Key::ArrowUp),
                    "down" => Some(egui::Key::ArrowDown),
                    "escape" => Some(egui::Key::Escape),
                    "home" => Some(egui::Key::Home),
                    "end" => Some(egui::Key::End),
                    "f" => Some(egui::Key::F),
                    "f11" => Some(egui::Key::F11),
                    "k" => Some(egui::Key::K),
                    "m" => Some(egui::Key::M),
                    "o" => Some(egui::Key::O),
                    "p" => Some(egui::Key::P),
                    "s" => Some(egui::Key::S),
                    "c" => Some(egui::Key::C),
                    "a" => Some(egui::Key::A),
                    "l" => Some(egui::Key::L),
                    "t" => Some(egui::Key::T),
                    "comma" => Some(egui::Key::Comma),
                    "period" => Some(egui::Key::Period),
                    "openbracket" | "[" => Some(egui::Key::OpenBracket),
                    "closebracket" | "]" => Some(egui::Key::CloseBracket),
                    "backslash" | "\\" => Some(egui::Key::Backslash),
                    _ => None,
                };
                if let Some(k) = key {
                    self.test_last_key = t;
                    raw_input.events.push(egui::Event::Key {
                        key: k,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers: egui::Modifiers::NONE,
                    });
                    self.test_key_release = Some(k);
                    ctx.request_repaint();
                }
            }
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let now = Instant::now();
        self.pump_mpv();

        let screen = ui.max_rect();
        self.last_screen_w = screen.width();
        self.last_screen_h = screen.height();
        let vp = ctx.input(|i| i.viewport().clone());
        self.fullscreen = vp.fullscreen.unwrap_or(false);
        if let Some(r) = vp.inner_rect {
            if !self.fullscreen && !vp.maximized.unwrap_or(false) && r.width() > 100.0 && r.height() > 100.0 {
                self.cfg.window_size = [r.width(), r.height()];
                self.cfg.window_pos = Some([r.left(), r.top()]);
            }
        }

        let pointer_active = ctx.input(|i| {
            i.pointer.delta().length_sq() > 0.01
                || i.pointer.any_click()
                || i.smooth_scroll_delta.length_sq() > 0.01
                || i.events.iter().any(|e| matches!(e, egui::Event::PointerMoved(_)))
                || !i.keys_down.is_empty()
        });
        if pointer_active {
            self.last_mouse_active = now;
        }
        let idle_for = now.duration_since(self.last_mouse_active).as_secs_f32();
        let is_playing = self.is_playing();
        let any_menu = self.settings_open
            || self.context_menu.is_some()
            || self.track_popup.is_some()
            || self.speed_menu_open;
        let force_show = self.current.is_none()
            || !is_playing
            || idle_for < 2.8
            || self.seek_drag.is_some()
            || any_menu;
        let target_controls = if !self.fullscreen {
            1.0
        } else if force_show {
            1.0
        } else {
            0.0
        };
        self.controls_alpha = ctx.animate_value_with_time(Id::new("controls_alpha"), target_controls, 0.20);

        let target_playlist = if self.playlist_open { 1.0 } else { 0.0 };
        self.playlist_anim = ctx.animate_value_with_time(Id::new("playlist_anim"), target_playlist, 0.16);
        let target_settings = if self.settings_open { 1.0 } else { 0.0 };
        self.settings_anim = ctx.animate_value_with_time(Id::new("settings_anim"), target_settings, 0.14);

        self.handle_shortcuts(&ctx);

        let top_h = if self.fullscreen { 0.0 } else { TOP_H };
        let bottom_h = if self.current.is_some() {
            if self.fullscreen { CTRL_H * self.controls_alpha.clamp(0.0, 1.0) } else { CTRL_H }
        } else {
            0.0
        };
        let max_sidebar = (screen.width() * 0.43).clamp(252.0_f32, 460.0_f32);
        let sidebar_full = self.cfg.playlist_width.clamp(252.0_f32, max_sidebar);
        let playlist_w = if self.playlist_anim > 0.001 { sidebar_full * self.playlist_anim.clamp(0.0, 1.0) } else { 0.0 };
        let stage = Rect::from_min_max(
            pos2(screen.left(), screen.top() + top_h),
            pos2(screen.right() - playlist_w, screen.bottom() - bottom_h),
        );
        self.last_stage_rect = stage;
        let playlist_panel = Rect::from_min_max(
            pos2(screen.right() - playlist_w, screen.top() + top_h),
            pos2(screen.right(), screen.bottom() - bottom_h),
        );

        // 播放列表左边界拖拽手柄：调整侧栏宽度，松手后写入配置
        let mut pl_handle_hover = false;
        self.pl_handle_rect = Rect::NOTHING;
        if self.playlist_open && self.playlist_anim > 0.85 && playlist_w > 100.0 {
            let handle_rect = Rect::from_center_size(
                pos2(playlist_panel.left(), playlist_panel.center().y),
                Vec2::new(10.0, (playlist_panel.height() - 8.0).max(20.0)),
            );
            self.pl_handle_rect = handle_rect;
            let hresp = ui.interact(handle_rect, Id::new("playlist_resize_handle"), Sense::drag());
            if hresp.hovered() || hresp.dragged() {
                ctx.set_cursor_icon(CursorIcon::ResizeHorizontal);
                pl_handle_hover = true;
            }
            let pointer_x = ctx.input(|i| i.pointer.interact_pos().map(|p| p.x));
            if hresp.drag_started() {
                self.pl_resize = Some((self.cfg.playlist_width.clamp(252.0, max_sidebar), pointer_x.unwrap_or(playlist_panel.left())));
            }
            if hresp.dragged() {
                if let (Some((w0, x0)), Some(px)) = (self.pl_resize, pointer_x) {
                    self.cfg.playlist_width = (w0 + (x0 - px)).clamp(252.0_f32, max_sidebar);
                }
            }
            if hresp.drag_stopped() {
                // 松手帧可能没有 dragged()，用最终指针位置补齐最后一段位移
                if let (Some((w0, x0)), Some(px)) = (self.pl_resize, pointer_x) {
                    self.cfg.playlist_width = (w0 + (x0 - px)).clamp(252.0_f32, max_sidebar);
                }
                self.pl_resize = None;
                self.save_config();
            }
        }

        // 滚轮调音量：画面/控制栏可用；播放列表、设置、菜单展开时不平滑抢占
        let wheel_dy: f32 = ctx.input(|i| {
            i.events
                .iter()
                .filter_map(|e| if let egui::Event::MouseWheel { delta, .. } = e { Some(delta.y) } else { None })
                .sum()
        });
        if wheel_dy.abs() > 0.1
            && self.current.is_some()
            && !self.settings_open
            && !self.speed_menu_open
            && self.context_menu.is_none()
            && self.track_popup.is_none()
        {
            let pointer = ctx.input(|i| i.pointer.hover_pos());
            let over_playlist = self.playlist_anim > 0.5 && pointer.map_or(false, |p| playlist_panel.contains(p));
            if !over_playlist && pointer.is_some() {
                let step = if wheel_dy > 0.0 { 5.0 } else { -5.0 };
                let nv = (self.volume + step).clamp(0.0, 100.0);
                self.set_volume(nv, true);
            }
        }

        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect());
        if !dropped.is_empty() {
            self.open_paths(dropped);
        }
        let hovering_files = ctx.input(|i| !i.raw.hovered_files.is_empty());
        // 全屏沉浸播放且控制栏已淡出时隐藏鼠标指针，移动鼠标立即恢复
        let hide_cursor = self.fullscreen && self.controls_alpha < 0.04 && !any_menu && !hovering_files && !pl_handle_hover;
        if hide_cursor != self.cursor_hidden {
            ctx.send_viewport_cmd(ViewportCommand::CursorVisible(!hide_cursor));
            self.cursor_hidden = hide_cursor;
        }
        let time = ctx.input(|i| i.time) as f32;
        let had_menu = self.context_menu.is_some() || self.track_popup.is_some();
        let popup_at_frame_start = self.track_popup;
        let mut defer_menu_draw = false;

        ui.painter().rect_filled(screen, 0, theme::BG0);
        self.draw_stage(ui, stage);

        // 舞台交互：单击播放/暂停，双击全屏，右键菜单
        if self.current.is_some() && stage.width() > 10.0 && stage.height() > 10.0 && !hovering_files {
            let r = ui.interact(stage, Id::new("stage_interact"), Sense::click());
            if !had_menu {
                let (pointer, sec_release, sec_any) = ui.ctx().input(|i| {
                    let rel = i.events.iter().any(|e| matches!(
                        e,
                        egui::Event::PointerButton { button: PointerButton::Secondary, pressed: false, .. }
                    ));
                    let any = i.events.iter().any(|e| matches!(
                        e,
                        egui::Event::PointerButton { button: PointerButton::Secondary, .. }
                    ));
                    (i.pointer.interact_pos(), rel, any)
                });
                if sec_any {
                                    }
                if sec_release {
                    if let Some(pos) = pointer {
                        if stage.contains(pos) {
                            self.open_context_menu(pos, screen);
                            defer_menu_draw = true;
                        }
                    }
                } else if r.double_clicked() {
                    let on = !self.fullscreen;
                    self.set_fullscreen(&ctx, on);
                } else if r.clicked() {
                    self.toggle_play();
                }
            }
        }

        self.draw_topbar(ui, screen);
        self.draw_controls(ui, screen);
        if playlist_w > 0.5 {
            self.draw_playlist(ui, playlist_panel, sidebar_full);
        }
        if pl_handle_hover && playlist_w > 1.0 && self.pl_handle_rect.width() > 0.0 {
            let hr = Rect::from_center_size(
                self.pl_handle_rect.center(),
                Vec2::new(2.0, (self.pl_handle_rect.height() - 24.0).max(20.0)),
            );
            ui.painter().rect_filled(hr, CornerRadius::same(1), alpha(theme::ACCENT, 150));
        }
        ui.allocate_rect(screen, Sense::hover());
        self.draw_osd(&ctx, screen);
        if hovering_files {
            self.draw_drop_overlay(ui, screen);
        }
        self.draw_speed_menu(&ctx, screen);
        if !defer_menu_draw {
            self.draw_context_menu(&ctx, screen);
        }
        let popup_just_opened = match (popup_at_frame_start, self.track_popup) {
            (None, Some(_)) => true,
            (Some(a), Some(b)) => a.page != b.page || a.anchor != b.anchor,
            _ => false,
        };
        if !defer_menu_draw && !popup_just_opened {
            self.draw_track_popup(&ctx, screen);
        }
        self.draw_settings(&ctx, screen);

        // 测试钩子：应用内截图 + 状态输出（仅设置 STARLIGHT_TEST_DIR 时启用）
        if let Some(dir) = self.test_dir.clone() {
            let req = dir.join("shot.request");
            if let Ok(name) = std::fs::read_to_string(&req) {
                let name = name.trim().to_string();
                let _ = std::fs::remove_file(&req);
                if !name.is_empty() {
                    let out_dir = dir.clone();
                    let ack_name = name.clone();
                    ctx.request_screenshot(move |img| {
                        let [w, h] = img.size();
                        let rgba: Vec<u8> = img.pixels().iter().flat_map(|c| c.to_array()).collect();
                        let _ = image::save_buffer(
                            out_dir.join(format!("{name}.png")),
                            &rgba,
                            w as u32,
                            h as u32,
                            image::ExtendedColorType::Rgba8,
                        );
                        let _ = std::fs::write(out_dir.join(format!("{ack_name}.ack")), format!("{w}x{h}"));
                    });
                    ctx.request_repaint();
                }
            }
            self.write_test_state();
        }

        let _ = time;
        let animating = self.controls_alpha > 0.001 && self.controls_alpha < 0.999
            || self.playlist_anim > 0.001 && self.playlist_anim < 0.999
            || self.settings_anim > 0.001 && self.settings_anim < 0.999
            || self.osd.is_some()
            || hovering_files
            || self.speed_menu_open
            || self.context_menu.is_some()
            || self.track_popup.is_some()
            || self.settings_open;
        if self.is_playing() || animating {
            ctx.request_repaint_after(Duration::from_millis(16));
        } else {
            ctx.request_repaint_after(Duration::from_millis(80));
        }
    }

    fn on_exit(&mut self, gl: Option<&glow::Context>) {
        self.remember_current_progress();
        self.save_config();
        if let Some(v) = self.video.as_ref() {
            if let Some(g) = gl {
                if let Ok(mut gv) = v.lock() {
                    gv.free(g);
                }
            }
        }
        if let Some(m) = self.mpv.as_mut() {
            m.shutdown(gl.is_some());
        }
    }
}

// ── helpers ─────────────────────────────────────────────────────────

fn pos2(x: f32, y: f32) -> Pos2 {
    Pos2::new(x, y)
}

fn section_label(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).font(theme::bold(11.8)).color(theme::ACCENT));
    ui.add_space(2.0);
}

fn setting_label_row(ui: &mut Ui, title: &str, desc: &str) {
    ui.vertical(|ui| {
        ui.label(RichText::new(title).font(theme::body(12.8)).color(theme::TEXT_SOFT));
        ui.label(RichText::new(desc).font(theme::body(10.8)).color(theme::MUTED));
    });
    ui.add_space(4.0);
}

fn setting_toggle_row(ui: &mut Ui, title: &str, desc: &str, value: &mut bool) -> Rect {
    let mut sw_rect = Rect::NOTHING;
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.set_width((ui.available_width() - 52.0).max(80.0));
            ui.label(RichText::new(title).font(theme::body(12.8)).color(theme::TEXT_SOFT));
            ui.label(RichText::new(desc).font(theme::body(10.8)).color(theme::MUTED));
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            sw_rect = switch(ui, value).rect;
        });
    });
    sw_rect
}