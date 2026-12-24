use eframe::egui::{Color32, Mesh, Painter, Pos2, Rect, Shape, Stroke, Vec2};
use std::f32::consts::TAU;

use crate::theme::alpha;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Play,
    Pause,
    Prev,
    Next,
    VolumeHigh,
    VolumeLow,
    VolumeMute,
    Fullscreen,
    ExitFullscreen,
    Settings,
    Playlist,
    Pin,
    Min,
    Max,
    Restore,
    Close,
    Folder,
    Plus,
    Trash,
    LoopAll,
    LoopOne,
    LoopOff,
    Snapshot,
    Subtitles,
    Check,
    ChevronDown,
    Search,
    Music,
    Video,
    Sparkle,
    More,
    Shuffle,
    Audio,
    ChevronRight,
}

fn pt(rect: Rect, x: f32, y: f32) -> Pos2 {
    rect.min + Vec2::new(rect.width() * x, rect.height() * y)
}

fn poly(painter: &Painter, rect: Rect, pts: &[(f32, f32)], color: Color32) {
    let v: Vec<Pos2> = pts.iter().map(|&(x, y)| pt(rect, x, y)).collect();
    painter.add(Shape::convex_polygon(v, color, Stroke::NONE));
}

fn line(painter: &Painter, rect: Rect, a: (f32, f32), b: (f32, f32), color: Color32, w: f32) {
    painter.line_segment([pt(rect, a.0, a.1), pt(rect, b.0, b.1)], Stroke::new(w, color));
}

fn polyline(painter: &Painter, pts: &[Pos2], color: Color32, w: f32) {
    painter.add(Shape::line(pts.to_vec(), Stroke::new(w, color)));
}

fn arc(center: Pos2, radius: f32, start_deg: f32, end_deg: f32, n: usize) -> Vec<Pos2> {
    (0..=n)
        .map(|i| {
            let a = (start_deg + (end_deg - start_deg) * i as f32 / n as f32).to_radians();
            center + Vec2::new(a.cos(), a.sin()) * radius
        })
        .collect()
}

fn rounded_path(rect: Rect, x0: f32, y0: f32, x1: f32, y1: f32, r: f32) -> Vec<Pos2> {
    // 归一化坐标的圆角矩形路径
    let rx = (x1 - x0) * rect.width();
    let ry = (y1 - y0) * rect.height();
    let r = r.min(rx * 0.5).min(ry * 0.5);
    let l = rect.min.x + x0 * rect.width();
    let t = rect.min.y + y0 * rect.height();
    let rr = rect.min.x + x1 * rect.width();
    let b = rect.min.y + y1 * rect.height();
    let mut pts = Vec::new();
    let corners = [
        (rr - r, t + r, -90.0f32, 0.0f32),
        (rr - r, b - r, 0.0, 90.0),
        (l + r, b - r, 90.0, 180.0),
        (l + r, t + r, 180.0, 270.0),
    ];
    for (cx, cy, s, e) in corners {
        pts.extend(arc(Pos2::new(cx, cy), r, s, e, 5));
    }
    pts.push(pts[0]);
    pts
}

pub fn draw_icon(painter: &Painter, rect: Rect, icon: Icon, color: Color32, w: f32) {
    let w = w.max(1.0);
    match icon {
        Icon::Play => poly(painter, rect, &[(0.34, 0.16), (0.84, 0.5), (0.34, 0.84)], color),
        Icon::Pause => {
            let r = (rect.width().min(rect.height()) * 0.055).clamp(1.0, 3.0);
            for (x0, x1) in [(0.28, 0.43), (0.57, 0.72)] {
                let r0 = Rect::from_min_max(pt(rect, x0, 0.2), pt(rect, x1, 0.8));
                painter.rect_filled(r0, r, color);
            }
        }
        Icon::Prev => {
            let r = (rect.width() * 0.04).clamp(1.0, 2.5);
            painter.rect_filled(Rect::from_min_max(pt(rect, 0.2, 0.22), pt(rect, 0.28, 0.78)), r, color);
            poly(painter, rect, &[(0.8, 0.2), (0.8, 0.8), (0.32, 0.5)], color);
        }
        Icon::Next => {
            let r = (rect.width() * 0.04).clamp(1.0, 2.5);
            painter.rect_filled(Rect::from_min_max(pt(rect, 0.72, 0.22), pt(rect, 0.8, 0.78)), r, color);
            poly(painter, rect, &[(0.2, 0.2), (0.2, 0.8), (0.68, 0.5)], color);
        }
        Icon::VolumeHigh | Icon::VolumeLow | Icon::VolumeMute => {
            poly(
                painter,
                rect,
                &[(0.12, 0.4), (0.28, 0.4), (0.5, 0.2), (0.5, 0.8), (0.28, 0.6), (0.12, 0.6)],
                color,
            );
            match icon {
                Icon::VolumeMute => {
                    line(painter, rect, (0.64, 0.38), (0.86, 0.62), color, w);
                    line(painter, rect, (0.86, 0.38), (0.64, 0.62), color, w);
                }
                Icon::VolumeLow => {
                    let c = pt(rect, 0.48, 0.5);
                    polyline(painter, &arc(c, rect.width() * 0.2, -45.0, 45.0, 8), color, w);
                }
                _ => {
                    let c = pt(rect, 0.48, 0.5);
                    polyline(painter, &arc(c, rect.width() * 0.21, -48.0, 48.0, 8), color, w);
                    polyline(painter, &arc(c, rect.width() * 0.4, -48.0, 48.0, 10), color, w);
                }
            }
        }
        Icon::Fullscreen => {
            let l = 0.24;
            for (cx, cy, sx, sy) in [(0.18, 0.18, 1.0, 1.0), (0.82, 0.18, -1.0, 1.0), (0.18, 0.82, 1.0, -1.0), (0.82, 0.82, -1.0, -1.0)] {
                polyline(
                    painter,
                    &[pt(rect, cx + sx * l, cy), pt(rect, cx, cy), pt(rect, cx, cy + sy * l)],
                    color,
                    w,
                );
            }
        }
        Icon::ExitFullscreen => {
            let l = 0.2;
            for (cx, cy, sx, sy) in [(0.18, 0.18, 1.0, 1.0), (0.82, 0.18, -1.0, 1.0), (0.18, 0.82, 1.0, -1.0), (0.82, 0.82, -1.0, -1.0)] {
                polyline(
                    painter,
                    &[pt(rect, cx, cy + sy * l), pt(rect, cx, cy), pt(rect, cx + sx * l, cy)],
                    color,
                    w,
                );
            }
            // 指向中心的箭头
            for (sx, sy) in [(1.0, 1.0), (-1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)] {
                let bx = if sx > 0.0 { 0.42 } else { 0.58 };
                let by = if sy > 0.0 { 0.42 } else { 0.58 };
                let dx = sx * 0.08;
                let dy = sy * 0.08;
                polyline(
                    painter,
                    &[pt(rect, bx + dx, by), pt(rect, bx, by), pt(rect, bx, by + dy)],
                    color,
                    w,
                );
            }
        }
        Icon::Settings => {
            let c = pt(rect, 0.5, 0.5);
            let r = rect.width().min(rect.height());
            for i in 0..8 {
                let a = TAU * i as f32 / 8.0;
                let d = Vec2::new(a.cos(), a.sin());
                painter.line_segment([c + d * r * 0.3, c + d * r * 0.42], Stroke::new(w, color));
            }
            painter.circle_stroke(c, r * 0.28, Stroke::new(w, color));
            painter.circle_stroke(c, r * 0.09, Stroke::new(w, color));
        }
        Icon::Playlist => {
            let r = (rect.width() * 0.035).clamp(1.0, 2.0);
            for y in [0.27, 0.5, 0.73] {
                painter.circle_filled(pt(rect, 0.2, y), r, color);
                line(painter, rect, (0.36, y), (0.84, y), color, w);
            }
        }
        Icon::Pin => {
            let r = rect.width() * 0.12;
            painter.rect_stroke(
                Rect::from_min_max(pt(rect, 0.18, 0.3), pt(rect, 0.82, 0.84)),
                r,
                Stroke::new(w, color),
                eframe::egui::StrokeKind::Inside,
            );
            line(painter, rect, (0.5, 0.72), (0.5, 0.4), color, w);
            polyline(painter, &[pt(rect, 0.37, 0.52), pt(rect, 0.5, 0.39), pt(rect, 0.63, 0.52)], color, w);
        }
        Icon::Min => line(painter, rect, (0.22, 0.52), (0.78, 0.52), color, w),
        Icon::Max => {
            painter.rect_stroke(
                Rect::from_min_max(pt(rect, 0.23, 0.23), pt(rect, 0.77, 0.77)),
                rect.width() * 0.06,
                Stroke::new(w, color),
                eframe::egui::StrokeKind::Inside,
            );
        }
        Icon::Restore => {
            painter.rect_stroke(
                Rect::from_min_max(pt(rect, 0.18, 0.32), pt(rect, 0.68, 0.82)),
                rect.width() * 0.05,
                Stroke::new(w, color),
                eframe::egui::StrokeKind::Inside,
            );
            painter.rect_stroke(
                Rect::from_min_max(pt(rect, 0.32, 0.18), pt(rect, 0.82, 0.68)),
                rect.width() * 0.05,
                Stroke::new(w, color),
                eframe::egui::StrokeKind::Inside,
            );
        }
        Icon::Close => {
            line(painter, rect, (0.24, 0.24), (0.76, 0.76), color, w);
            line(painter, rect, (0.76, 0.24), (0.24, 0.76), color, w);
        }
        Icon::Folder => {
            let fill = alpha(color, 34);
            poly(
                painter,
                rect,
                &[
                    (0.12, 0.32),
                    (0.38, 0.32),
                    (0.47, 0.42),
                    (0.88, 0.42),
                    (0.88, 0.8),
                    (0.12, 0.8),
                ],
                fill,
            );
            let pts = [
                pt(rect, 0.12, 0.32),
                pt(rect, 0.38, 0.32),
                pt(rect, 0.47, 0.42),
                pt(rect, 0.88, 0.42),
                pt(rect, 0.88, 0.8),
                pt(rect, 0.12, 0.8),
                pt(rect, 0.12, 0.32),
            ];
            polyline(painter, &pts, color, w);
        }
        Icon::Plus => {
            line(painter, rect, (0.5, 0.22), (0.5, 0.78), color, w);
            line(painter, rect, (0.22, 0.5), (0.78, 0.5), color, w);
        }
        Icon::Trash => {
            line(painter, rect, (0.2, 0.3), (0.8, 0.3), color, w);
            polyline(painter, &[pt(rect, 0.38, 0.3), pt(rect, 0.42, 0.2), pt(rect, 0.58, 0.2), pt(rect, 0.62, 0.3)], color, w);
            polyline(
                painter,
                &[pt(rect, 0.27, 0.32), pt(rect, 0.32, 0.82), pt(rect, 0.68, 0.82), pt(rect, 0.73, 0.32)],
                color,
                w,
            );
            line(painter, rect, (0.43, 0.43), (0.45, 0.7), color, w * 0.8);
            line(painter, rect, (0.57, 0.43), (0.55, 0.7), color, w * 0.8);
        }
        Icon::LoopAll | Icon::LoopOne | Icon::LoopOff => {
            let pts = rounded_path(rect, 0.2, 0.28, 0.8, 0.72, rect.width() * 0.16);
            polyline(painter, &pts, color, w);
            // 右侧箭头
            polyline(painter, &[pt(rect, 0.68, 0.2), pt(rect, 0.83, 0.32), pt(rect, 0.68, 0.44)], color, w);
            if icon == Icon::LoopOne {
                line(painter, rect, (0.52, 0.4), (0.52, 0.6), color, w);
                line(painter, rect, (0.44, 0.45), (0.52, 0.4), color, w);
            }
            if icon == Icon::LoopOff {
                line(painter, rect, (0.16, 0.16), (0.84, 0.84), color, w);
            }
        }
        Icon::Snapshot => {
            painter.rect_stroke(
                Rect::from_min_max(pt(rect, 0.14, 0.32), pt(rect, 0.86, 0.8)),
                rect.width() * 0.12,
                Stroke::new(w, color),
                eframe::egui::StrokeKind::Inside,
            );
            polyline(painter, &[pt(rect, 0.36, 0.32), pt(rect, 0.42, 0.22), pt(rect, 0.58, 0.22), pt(rect, 0.64, 0.32)], color, w);
            painter.circle_stroke(pt(rect, 0.5, 0.56), rect.width() * 0.15, Stroke::new(w, color));
        }
        Icon::Subtitles => {
            painter.rect_stroke(
                Rect::from_min_max(pt(rect, 0.12, 0.22), pt(rect, 0.88, 0.78)),
                rect.width() * 0.12,
                Stroke::new(w, color),
                eframe::egui::StrokeKind::Inside,
            );
            line(painter, rect, (0.28, 0.56), (0.52, 0.56), color, w);
            line(painter, rect, (0.58, 0.56), (0.72, 0.56), color, w);
            line(painter, rect, (0.32, 0.68), (0.64, 0.68), color, w);
        }
        Icon::Check => {
            polyline(painter, &[pt(rect, 0.2, 0.52), pt(rect, 0.42, 0.73), pt(rect, 0.82, 0.28)], color, w);
        }
        Icon::ChevronDown => {
            polyline(painter, &[pt(rect, 0.26, 0.38), pt(rect, 0.5, 0.63), pt(rect, 0.74, 0.38)], color, w);
        }
        Icon::Search => {
            painter.circle_stroke(pt(rect, 0.44, 0.44), rect.width() * 0.25, Stroke::new(w, color));
            line(painter, rect, (0.62, 0.62), (0.84, 0.84), color, w);
        }
        Icon::Music => {
            line(painter, rect, (0.58, 0.2), (0.58, 0.68), color, w);
            line(painter, rect, (0.58, 0.2), (0.82, 0.27), color, w);
            line(painter, rect, (0.58, 0.34), (0.82, 0.41), color, w);
            painter.circle_filled(pt(rect, 0.44, 0.7), rect.width() * 0.14, color);
        }
        Icon::Video => {
            painter.rect_stroke(
                Rect::from_min_max(pt(rect, 0.12, 0.22), pt(rect, 0.88, 0.78)),
                rect.width() * 0.1,
                Stroke::new(w, color),
                eframe::egui::StrokeKind::Inside,
            );
            poly(painter, rect, &[(0.43, 0.36), (0.43, 0.64), (0.68, 0.5)], color);
        }
        Icon::Sparkle => {
            // 四芒星是凹多边形，不能交给 convex_polygon（会被当成凸包画成箭头）。
            // 以中心为扇心拆成 8 个三角形，既保留清晰凹角，也避免多边形内部接缝。
            let c = pt(rect, 0.5, 0.5);
            let rx = rect.width() * 0.48;
            let ry = rect.height() * 0.48;
            let mut pts = Vec::with_capacity(8);
            for i in 0..8 {
                let a = TAU * i as f32 / 8.0 - std::f32::consts::FRAC_PI_2;
                let k = if i % 2 == 0 { 1.0 } else { 0.30 };
                pts.push(c + Vec2::new(a.cos() * rx * k, a.sin() * ry * k));
            }
            let mut mesh = Mesh::default();
            mesh.colored_vertex(c, color);
            for p in &pts {
                mesh.colored_vertex(*p, color);
            }
            for i in 0..8u32 {
                mesh.add_triangle(0, 1 + i, 1 + (i + 1) % 8);
            }
            painter.add(Shape::mesh(mesh));
        }
        Icon::More => {
            for x in [0.26, 0.5, 0.74] {
                painter.circle_filled(pt(rect, x, 0.5), rect.width() * 0.065, color);
            }
        }
        Icon::Shuffle => {
            polyline(
                painter,
                &[pt(rect, 0.16, 0.3), pt(rect, 0.38, 0.3), pt(rect, 0.64, 0.7), pt(rect, 0.82, 0.7)],
                color,
                w,
            );
            polyline(painter, &[pt(rect, 0.16, 0.7), pt(rect, 0.34, 0.7), pt(rect, 0.46, 0.54)], color, w);
            polyline(painter, &[pt(rect, 0.54, 0.46), pt(rect, 0.64, 0.3), pt(rect, 0.82, 0.3)], color, w);
            polyline(painter, &[pt(rect, 0.7, 0.2), pt(rect, 0.82, 0.3), pt(rect, 0.7, 0.4)], color, w);
            polyline(painter, &[pt(rect, 0.7, 0.6), pt(rect, 0.82, 0.7), pt(rect, 0.7, 0.8)], color, w);
        }
        Icon::Audio => {
            // 三条音轨推子，和“字幕对话框”图标明显区分
            for (y, knob) in [(0.28, 0.36), (0.5, 0.66), (0.72, 0.46)] {
                line(painter, rect, (0.16, y), (0.84, y), color, w * 0.85);
                painter.circle_filled(pt(rect, knob, y), rect.width() * 0.085, color);
            }
        }
        Icon::ChevronRight => {
            polyline(painter, &[pt(rect, 0.38, 0.24), pt(rect, 0.64, 0.5), pt(rect, 0.38, 0.76)], color, w);
        }
    }
}