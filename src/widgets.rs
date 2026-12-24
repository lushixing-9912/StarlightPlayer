use eframe::egui::{
    self, Align2, Color32, CornerRadius, CursorIcon, FontId, Id, Painter, Pos2, Rect, Response,
    Sense, Stroke, Ui, Vec2,
};

use crate::icons::{draw_icon, Icon};
use crate::theme::{self, alpha, mix};

/// 扁平图标按钮：悬停只做轻微提亮/描边，不发光、不抢画面。
pub fn icon_button(ui: &mut Ui, icon: Icon, size: f32, active: bool, danger: bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    let hovered = resp.hovered();
    let ctx = ui.ctx();
    let h = ctx.animate_value_with_time(resp.id.with("h"), if hovered { 1.0 } else { 0.0 }, 0.10);
    let p_amt = ctx.animate_value_with_time(
        resp.id.with("p"),
        if resp.is_pointer_button_down_on() { 1.0 } else { 0.0 },
        0.05,
    );
    if hovered {
        ctx.set_cursor_icon(CursorIcon::PointingHand);
    }
    let painter = ui.painter();
    let rr = 5;
    if active {
        painter.rect_filled(rect, CornerRadius::same(rr), alpha(theme::ACCENT, 34));
        painter.rect_stroke(
            rect,
            CornerRadius::same(rr),
            Stroke::new(1.0, alpha(theme::ACCENT, 110)),
            egui::StrokeKind::Inside,
        );
    } else if h > 0.01 {
        let bg = if danger {
            alpha(theme::DANGER, (h * 44.0) as u8)
        } else {
            alpha(theme::SURFACE_HI, (h * 210.0) as u8)
        };
        painter.rect_filled(rect, CornerRadius::same(rr), bg);
    }
    let icon_color = if active {
        theme::ACCENT
    } else if danger {
        mix(theme::TEXT_SOFT, theme::DANGER, h)
    } else {
        mix(theme::TEXT_SOFT, theme::TEXT, h)
    };
    let scale = 1.0 - 0.05 * p_amt;
    let irect = theme::center_rect(rect, Vec2::splat(size * 0.46 * scale));
    draw_icon(painter, irect, icon, icon_color, 1.6);
    resp
}

/// 圆形主播放键：低饱和强调色实心圆，克制无光晕。
pub fn play_button(ui: &mut Ui, playing: bool, size: f32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    let hovered = resp.hovered();
    let ctx = ui.ctx();
    let h = ctx.animate_value_with_time(resp.id.with("h"), if hovered { 1.0 } else { 0.0 }, 0.10);
    let p_amt = ctx.animate_value_with_time(
        resp.id.with("p"),
        if resp.is_pointer_button_down_on() { 1.0 } else { 0.0 },
        0.05,
    );
    if hovered {
        ctx.set_cursor_icon(CursorIcon::PointingHand);
    }
    let painter = ui.painter();
    let center = rect.center();
    let r = size * 0.5 * (1.0 - 0.04 * p_amt);
    let base = mix(theme::ACCENT, Color32::from_rgb(146, 174, 212), h * 0.7);
    painter.circle_filled(center, r, base);
    painter.circle_stroke(center, r, Stroke::new(1.0, Color32::from_white_alpha(34)));
    let mut irect = theme::center_rect(rect, Vec2::splat(size * 0.42));
    let ic = if playing { Icon::Pause } else { Icon::Play };
    if !playing {
        irect = irect.translate(Vec2::new(size * 0.025, 0.0));
    }
    draw_icon(painter, irect, ic, Color32::from_rgb(14, 17, 21), 1.9);
    resp
}

pub fn text_button(
    ui: &mut Ui,
    label: &str,
    icon: Option<Icon>,
    primary: bool,
    width: Option<f32>,
    height: f32,
) -> Response {
    let font = theme::body(13.5);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font.clone(), theme::TEXT);
    let tw = galley.size().x;
    let icon_w = if icon.is_some() { 17.0 } else { 0.0 };
    let gap = if icon.is_some() { 7.0 } else { 0.0 };
    let w = width.unwrap_or((tw + icon_w + gap + 34.0).max(84.0));
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, height), Sense::click());
    let ctx = ui.ctx();
    let h = ctx.animate_value_with_time(resp.id.with("h"), if resp.hovered() { 1.0 } else { 0.0 }, 0.10);
    let p_amt = ctx.animate_value_with_time(
        resp.id.with("p"),
        if resp.is_pointer_button_down_on() { 1.0 } else { 0.0 },
        0.05,
    );
    if resp.hovered() {
        ctx.set_cursor_icon(CursorIcon::PointingHand);
    }
    let painter = ui.painter();
    let r = CornerRadius::same((height * 0.22).min(7.0) as u8);
    let draw_rect = rect.shrink2(Vec2::new(0.0, p_amt * 0.8));
    if primary {
        let col = mix(theme::ACCENT, Color32::from_rgb(139, 169, 208), h);
        painter.rect_filled(draw_rect, r, col);
        painter.rect_stroke(
            rect,
            r,
            Stroke::new(1.0, Color32::from_white_alpha(30)),
            egui::StrokeKind::Inside,
        );
    } else {
        let bg = mix(theme::SURFACE_HI, theme::SURFACE_ACTIVE, h);
        painter.rect_filled(draw_rect, r, bg);
        painter.rect_stroke(
            rect,
            r,
            Stroke::new(1.0, mix(theme::BORDER, theme::BORDER_HI, h)),
            egui::StrokeKind::Inside,
        );
    }
    let fg = if primary { Color32::from_rgb(14, 17, 21) } else { mix(theme::TEXT_SOFT, theme::TEXT, h) };
    let total_w = icon_w + gap + tw;
    let start_x = rect.center().x - total_w * 0.5;
    if let Some(ic) = icon {
        let irect = Rect::from_min_size(
            Pos2::new(start_x, rect.center().y - 8.0),
            Vec2::splat(16.0),
        );
        draw_icon(painter, irect, ic, fg, 1.6);
    }
    painter.text(
        Pos2::new(start_x + icon_w + gap, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        font,
        fg,
    );
    resp
}

pub fn volume_slider(ui: &mut Ui, value: &mut f64, width: f32) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 22.0), Sense::click_and_drag());
    let hovered = resp.hovered() || resp.dragged();
    let h = ui
        .ctx()
        .animate_value_with_time(resp.id.with("h"), if hovered { 1.0 } else { 0.0 }, 0.10);
    if resp.hovered() || resp.dragged() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let mut changed = false;
    let knob_r = 4.2 + 0.8 * h;
    let track_h = 3.0 + 0.8 * h;
    let x0 = rect.left() + knob_r;
    let x1 = rect.right() - knob_r;
    if (resp.dragged() || resp.clicked()) && x1 > x0 {
        if let Some(pos) = resp.interact_pointer_pos() {
            let t = ((pos.x - x0) / (x1 - x0)).clamp(0.0, 1.0);
            let nv = (t as f64 * 100.0).round();
            if (nv - *value).abs() > 0.01 {
                *value = nv;
                changed = true;
            }
        }
    }
    let t = (*value / 100.0).clamp(0.0, 1.0) as f32;
    let cy = rect.center().y;
    let track = Rect::from_min_max(
        Pos2::new(x0, cy - track_h * 0.5),
        Pos2::new(x1, cy + track_h * 0.5),
    );
    let painter = ui.painter();
    painter.rect_filled(track, CornerRadius::same(3), alpha(theme::TEXT, 30));
    let fill = Rect::from_min_max(track.min, Pos2::new(x0 + (x1 - x0) * t, track.max.y));
    painter.rect_filled(fill, CornerRadius::same(3), theme::ACCENT);
    let kc = Pos2::new(x0 + (x1 - x0) * t, cy);
    painter.circle_filled(kc, knob_r, Color32::from_rgb(226, 231, 238));
    changed
}

pub fn pill_label(ui: &mut Ui, text: &str, accent: bool) -> Rect {
    let font = theme::body(11.0);
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font.clone(), theme::TEXT);
    let size = Vec2::new(galley.size().x + 16.0, 22.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(
        rect,
        CornerRadius::same(4),
        if accent { alpha(theme::ACCENT, 28) } else { alpha(theme::TEXT, 14) },
    );
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        font,
        if accent { theme::ACCENT } else { theme::TEXT_SOFT },
    );
    rect
}

pub fn ellipsize(painter: &Painter, text: &str, font: &FontId, max_width: f32) -> String {
    if max_width <= 8.0 {
        return String::new();
    }
    let full = painter.layout_no_wrap(text.to_owned(), font.clone(), theme::TEXT);
    if full.size().x <= max_width {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let mut lo = 0usize;
    let mut hi = chars.len();
    while lo < hi {
        let mid = (lo + hi + 1) / 2;
        let s: String = chars[..mid].iter().collect::<String>() + "…";
        let w = painter.layout_no_wrap(s, font.clone(), theme::TEXT).size().x;
        if w <= max_width {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    let mut s: String = chars[..lo].iter().collect();
    s.push('…');
    s
}

pub fn switch(ui: &mut Ui, on: &mut bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(38.0, 22.0), Sense::click());
    let h = ui
        .ctx()
        .animate_value_with_time(resp.id.with("h"), if resp.hovered() { 1.0 } else { 0.0 }, 0.10);
    let t = ui
        .ctx()
        .animate_value_with_time(resp.id.with("t"), if *on { 1.0 } else { 0.0 }, 0.12);
    if resp.clicked() {
        *on = !*on;
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let p = ui.painter();
    let bg = mix(theme::SURFACE_ACTIVE, theme::ACCENT, t);
    p.rect_filled(rect, CornerRadius::same(11), bg);
    p.rect_stroke(
        rect,
        CornerRadius::same(11),
        Stroke::new(1.0, alpha(Color32::WHITE, (14.0 + 26.0 * h) as u8)),
        egui::StrokeKind::Inside,
    );
    let knob_x = rect.left() + 11.0 + (rect.width() - 22.0) * t;
    p.circle_filled(Pos2::new(knob_x, rect.center().y), 7.0, Color32::from_rgb(228, 232, 238));
    resp
}

/// 右键菜单/弹出菜单的标准化行：支持选中对勾、右侧快捷键、子菜单箭头。
pub fn menu_entry(
    ui: &mut Ui,
    label: &str,
    selected: bool,
    shortcut: Option<&str>,
    arrow: bool,
    width: f32,
    height: f32,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    let h = ui
        .ctx()
        .animate_value_with_time(resp.id.with("h"), if resp.hovered() { 1.0 } else { 0.0 }, 0.08);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let painter = ui.painter();
    if h > 0.01 {
        painter.rect_filled(
            rect.shrink2(Vec2::new(3.0, 1.0)),
            CornerRadius::same(4),
            alpha(theme::SURFACE_HI, (h * 235.0) as u8),
        );
    }
    let fg = if selected { theme::TEXT } else { mix(theme::TEXT_SOFT, theme::TEXT, h) };
    let right_reserve = if arrow { 22.0 } else if shortcut.is_some() { 64.0 } else if selected { 22.0 } else { 0.0 };
    let label_max = (width - 24.0 - right_reserve).max(30.0);
    let text = ellipsize(painter, label, &theme::body(12.8), label_max);
    painter.text(
        Pos2::new(rect.left() + 11.0, rect.center().y),
        Align2::LEFT_CENTER,
        text,
        theme::body(12.8),
        fg,
    );
    if arrow {
        draw_icon(
            painter,
            Rect::from_center_size(pos2(rect.right() - 13.0, rect.center().y), Vec2::splat(13.0)),
            Icon::ChevronRight,
            theme::MUTED,
            1.5,
        );
    } else if let Some(sc) = shortcut {
        painter.text(
            Pos2::new(rect.right() - 10.0, rect.center().y),
            Align2::RIGHT_CENTER,
            sc,
            theme::mono(10.5),
            theme::FAINT,
        );
    } else if selected {
        draw_icon(
            painter,
            Rect::from_center_size(pos2(rect.right() - 13.0, rect.center().y), Vec2::splat(13.0)),
            Icon::Check,
            theme::ACCENT,
            1.7,
        );
    }
    resp
}

pub fn menu_row(ui: &mut Ui, label: &str, selected: bool, width: f32, height: f32) -> Response {
    menu_entry(ui, label, selected, None, false, width, height)
}

/// 无窗口标题栏的窗口拖拽区。
pub fn drag_area(ui: &mut Ui, rect: Rect) -> Response {
    let resp = ui.interact(rect, Id::new("window_drag_area"), Sense::click_and_drag());
    if resp.drag_started_by(egui::PointerButton::Primary) {
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
    }
    if resp.double_clicked() {
        let maximized = ui.ctx().input(|i| i.viewport().maximized.unwrap_or(false));
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
    }
    resp
}

fn pos2(x: f32, y: f32) -> Pos2 {
    Pos2::new(x, y)
}