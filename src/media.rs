use std::cmp::Ordering;
use std::path::{Path, PathBuf};

pub const VIDEO_EXTS: &[&str] = &[
    "mp4", "mkv", "mov", "avi", "wmv", "flv", "webm", "m4v", "ts", "m2ts", "mts",
    "mpg", "mpeg", "rmvb", "rm", "3gp", "3g2", "vob", "ogv", "divx", "f4v",
];
pub const AUDIO_EXTS: &[&str] = &[
    "mp3", "flac", "wav", "aac", "m4a", "ogg", "opus", "wma", "ape", "alac", "aiff",
    "aif", "dsf", "dff", "mka", "ac3", "dts", "amr", "m4b",
];
pub const SUB_EXTS: &[&str] = &["srt", "ass", "ssa", "vtt", "sub", "idx", "sup"];

#[derive(Clone, Debug)]
pub struct MediaItem {
    pub path: PathBuf,
    pub title: String,
    pub ext: String,
    pub is_video: bool,
    pub size: u64,
}

impl MediaItem {
    pub fn from_path(path: PathBuf) -> Self {
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .unwrap_or_default();
        let is_video = VIDEO_EXTS.contains(&ext.as_str());
        let title = path
            .file_stem()
            .and_then(|s| s.to_str())
            .map(|s| s.to_string())
            .unwrap_or_else(|| "未知媒体".to_string());
        let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        Self {
            path,
            title,
            ext,
            is_video,
            size,
        }
    }

    pub fn file_name(&self) -> String {
        self.path
            .file_name()
            .and_then(|s| s.to_str())
            .map(|s| s.to_string())
            .unwrap_or_else(|| self.title.clone())
    }

    pub fn dir_name(&self) -> String {
        self.path
            .parent()
            .and_then(|p| p.file_name())
            .and_then(|s| s.to_str())
            .map(|s| s.to_string())
            .unwrap_or_default()
    }
}

#[derive(Clone, Debug)]
pub struct SubtitleCandidate {
    pub path: PathBuf,
    pub name: String,
    /// 文件名以当前视频主文件名开头（如 movie.chs.srt / movie.eng.ass）
    pub matches_media: bool,
}

#[derive(Clone, Debug, Default)]
pub struct QueueResult {
    pub items: Vec<MediaItem>,
    /// 用户明确点开/拖入的那个文件，用于在同目录队列里定位起始播放项
    pub target: Option<PathBuf>,
}

pub fn is_media_path(path: &Path) -> bool {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();
    VIDEO_EXTS.contains(&ext.as_str()) || AUDIO_EXTS.contains(&ext.as_str())
}

pub fn is_subtitle_path(path: &Path) -> bool {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();
    SUB_EXTS.contains(&ext.as_str())
}

fn ext_of(path: &Path) -> String {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default()
}

/// Windows 资源管理器风格的自然排序：文件名里的数字按数值比较（第2集 排在 第10集 前）。
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    let ac: Vec<char> = a.chars().collect();
    let bc: Vec<char> = b.chars().collect();
    let (mut i, mut j) = (0usize, 0usize);
    while i < ac.len() && j < bc.len() {
        let ca = ac[i];
        let cb = bc[j];
        if ca.is_ascii_digit() && cb.is_ascii_digit() {
            let si = i;
            while i < ac.len() && ac[i].is_ascii_digit() {
                i += 1;
            }
            let sj = j;
            while j < bc.len() && bc[j].is_ascii_digit() {
                j += 1;
            }
            let da: String = ac[si..i].iter().collect();
            let db: String = bc[sj..j].iter().collect();
            let na = da.trim_start_matches('0');
            let nb = db.trim_start_matches('0');
            let ord = na.len().cmp(&nb.len()).then_with(|| na.cmp(nb));
            if ord != Ordering::Equal {
                return ord;
            }
            // 数值相同（例如 01 与 1）按原始长度/字符做稳定区分
            let ord2 = da.len().cmp(&db.len()).then_with(|| da.cmp(&db));
            if ord2 != Ordering::Equal {
                return ord2;
            }
            continue;
        }
        let la = ca.to_ascii_lowercase();
        let lb = cb.to_ascii_lowercase();
        if la != lb {
            return la.cmp(&lb);
        }
        i += 1;
        j += 1;
    }
    ac.len().cmp(&bc.len())
}

fn sort_entries(entries: &mut [PathBuf]) {
    entries.sort_by(|a, b| {
        let an = a.file_name().and_then(|s| s.to_str()).unwrap_or("");
        let bn = b.file_name().and_then(|s| s.to_str()).unwrap_or("");
        natural_cmp(an, bn)
    });
}

pub fn collect_media(paths: &[PathBuf]) -> Vec<MediaItem> {
    let mut out = Vec::new();
    for p in paths {
        if p.is_dir() {
            collect_dir(p, &mut out, 0);
        } else if p.is_file() && is_media_path(p) {
            out.push(MediaItem::from_path(p.clone()));
        }
    }
    out
}

/// 打开/拖入媒体时生成播放队列：
/// - 目录：递归收集，自然排序；
/// - 单个文件：若 include_siblings，把同目录下其余媒体一并按自然顺序排好；
/// - 多个文件/目录混合：按所在目录分组去重；target 指向第一个明确点开的媒体文件。
pub fn collect_queue(paths: &[PathBuf], include_siblings: bool) -> QueueResult {
    let mut result = QueueResult::default();
    for p in paths {
        if p.is_dir() {
            let start_len = result.items.len();
            let mut dir_items = Vec::new();
            collect_dir(p, &mut dir_items, 0);
            if result.target.is_none() {
                if let Some(first) = dir_items.first() {
                    result.target = Some(first.path.clone());
                }
            }
            let _ = start_len;
            merge_dedup(&mut result.items, dir_items);
        } else if p.is_file() && is_media_path(p) {
            if result.target.is_none() {
                result.target = Some(p.clone());
            }
            if include_siblings {
                if let Some(dir) = p.parent() {
                    let mut siblings = collect_flat(dir);
                    if siblings.is_empty() {
                        siblings.push(MediaItem::from_path(p.clone()));
                    }
                    merge_dedup(&mut result.items, siblings);
                } else {
                    merge_dedup(&mut result.items, vec![MediaItem::from_path(p.clone())]);
                }
            } else {
                merge_dedup(&mut result.items, vec![MediaItem::from_path(p.clone())]);
            }
        }
    }
    if result.target.is_none() {
        result.target = result.items.first().map(|m| m.path.clone());
    }
    result
}

fn merge_dedup(base: &mut Vec<MediaItem>, incoming: Vec<MediaItem>) {
    for item in incoming {
        if !base.iter().any(|x| same_path(&x.path, &item.path)) {
            base.push(item);
        }
    }
}

pub fn same_path(a: &Path, b: &Path) -> bool {
    if a == b {
        return true;
    }
    a.to_string_lossy().eq_ignore_ascii_case(&b.to_string_lossy())
}

fn collect_flat(dir: &Path) -> Vec<MediaItem> {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut entries: Vec<PathBuf> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file() && is_media_path(p))
        .collect();
    sort_entries(&mut entries);
    entries.into_iter().map(MediaItem::from_path).collect()
}

fn collect_dir(dir: &Path, out: &mut Vec<MediaItem>, depth: usize) {
    if depth > 6 {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
    sort_entries(&mut entries);
    for path in entries {
        if path.is_dir() {
            collect_dir(&path, out, depth + 1);
        } else if is_media_path(&path) {
            out.push(MediaItem::from_path(path));
        }
    }
}

/// 扫描视频同目录下的字幕文件（返回全部候选；matches_media 标记与视频同名的那些）。
pub fn sibling_subtitles(media_path: &Path) -> Vec<SubtitleCandidate> {
    let Some(dir) = media_path.parent() else {
        return Vec::new();
    };
    let media_stem = media_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_lowercase();
    let Ok(rd) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file() && is_subtitle_path(p))
        .collect();
    sort_entries(&mut files);
    files
        .into_iter()
        .map(|p| {
            let name = p
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("字幕")
                .to_string();
            let stem = p
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_lowercase();
            let matches_media = !media_stem.is_empty() && stem.starts_with(&media_stem);
            SubtitleCandidate {
                path: p,
                name,
                matches_media,
            }
        })
        .collect()
}

pub fn format_time(secs: f64) -> String {
    if !secs.is_finite() || secs < 0.0 {
        return "--:--".to_string();
    }
    let total = secs.round() as u64;
    let h = total / 3600;
    let m = (total % 3600) / 60;
    let s = total % 60;
    if h > 0 {
        format!("{h:02}:{m:02}:{s:02}")
    } else {
        format!("{m:02}:{s:02}")
    }
}

pub fn format_size(bytes: u64) -> String {
    if bytes >= 1024 * 1024 * 1024 {
        format!("{:.2} GB", bytes as f64 / 1024.0 / 1024.0 / 1024.0)
    } else if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / 1024.0 / 1024.0)
    } else if bytes >= 1024 {
        format!("{:.0} KB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} B")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn natural_sort_orders_episodes() {
        let mut names = vec!["第10集.mp4", "第2集.mp4", "第1集.mp4", "第11集.mp4"];
        names.sort_by(|a, b| natural_cmp(a, b));
        assert_eq!(names, vec!["第1集.mp4", "第2集.mp4", "第10集.mp4", "第11集.mp4"]);
        assert_eq!(natural_cmp("ep2.mkv", "ep10.mkv"), Ordering::Less);
        assert_ne!(natural_cmp("A02.mp4", "a2.mp4"), Ordering::Equal);
    }

    #[test]
    fn queue_collects_siblings_and_target() {
        let dir = std::env::temp_dir().join(format!("starlight_media_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for name in ["第10集.mp4", "第2集.mp4", "第1集.mp4", "note.txt", "sub.srt"] {
            std::fs::write(dir.join(name), b"x").unwrap();
        }
        let target = dir.join("第2集.mp4");
        let q = collect_queue(&[target.clone()], true);
        let titles: Vec<&str> = q.items.iter().map(|m| m.title.as_str()).collect();
        assert_eq!(titles, vec!["第1集", "第2集", "第10集"]);
        assert_eq!(q.target.as_deref(), Some(target.as_path()));
        let q2 = collect_queue(&[target.clone()], false);
        assert_eq!(q2.items.len(), 1);
        let subs = sibling_subtitles(&target);
        assert_eq!(subs.len(), 1);
        assert!(!subs[0].matches_media);
        std::fs::write(dir.join("第2集.chs.srt"), b"x").unwrap();
        let subs2 = sibling_subtitles(&target);
        assert!(subs2.iter().any(|s| s.name == "第2集.chs.srt" && s.matches_media));
        let _ = std::fs::remove_dir_all(&dir);
    }
}