use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub window_size: [f32; 2],
    pub window_pos: Option<[f32; 2]>,
    pub volume: f64,
    pub muted: bool,
    pub always_on_top: bool,
    pub playlist_open: bool,
    pub auto_next: bool,
    pub loop_mode: u8,
    pub save_recent: bool,
    pub recent: Vec<String>,
    pub hwdec: String,
    /// 打开单个媒体时，自动把同目录其他媒体按自然顺序加入待播队列
    pub auto_load_folder: bool,
    /// 记住每个文件的播放进度，再次打开时从上次位置继续
    pub resume_enabled: bool,
    /// 上次播放位置（文件路径 -> 秒）
    pub progress: BTreeMap<String, f64>,
    /// 播放列表侧栏宽度
    pub playlist_width: f32,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            window_size: [1280.0, 780.0],
            window_pos: None,
            volume: 80.0,
            muted: false,
            always_on_top: false,
            playlist_open: false,
            auto_next: true,
            loop_mode: 0,
            save_recent: true,
            recent: Vec::new(),
            hwdec: "auto-safe".into(),
            auto_load_folder: true,
            resume_enabled: true,
            progress: BTreeMap::new(),
            playlist_width: 292.0,
        }
    }
}

pub struct AppPaths {
    pub config_dir: PathBuf,
    pub config_file: PathBuf,
}

impl AppPaths {
    pub fn resolve() -> Self {
        let base = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("LOCALAPPDATA").map(PathBuf::from))
            .unwrap_or_else(|| std::env::temp_dir());
        let dir = base.join("StarlightPlayer");
        let file = dir.join("config.json");
        Self {
            config_dir: dir,
            config_file: file,
        }
    }

    pub fn ensure_dirs(&self) {
        let _ = std::fs::create_dir_all(&self.config_dir);
    }
}

impl AppConfig {
    pub fn load(paths: &AppPaths) -> Self {
        let Ok(text) = std::fs::read_to_string(&paths.config_file) else {
            return Self::default();
        };
        serde_json::from_str(&text).unwrap_or_default()
    }

    pub fn save(&self, paths: &AppPaths) {
        paths.ensure_dirs();
        let Ok(text) = serde_json::to_string_pretty(self) else { return };
        let tmp = paths.config_file.with_extension("json.tmp");
        if std::fs::write(&tmp, text).is_ok() {
            let _ = std::fs::rename(&tmp, &paths.config_file);
        }
    }

    pub fn push_recent(&mut self, path: &str) {
        if !self.save_recent {
            return;
        }
        self.recent.retain(|p| p != path);
        self.recent.insert(0, path.to_string());
        self.recent.truncate(12);
    }

    pub fn progress_of(&self, path: &str) -> Option<f64> {
        if !self.resume_enabled {
            return None;
        }
        self.progress.get(path).copied()
    }

    /// 只在“确实看到了中间位置”时记录；拖到结尾/开头或太短的片不记。
    pub fn remember_progress(&mut self, path: &str, pos: f64, dur: f64) {
        if !self.resume_enabled {
            return;
        }
        if dur > 15.0 && pos > 5.0 && pos < dur - 5.0 && pos.is_finite() {
            self.progress.insert(path.to_string(), pos);
            while self.progress.len() > 80 {
                if let Some(k) = self.progress.keys().next().cloned() {
                    self.progress.remove(&k);
                } else {
                    break;
                }
            }
        } else if dur > 0.0 {
            self.progress.remove(path);
        }
    }

    pub fn forget_progress(&mut self, path: &str) {
        self.progress.remove(path);
    }
}