use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Pos2, Rect, Shadow,
    Stroke, Style, TextStyle, Vec2,
};
use std::sync::Arc;

/// 基础圆角：播放器工具向，克制利落
pub const R_WIN: u8 = 10;
pub const R_CARD: u8 = 8;
pub const R_CTRL: u8 = 6;

// 中性深灰底：低对比、不抢视频画面
pub const BG0: Color32 = Color32::from_rgb(14, 16, 19);
pub const BG1: Color32 = Color32::from_rgb(19, 22, 27);
pub const SURFACE: Color32 = Color32::from_rgb(24, 28, 34);
pub const SURFACE_HI: Color32 = Color32::from_rgb(32, 37, 45);
pub const SURFACE_ACTIVE: Color32 = Color32::from_rgb(42, 48, 58);
pub const BORDER: Color32 = Color32::from_rgb(42, 48, 56);
pub const BORDER_HI: Color32 = Color32::from_rgb(60, 70, 83);

pub const TEXT: Color32 = Color32::from_rgb(232, 235, 240);
pub const TEXT_SOFT: Color32 = Color32::from_rgb(188, 196, 207);
pub const MUTED: Color32 = Color32::from_rgb(138, 147, 160);
pub const FAINT: Color32 = Color32::from_rgb(94, 103, 116);

/// 低饱和蓝灰作为唯一强调色；暮紫/暖金只保留为不显眼的辅助色
pub const ACCENT: Color32 = Color32::from_rgb(111, 148, 197);
pub const ACCENT_2: Color32 = Color32::from_rgb(126, 147, 177);
pub const GOLD: Color32 = Color32::from_rgb(188, 163, 122);
pub const DANGER: Color32 = Color32::from_rgb(208, 108, 108);
pub const SUCCESS: Color32 = Color32::from_rgb(108, 167, 138);

pub fn alpha(c: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_unmultiplied(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()), l(a.a(), b.a()))
}

pub fn accent_gradient(t: f32) -> Color32 {
    mix(ACCENT, ACCENT_2, t)
}

pub fn install_fonts(ctx: &egui::Context) {
    let win = "C:\\Windows\\Fonts\\";
    let read = |paths: &[&str]| -> Option<FontData> {
        for p in paths {
            if let Ok(bytes) = std::fs::read(p) {
                return Some(FontData::from_blob(Arc::new(bytes), 0));
            }
        }
        None
    };
    let reg = read(&[
        &format!("{win}msyh.ttc"),
        &format!("{win}msyh.ttf"),
        &format!("{win}simhei.ttf"),
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/truetype/droid/DroidSansFallbackFull.ttf",
    ]);
    let bold = read(&[
        &format!("{win}msyhbd.ttc"),
        &format!("{win}msyhbd.ttf"),
        &format!("{win}msyh.ttc"),
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Bold.ttc",
    ]);
    let mono = read(&[
        &format!("{win}consola.ttf"),
        "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
    ]);

    let mut fonts = FontDefinitions::default();
    if let Some(fd) = reg {
        fonts.font_data.insert("cjk".into(), Arc::new(fd));
    }
    if let Some(fd) = bold {
        fonts.font_data.insert("cjk_bold".into(), Arc::new(fd));
    }
    if let Some(fd) = mono {
        fonts.font_data.insert("mono_ui".into(), Arc::new(fd));
    }
    let has_cjk = fonts.font_data.contains_key("cjk");
    let has_bold = fonts.font_data.contains_key("cjk_bold");
    let has_mono = fonts.font_data.contains_key("mono_ui");
    if has_cjk {
        fonts.families.entry(FontFamily::Proportional).or_default().insert(0, "cjk".into());
    }
    if has_bold {
        fonts.families.entry(FontFamily::Name("bold".into())).or_default().push("cjk_bold".into());
        if has_cjk {
            fonts.families.entry(FontFamily::Name("bold".into())).or_default().push("cjk".into());
        }
    }
    if has_mono {
        fonts.families.entry(FontFamily::Monospace).or_default().insert(0, "mono_ui".into());
    }
    if has_cjk {
        fonts.families.entry(FontFamily::Monospace).or_default().push("cjk".into());
    }
    ctx.set_fonts(fonts);
}

pub fn setup(ctx: &egui::Context) {
    install_fonts(ctx);
    let mut style = Style::default();
    style.text_styles = [
        (TextStyle::Small, FontId::proportional(11.5)),
        (TextStyle::Body, FontId::proportional(14.0)),
        (TextStyle::Button, FontId::proportional(14.0)),
        (TextStyle::Heading, FontId::proportional(22.0)),
        (TextStyle::Monospace, FontId::monospace(13.0)),
    ]
    .into();
    let mut v = egui::Visuals::dark();
    v.override_text_color = Some(TEXT);
    v.panel_fill = BG0;
    v.window_fill = SURFACE;
    v.window_stroke = Stroke::new(1.0, BORDER);
    v.window_corner_radius = CornerRadius::same(R_CARD);
    v.window_shadow = Shadow {
        offset: [0, 8],
        blur: 24,
        spread: 0,
        color: Color32::from_black_alpha(120),
    };
    v.popup_shadow = Shadow {
        offset: [0, 6],
        blur: 18,
        spread: 0,
        color: Color32::from_black_alpha(110),
    };
    v.menu_corner_radius = CornerRadius::same(R_CTRL);
    v.extreme_bg_color = BG0;
    v.faint_bg_color = SURFACE;
    v.hyperlink_color = ACCENT;
    v.selection.bg_fill = alpha(ACCENT, 56);
    v.selection.stroke = Stroke::new(1.0, ACCENT);
    v.widgets.noninteractive.bg_fill = SURFACE;
    v.widgets.noninteractive.weak_bg_fill = SURFACE;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT_SOFT);
    v.widgets.inactive.bg_fill = SURFACE_HI;
    v.widgets.inactive.weak_bg_fill = SURFACE_HI;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, BORDER);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT);
    v.widgets.hovered.bg_fill = SURFACE_ACTIVE;
    v.widgets.hovered.weak_bg_fill = SURFACE_ACTIVE;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, BORDER_HI);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0, TEXT);
    v.widgets.active.bg_fill = alpha(ACCENT, 60);
    v.widgets.active.weak_bg_fill = alpha(ACCENT, 50);
    v.widgets.active.bg_stroke = Stroke::new(1.0, ACCENT);
    v.widgets.active.fg_stroke = Stroke::new(1.0, TEXT);
    v.widgets.open.bg_fill = SURFACE_ACTIVE;
    v.widgets.open.weak_bg_fill = SURFACE_ACTIVE;
    v.widgets.open.bg_stroke = Stroke::new(1.0, ACCENT);
    v.widgets.open.fg_stroke = Stroke::new(1.0, TEXT);
    style.visuals = v;
    ctx.all_styles_mut(|s| { *s = style.clone(); });
}

pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

pub fn body(size: f32) -> FontId {
    FontId::proportional(size)
}

pub fn mono(size: f32) -> FontId {
    FontId::monospace(size)
}

/// 用三角扇画径向渐变光晕（中心不透明 → 边缘全透明）。
pub fn radial_glow(painter: &egui::Painter, center: Pos2, radius: f32, inner: Color32, outer: Color32) {
    if radius <= 0.5 {
        return;
    }
    let mut mesh = egui::epaint::Mesh::default();
    let segs = 48;
    let center_idx = mesh.vertices.len() as u32;
    mesh.vertices.push(egui::epaint::Vertex {
        pos: center,
        uv: egui::epaint::WHITE_UV,
        color: inner,
    });
    for i in 0..=segs {
        let a = std::f32::consts::TAU * i as f32 / segs as f32;
        mesh.vertices.push(egui::epaint::Vertex {
            pos: center + Vec2::new(a.cos(), a.sin()) * radius,
            uv: egui::epaint::WHITE_UV,
            color: outer,
        });
    }
    for i in 0..segs {
        mesh.indices.extend([center_idx, center_idx + 1 + i, center_idx + 2 + i]);
    }
    painter.add(egui::Shape::mesh(mesh));
}

/// 横向渐变标签/按钮底。
pub fn gradient_rect(
    painter: &egui::Painter,
    rect: Rect,
    radius: CornerRadius,
    left: Color32,
    right: Color32,
) {
    let mut mesh = egui::epaint::Mesh::default();
    let i = mesh.vertices.len() as u32;
    let uv = egui::epaint::WHITE_UV;
    // 圆角用两层叠合太复杂，这里直接提供中间高光；外层配合 rect_filled 使用
    mesh.vertices.push(egui::epaint::Vertex { pos: rect.left_top(), uv, color: left });
    mesh.vertices.push(egui::epaint::Vertex { pos: rect.right_top(), uv, color: right });
    mesh.vertices.push(egui::epaint::Vertex { pos: rect.right_bottom(), uv, color: right });
    mesh.vertices.push(egui::epaint::Vertex { pos: rect.left_bottom(), uv, color: left });
    mesh.indices.extend([i, i + 1, i + 2, i, i + 2, i + 3]);
    painter.add(egui::Shape::mesh(mesh));
    // 细描边
    painter.rect_stroke(
        rect,
        radius,
        Stroke::new(1.0, Color32::from_white_alpha(18)),
        egui::StrokeKind::Inside,
    );
}

pub fn shadow_card(painter: &egui::Painter, rect: Rect, radius: CornerRadius, fill: Color32) {
    let shadow = Shadow {
        offset: [0, 10],
        blur: 28,
        spread: 0,
        color: Color32::from_black_alpha(110),
    };
    let r = rect.expand(1.0);
    painter.add(shadow.as_shape(r, radius));
    painter.rect_filled(rect, radius, fill);
    painter.rect_stroke(rect, radius, Stroke::new(1.0, BORDER), egui::StrokeKind::Inside);
}

pub fn center_rect(rect: Rect, size: Vec2) -> Rect {
    Rect::from_center_size(rect.center(), size)
}