use libloading::Library;
use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_int, c_void};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

pub const MPV_FORMAT_FLAG: c_int = 3;
pub const MPV_FORMAT_INT64: c_int = 4;
pub const MPV_FORMAT_DOUBLE: c_int = 5;
pub const MPV_FORMAT_NODE: c_int = 6;
pub const MPV_FORMAT_NODE_ARRAY: c_int = 7;
pub const MPV_FORMAT_NODE_MAP: c_int = 8;

#[repr(C)]
union MpvNodeUnion {
    string: *mut c_char,
    flag: c_int,
    int64: i64,
    double_: f64,
    list: *mut MpvNodeList,
}

#[repr(C)]
struct MpvNode {
    u: MpvNodeUnion,
    format: c_int,
}

#[repr(C)]
struct MpvNodeList {
    num: c_int,
    values: *mut MpvNode,
    keys: *mut *mut c_char,
}

#[derive(Clone, Debug)]
pub struct TrackInfo {
    pub id: i64,
    pub kind: String,
    pub title: String,
    pub lang: String,
    pub codec: String,
    pub selected: bool,
    pub external: bool,
    pub external_filename: String,
}

impl TrackInfo {
    pub fn label(&self) -> String {
        let is_sub = self.kind == "sub";
        let mut main = if !self.title.trim().is_empty() {
            self.title.trim().to_string()
        } else if !self.lang.trim().is_empty() {
            self.lang.trim().to_ascii_uppercase()
        } else if !self.external_filename.is_empty() {
            Path::new(&self.external_filename)
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("外部字幕")
                .to_string()
        } else {
            format!("{} #{}", if is_sub { "字幕" } else { "音轨" }, self.id)
        };
        let mut tags: Vec<String> = Vec::new();
        if !self.codec.trim().is_empty() {
            let c = self.codec.trim().to_ascii_uppercase();
            if !main.to_ascii_uppercase().contains(&c) {
                tags.push(c);
            }
        }
        if self.external && is_sub {
            tags.push("外部".to_string());
        }
        if !self.lang.trim().is_empty() {
            let l = self.lang.trim().to_ascii_uppercase();
            if !main.to_ascii_uppercase().contains(&l) {
                tags.push(l);
            }
        }
        if !tags.is_empty() {
            main = format!("{main} · {}", tags.join(" / "));
        }
        main
    }
}

pub const MPV_RENDER_PARAM_API_TYPE: c_int = 1;
pub const MPV_RENDER_PARAM_OPENGL_INIT_PARAMS: c_int = 2;
pub const MPV_RENDER_PARAM_OPENGL_FBO: c_int = 3;
pub const MPV_RENDER_PARAM_FLIP_Y: c_int = 4;

pub const MPV_END_FILE_REASON_EOF: c_int = 0;
pub const MPV_END_FILE_REASON_ERROR: c_int = 4;

pub type RenderFn = unsafe extern "C" fn(*mut c_void, *mut MpvRenderParam) -> c_int;
pub type UpdateFn = unsafe extern "C" fn(*mut c_void) -> u64;
pub type FreeRenderFn = unsafe extern "C" fn(*mut c_void);

#[repr(C)]
pub struct MpvRenderParam {
    pub type_: c_int,
    pub data: *mut c_void,
}

#[repr(C)]
pub struct MpvOpenGlInitParams {
    pub get_proc_address: unsafe extern "C" fn(*mut c_void, *const c_char) -> *mut c_void,
    pub get_proc_address_ctx: *mut c_void,
}

#[repr(C)]
pub struct MpvOpenGlFbo {
    pub fbo: c_int,
    pub w: c_int,
    pub h: c_int,
    pub internal_format: c_int,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct MpvEvent {
    pub event_id: c_int,
    pub error: c_int,
    pub reply_userdata: u64,
    pub data: *mut c_void,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct MpvEventEndFile {
    reason: c_int,
    error: c_int,
    playlist_entry_id: i64,
    playlist_insert_id: i64,
    playlist_insert_num_entries: c_int,
}

#[derive(Clone, Debug)]
pub enum PlayerEvent {
    FileLoaded,
    EndFile { reason: i32, error: i32 },
    PlaybackRestart,
}

struct MpvApi {
    _lib: Library,
    create: unsafe extern "C" fn() -> *mut c_void,
    initialize: unsafe extern "C" fn(*mut c_void) -> c_int,
    terminate_destroy: unsafe extern "C" fn(*mut c_void),
    set_option_string: unsafe extern "C" fn(*mut c_void, *const c_char, *const c_char) -> c_int,
    set_property_string: unsafe extern "C" fn(*mut c_void, *const c_char, *const c_char) -> c_int,
    set_property: unsafe extern "C" fn(*mut c_void, *const c_char, c_int, *mut c_void) -> c_int,
    get_property: unsafe extern "C" fn(*mut c_void, *const c_char, c_int, *mut c_void) -> c_int,
    get_property_string: unsafe extern "C" fn(*mut c_void, *const c_char) -> *mut c_char,
    free: unsafe extern "C" fn(*mut c_void),
    free_node_contents: unsafe extern "C" fn(*mut MpvNode),
    command: unsafe extern "C" fn(*mut c_void, *const *const c_char) -> c_int,
    wait_event: unsafe extern "C" fn(*mut c_void, f64) -> *const MpvEvent,
    error_string: unsafe extern "C" fn(c_int) -> *const c_char,
    render_create: unsafe extern "C" fn(*mut *mut c_void, *mut c_void, *mut MpvRenderParam) -> c_int,
    render_fn: RenderFn,
    update_fn: UpdateFn,
    free_render_fn: FreeRenderFn,
}

unsafe impl Send for MpvApi {}

impl MpvApi {
    unsafe fn load(path: &Path) -> Result<Self, String> {
        let lib = Library::new(path).map_err(|e| format!("加载 libmpv 失败（{}）：{e}", path.display()))?;
        macro_rules! sym {
            ($name:literal, $ty:ty) => {{
                let s: libloading::Symbol<$ty> = lib.get(concat!($name, "\0").as_bytes()).map_err(|e| {
                    format!("libmpv 缺少符号 {}：{e}", $name)
                })?;
                *s
            }};
        }
        let api = MpvApi {
            create: sym!("mpv_create", unsafe extern "C" fn() -> *mut c_void),
            initialize: sym!("mpv_initialize", unsafe extern "C" fn(*mut c_void) -> c_int),
            terminate_destroy: sym!("mpv_terminate_destroy", unsafe extern "C" fn(*mut c_void)),
            set_option_string: sym!(
                "mpv_set_option_string",
                unsafe extern "C" fn(*mut c_void, *const c_char, *const c_char) -> c_int
            ),
            set_property_string: sym!(
                "mpv_set_property_string",
                unsafe extern "C" fn(*mut c_void, *const c_char, *const c_char) -> c_int
            ),
            set_property: sym!(
                "mpv_set_property",
                unsafe extern "C" fn(*mut c_void, *const c_char, c_int, *mut c_void) -> c_int
            ),
            get_property: sym!(
                "mpv_get_property",
                unsafe extern "C" fn(*mut c_void, *const c_char, c_int, *mut c_void) -> c_int
            ),
            get_property_string: sym!(
                "mpv_get_property_string",
                unsafe extern "C" fn(*mut c_void, *const c_char) -> *mut c_char
            ),
            free: sym!("mpv_free", unsafe extern "C" fn(*mut c_void)),
            free_node_contents: sym!(
                "mpv_free_node_contents",
                unsafe extern "C" fn(*mut MpvNode)
            ),
            command: sym!(
                "mpv_command",
                unsafe extern "C" fn(*mut c_void, *const *const c_char) -> c_int
            ),
            wait_event: sym!(
                "mpv_wait_event",
                unsafe extern "C" fn(*mut c_void, f64) -> *const MpvEvent
            ),
            error_string: sym!("mpv_error_string", unsafe extern "C" fn(c_int) -> *const c_char),
            render_create: sym!(
                "mpv_render_context_create",
                unsafe extern "C" fn(*mut *mut c_void, *mut c_void, *mut MpvRenderParam) -> c_int
            ),
            render_fn: sym!(
                "mpv_render_context_render",
                unsafe extern "C" fn(*mut c_void, *mut MpvRenderParam) -> c_int
            ),
            update_fn: sym!(
                "mpv_render_context_update",
                unsafe extern "C" fn(*mut c_void) -> u64
            ),
            free_render_fn: sym!(
                "mpv_render_context_free",
                unsafe extern "C" fn(*mut c_void)
            ),
            _lib: lib,
        };
        Ok(api)
    }
}

pub struct Mpv {
    api: MpvApi,
    handle: *mut c_void,
    render_ctx: Option<*mut c_void>,
    pub api_version: u64,
}

unsafe impl Send for Mpv {}

impl Mpv {
    pub fn new(hwdec: &str) -> Result<Self, String> {
        let dll = find_libmpv().ok_or_else(|| {
            "未找到 libmpv-2.dll。请把它放在程序目录或 resources 目录。".to_string()
        })?;
        let api = unsafe { MpvApi::load(&dll)? };
        let handle = unsafe { (api.create)() };
        if handle.is_null() {
            return Err("mpv_create 失败".to_string());
        }
        let version = unsafe { mpv_client_api_version(&api, handle) };
        let mut me = Self {
            api,
            handle,
            render_ctx: None,
            api_version: version,
        };
        unsafe {
            me.set_option("config", "no");
            me.set_option("vo", "libmpv");
            me.set_option("idle", "yes");
            me.set_option("keep-open", "no");
            me.set_option("force-window", "no");
            me.set_option("terminal", "no");
            me.set_option("osd-level", "0");
            me.set_option("osc", "no");
            me.set_option("input-default-bindings", "no");
            me.set_option("input-vo-keyboard", "no");
            me.set_option("audio-display", "no");
            // 外挂字幕由播放器自己扫描并按同名优先挂载，避免 libmpv 把目录里无关字幕全部拉进来
            me.set_option("sub-auto", "no");
            me.set_option("hr-seek", "yes");
            me.set_option("screenshot-format", "png");
            me.set_option("volume-max", "150");
            me.set_option("screenshot-high-bit-depth", "no");
            me.set_option("hwdec", hwdec);
            me.set_option("msg-level", "all=warn");
            // 暂停状态启动，等用户点开文件再播放
            let rc = (me.api.initialize)(me.handle);
            if rc < 0 {
                let msg = me.err(rc);
                (me.api.terminate_destroy)(me.handle);
                me.handle = std::ptr::null_mut();
                return Err(format!("mpv 初始化失败：{msg}"));
            }
        }
        Ok(me)
    }

    fn err(&self, code: i32) -> String {
        unsafe {
            let p = (self.api.error_string)(code);
            if p.is_null() {
                format!("错误码 {code}")
            } else {
                CStr::from_ptr(p).to_string_lossy().to_string()
            }
        }
    }

    fn cstr(s: &str) -> CString {
        CString::new(s.replace('\0', "")).unwrap_or_else(|_| CString::new("").unwrap())
    }

    unsafe fn set_option(&mut self, name: &str, value: &str) {
        let n = Self::cstr(name);
        let v = Self::cstr(value);
        let rc = (self.api.set_option_string)(self.handle, n.as_ptr(), v.as_ptr());
        if rc < 0 && std::env::var_os("STARLIGHT_DEBUG").is_some() {
            eprintln!("[mpv] option {name}={value} -> {}", self.err(rc));
        }
    }

    /// 创建 OpenGL 渲染上下文；必须在 GL 上下文为 current 时调用。
    pub fn create_render_context(&mut self) -> Result<(), String> {
        if self.render_ctx.is_some() {
            return Ok(());
        }
        let mut init = MpvOpenGlInitParams {
            get_proc_address,
            get_proc_address_ctx: std::ptr::null_mut(),
        };
        let mut params = [
            MpvRenderParam {
                type_: MPV_RENDER_PARAM_API_TYPE,
                data: b"opengl\0".as_ptr() as *mut c_void,
            },
            MpvRenderParam {
                type_: MPV_RENDER_PARAM_OPENGL_INIT_PARAMS,
                data: &mut init as *mut _ as *mut c_void,
            },
            MpvRenderParam {
                type_: 0,
                data: std::ptr::null_mut(),
            },
        ];
        let mut ctx: *mut c_void = std::ptr::null_mut();
        let rc = unsafe { (self.api.render_create)(&mut ctx, self.handle, params.as_mut_ptr()) };
        if rc < 0 || ctx.is_null() {
            return Err(format!("无法创建 OpenGL 渲染上下文：{}", self.err(rc)));
        }
        self.render_ctx = Some(ctx);
        Ok(())
    }

    pub fn render_handles(&self) -> Option<(usize, RenderFn, UpdateFn)> {
        self.render_ctx
            .map(|p| (p as usize, self.api.render_fn, self.api.update_fn))
    }

    pub fn command(&self, args: &[&str]) -> Result<(), String> {
        let cs: Vec<CString> = args.iter().map(|s| Self::cstr(s)).collect();
        let mut ptrs: Vec<*const c_char> = cs.iter().map(|c| c.as_ptr()).collect();
        ptrs.push(std::ptr::null());
        let rc = unsafe { (self.api.command)(self.handle, ptrs.as_ptr()) };
        if rc < 0 {
            Err(self.err(rc))
        } else {
            Ok(())
        }
    }

    pub fn load_file(&self, path: &Path) -> Result<(), String> {
        let p = path.to_string_lossy().to_string();
        self.command(&["loadfile", &p, "replace"])
    }

    pub fn stop(&self) {
        let _ = self.command(&["stop"]);
    }

    pub fn toggle_pause(&self) -> bool {
        let cur = self.get_flag("pause").unwrap_or(false);
        let next = if cur { 0 } else { 1 };
        self.set_flag("pause", next);
        // 返回切换后的状态：true = 正在播放，false = 已暂停
        cur
    }

    pub fn set_paused(&self, paused: bool) {
        self.set_flag("pause", if paused { 1 } else { 0 });
    }

    pub fn set_volume(&self, v: f64) {
        self.set_double("volume", v.clamp(0.0, 150.0));
    }

    pub fn set_mute(&self, muted: bool) {
        self.set_flag("mute", if muted { 1 } else { 0 });
    }

    pub fn set_speed(&self, speed: f64) {
        self.set_double("speed", speed.clamp(0.1, 4.0));
    }

    pub fn seek_absolute(&self, secs: f64) {
        let s = format!("{:.3}", secs.max(0.0));
        let _ = self.command(&["seek", &s, "absolute", "exact"]);
    }

    pub fn seek_relative(&self, delta: f64) {
        let s = format!("{:.3}", delta);
        let _ = self.command(&["seek", &s, "relative"]);
    }

    pub fn cycle_sub(&self) {
        let _ = self.command(&["sub-cycle"]);
    }

    pub fn add_subtitle(&self, path: &str) -> Result<(), String> {
        self.command(&["sub-add", path, "select"])
    }

    pub fn add_subtitle_auto(&self, path: &str) -> Result<(), String> {
        self.command(&["sub-add", path, "auto"])
    }

    pub fn set_property_str(&self, name: &str, value: &str) -> Result<(), String> {
        let n = Self::cstr(name);
        let v = Self::cstr(value);
        let rc = unsafe { (self.api.set_property_string)(self.handle, n.as_ptr(), v.as_ptr()) };
        if rc < 0 { Err(self.err(rc)) } else { Ok(()) }
    }

    pub fn set_audio_track(&self, id: i64) -> Result<(), String> {
        self.set_property_str("aid", &id.to_string())
    }

    pub fn set_subtitle_track(&self, id: Option<i64>) -> Result<(), String> {
        match id {
            Some(v) => self.set_property_str("sid", &v.to_string()),
            None => self.set_property_str("sid", "no"),
        }
    }

    pub fn snapshot(&self, path: &Path) -> Result<(), String> {
        let p = path.to_string_lossy().to_string();
        let _ = std::fs::create_dir_all(path.parent().unwrap_or(Path::new(".")));
        self.command(&["screenshot-to-file", &p, "video"])
    }

    pub fn set_flag(&self, name: &str, value: i32) {
        let n = Self::cstr(name);
        let mut v = value;
        let rc = unsafe {
            (self.api.set_property)(
                self.handle,
                n.as_ptr(),
                MPV_FORMAT_FLAG,
                &mut v as *mut i32 as *mut c_void,
            )
        };
        let _ = rc;
    }

    pub fn set_double(&self, name: &str, value: f64) {
        let n = Self::cstr(name);
        let mut v = value;
        unsafe {
            (self.api.set_property)(
                self.handle,
                n.as_ptr(),
                MPV_FORMAT_DOUBLE,
                &mut v as *mut f64 as *mut c_void,
            );
        }
    }

    pub fn get_double(&self, name: &str) -> Option<f64> {
        let n = Self::cstr(name);
        let mut v: f64 = 0.0;
        let rc = unsafe {
            (self.api.get_property)(
                self.handle,
                n.as_ptr(),
                MPV_FORMAT_DOUBLE,
                &mut v as *mut f64 as *mut c_void,
            )
        };
        if rc >= 0 {
            Some(v)
        } else {
            None
        }
    }

    pub fn get_flag(&self, name: &str) -> Option<bool> {
        let n = Self::cstr(name);
        let mut v: c_int = 0;
        let rc = unsafe {
            (self.api.get_property)(
                self.handle,
                n.as_ptr(),
                MPV_FORMAT_FLAG,
                &mut v as *mut c_int as *mut c_void,
            )
        };
        if rc >= 0 {
            Some(v != 0)
        } else {
            None
        }
    }

    pub fn get_i64(&self, name: &str) -> Option<i64> {
        let n = Self::cstr(name);
        let mut v: i64 = 0;
        let rc = unsafe {
            (self.api.get_property)(
                self.handle,
                n.as_ptr(),
                MPV_FORMAT_INT64,
                &mut v as *mut i64 as *mut c_void,
            )
        };
        if rc >= 0 {
            Some(v)
        } else {
            None
        }
    }

    pub fn get_string(&self, name: &str) -> Option<String> {
        let n = Self::cstr(name);
        let p = unsafe { (self.api.get_property_string)(self.handle, n.as_ptr()) };
        if p.is_null() {
            return None;
        }
        let s = unsafe { CStr::from_ptr(p).to_string_lossy().to_string() };
        unsafe { (self.api.free)(p as *mut c_void) };
        Some(s)
    }

    /// 读取 mpv 的 track-list（MPV_FORMAT_NODE 数组），返回音轨与字幕轨。
    pub fn get_tracks(&self) -> Vec<TrackInfo> {
        if self.handle.is_null() {
            return Vec::new();
        }
        let mut root: MpvNode = unsafe { std::mem::zeroed() };
        let name = Self::cstr("track-list");
        let rc = unsafe {
            (self.api.get_property)(
                self.handle,
                name.as_ptr(),
                MPV_FORMAT_NODE,
                &mut root as *mut MpvNode as *mut c_void,
            )
        };
        if rc < 0 || root.format != MPV_FORMAT_NODE_ARRAY {
            return Vec::new();
        }
        let mut out = Vec::new();
        unsafe {
            let list = &*root.u.list;
            if list.num > 0 && !list.values.is_null() {
                for i in 0..list.num as isize {
                    let item = &*list.values.offset(i);
                    if item.format != MPV_FORMAT_NODE_MAP {
                        continue;
                    }
                    let map = &*item.u.list;
                    let get = |key: &str| -> Option<&MpvNode> {
                        for j in 0..map.num as isize {
                            let kp = *map.keys.offset(j);
                            if kp.is_null() {
                                continue;
                            }
                            if CStr::from_ptr(kp).to_str().ok() == Some(key) {
                                return Some(&*map.values.offset(j));
                            }
                        }
                        None
                    };
                    let kind = node_string(get("type")).unwrap_or_default();
                    if kind != "audio" && kind != "sub" {
                        continue;
                    }
                    let id = node_i64(get("id")).unwrap_or(0);
                    let selected = node_flag(get("selected")).unwrap_or(false);
                    let external = node_flag(get("external")).unwrap_or(false);
                    out.push(TrackInfo {
                        id,
                        kind,
                        title: node_string(get("title")).unwrap_or_default(),
                        lang: node_string(get("lang")).unwrap_or_default(),
                        codec: node_string(get("codec")).unwrap_or_default(),
                        selected,
                        external,
                        external_filename: node_string(get("external-filename")).unwrap_or_default(),
                    });
                }
            }
            (self.api.free_node_contents)(&mut root);
        }
        out
    }

    pub fn poll_events(&self) -> Vec<PlayerEvent> {
        let mut out = Vec::new();
        for _ in 0..64 {
            let ev = unsafe { (self.api.wait_event)(self.handle, 0.0) };
            if ev.is_null() {
                break;
            }
            let ev = unsafe { &*ev };
            match ev.event_id {
                0 => break,
                8 => out.push(PlayerEvent::FileLoaded),
                21 => out.push(PlayerEvent::PlaybackRestart),
                7 => {
                    let e = unsafe { *(ev.data as *const MpvEventEndFile) };
                    out.push(PlayerEvent::EndFile {
                        reason: e.reason,
                        error: e.error,
                    });
                }
                _ => {}
            }
        }
        out
    }

    /// 释放渲染上下文并终止 mpv；若 GL 上下文仍可用则释放渲染资源。
    pub fn shutdown(&mut self, release_render: bool) {
        if let Some(ctx) = self.render_ctx.take() {
            if release_render {
                unsafe { (self.api.free_render_fn)(ctx) };
            }
        }
        if !self.handle.is_null() {
            unsafe { (self.api.terminate_destroy)(self.handle) };
            self.handle = std::ptr::null_mut();
        }
    }
}

impl Drop for Mpv {
    fn drop(&mut self) {
        if !self.handle.is_null() {
            // 正常退出在 on_exit 中已释放；这里仅兜底。
            if let Some(ctx) = self.render_ctx.take() {
                unsafe { (self.api.free_render_fn)(ctx) };
            }
            unsafe { (self.api.terminate_destroy)(self.handle) };
            self.handle = std::ptr::null_mut();
        }
    }
}

unsafe fn node_string(node: Option<&MpvNode>) -> Option<String> {
    let n = node?;
    match n.format {
        1 | 2 => {
            let p = n.u.string;
            if p.is_null() {
                None
            } else {
                Some(CStr::from_ptr(p).to_string_lossy().to_string())
            }
        }
        4 => Some(n.u.int64.to_string()),
        5 => Some(format!("{}", n.u.double_)),
        3 => Some(if n.u.flag != 0 { "yes".to_string() } else { "no".to_string() }),
        _ => None,
    }
}

unsafe fn node_i64(node: Option<&MpvNode>) -> Option<i64> {
    let n = node?;
    match n.format {
        4 => Some(n.u.int64),
        5 => Some(n.u.double_ as i64),
        1 | 2 => {
            let p = n.u.string;
            if p.is_null() { None } else { CStr::from_ptr(p).to_str().ok()?.parse::<i64>().ok() }
        }
        _ => None,
    }
}

unsafe fn node_flag(node: Option<&MpvNode>) -> Option<bool> {
    let n = node?;
    match n.format {
        3 => Some(n.u.flag != 0),
        4 => Some(n.u.int64 != 0),
        _ => None,
    }
}

unsafe fn mpv_client_api_version(api: &MpvApi, _handle: *mut c_void) -> u64 {
    // 不强行要求符号存在；API 版本仅用于展示/诊断
    let _ = api;
    0
}

fn find_libmpv() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("STARLIGHT_MPV_DLL") {
        let p = PathBuf::from(p);
        if p.is_file() {
            return Some(p);
        }
    }
    let mut candidates = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("libmpv-2.dll"));
            candidates.push(dir.join("components").join("libmpv-2.dll"));
            candidates.push(dir.join("runtime").join("libmpv-2.dll"));
            candidates.push(dir.join("resources").join("libmpv-2.dll"));
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join("libmpv-2.dll"));
        candidates.push(cwd.join("components").join("libmpv-2.dll"));
        candidates.push(cwd.join("runtime").join("libmpv-2.dll"));
    }
    candidates.into_iter().find(|p| p.is_file())
}

// ── OpenGL proc address ────────────────────────────────────────────

#[cfg(windows)]
unsafe extern "C" fn get_proc_address(_ctx: *mut c_void, name: *const c_char) -> *mut c_void {
    type WglGetProc = unsafe extern "system" fn(*const c_char) -> *mut c_void;
    type GetProc = unsafe extern "system" fn(*mut c_void, *const c_char) -> *mut c_void;
    type GetModule = unsafe extern "system" fn(*const u16) -> *mut c_void;

    #[link(name = "kernel32")]
    extern "system" {
        fn GetModuleHandleW(name: *const u16) -> *mut c_void;
        fn GetProcAddress(module: *mut c_void, name: *const c_char) -> *mut c_void;
    }

    static WGL: OnceLock<Option<WglGetProc>> = OnceLock::new();
    let wgl = *WGL.get_or_init(|| unsafe {
        let lib = Library::new("opengl32.dll").ok()?;
        let sym: libloading::Symbol<WglGetProc> = lib.get(b"wglGetProcAddress\0").ok()?;
        let f = *sym;
        std::mem::forget(lib);
        Some(f)
    });

    unsafe {
        if let Some(f) = wgl {
            let p = f(name);
            let invalid = p.is_null()
                || p as isize == 1
                || p as isize == 2
                || p as isize == 3
                || p as isize == -1;
            if !invalid {
                return p;
            }
        }
        let module: *mut c_void = GetModuleHandleW(wide("opengl32.dll").as_ptr());
        if module.is_null() {
            return std::ptr::null_mut();
        }
        let _ = GetProcAddress as GetProc;
        let _ = GetModuleHandleW as GetModule;
        GetProcAddress(module, name)
    }
}

#[cfg(windows)]
fn wide(s: &str) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    std::ffi::OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
}

#[cfg(not(windows))]
unsafe extern "C" fn get_proc_address(_ctx: *mut c_void, _name: *const c_char) -> *mut c_void {
    std::ptr::null_mut()
}