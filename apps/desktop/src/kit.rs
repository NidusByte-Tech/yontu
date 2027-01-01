use super::{COPPER, INK, PAPER};
use eframe::egui::*;

#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: Color32,
    pub ink: Color32,
    pub surface: Color32,
    pub muted: Color32,
    pub line: Color32,
    pub copper: Color32,
    pub bag: Color32,
}
impl Palette {
    pub fn new(dark: bool) -> Self {
        let rgb = Color32::from_rgb;
        if dark {
            Self {
                bg: INK,
                ink: PAPER,
                surface: rgb(43, 48, 53),
                muted: rgb(184, 190, 195),
                line: rgb(68, 74, 80),
                copper: rgb(225, 147, 105),
                bag: rgb(84, 91, 97),
            }
        } else {
            Self {
                bg: PAPER,
                ink: INK,
                surface: rgb(255, 253, 249),
                muted: rgb(85, 93, 100),
                line: rgb(217, 212, 203),
                copper: COPPER,
                bag: rgb(227, 219, 206),
            }
        }
    }
    pub fn apply(self, ctx: &Context) {
        ctx.style_mut(|s| {
            let v = &mut s.visuals;
            v.override_text_color = Some(self.ink);
            v.window_fill = self.surface;
            v.panel_fill = self.bg;
            v.window_stroke = Stroke::new(1.0_f32, self.line);
            v.window_corner_radius = CornerRadius::same(12);
            v.menu_corner_radius = CornerRadius::same(10);
            v.selection.bg_fill = self.copper.gamma_multiply(0.28);
            v.selection.stroke = Stroke::new(1.0_f32, self.ink);
            v.widgets.noninteractive.bg_stroke = v.window_stroke;
            for w in [
                &mut v.widgets.inactive,
                &mut v.widgets.hovered,
                &mut v.widgets.active,
                &mut v.widgets.open,
            ] {
                w.fg_stroke = Stroke::new(1.5_f32, self.ink);
                w.weak_bg_fill = self.bg;
                w.bg_fill = self.bg;
                w.bg_stroke = Stroke::new(1.0_f32, self.line);
                w.corner_radius = CornerRadius::same(7);
            }
            v.widgets.hovered.weak_bg_fill = self.line;
            v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, self.copper);
            v.extreme_bg_color = self.surface;
            s.spacing.menu_margin = Margin::same(5);
            s.spacing.button_padding = vec2(8., 4.);
        });
    }
}
pub fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}
pub fn fonts(ctx: &Context) {
    #[cfg(windows)]
    if let Some(root) = std::env::var_os("SystemRoot") {
        let mut defs = FontDefinitions::default();
        for (file, name, family) in [
            ("segoeui.ttf", "regular", FontFamily::Proportional),
            ("seguisb.ttf", "semibold", FontFamily::Name("bold".into())),
        ] {
            let Ok(bytes) = std::fs::read(std::path::PathBuf::from(&root).join("Fonts").join(file))
            else {
                return;
            };
            defs.font_data
                .insert(name.into(), FontData::from_owned(bytes).into());
            let mut list = defs.families[&FontFamily::Proportional].clone();
            list.insert(0, name.into());
            defs.families.insert(family, list);
        }
        ctx.set_fonts(defs);
        ctx.data_mut(|d| d.insert_temp(Id::new("system-font"), true));
    }
    #[cfg(not(windows))]
    let _ = ctx;
}
pub fn font(p: &Painter, size: f32, bold: bool) -> FontId {
    if bold
        && p.ctx()
            .data(|d| d.get_temp::<bool>(Id::new("system-font")).unwrap_or(false))
    {
        FontId::new(size, FontFamily::Name("bold".into()))
    } else {
        FontId::proportional(size)
    }
}
pub fn text(p: &Painter, r: Rect, label: &str, size: f32, color: Color32, bold: bool) {
    let mut job = text::LayoutJob::simple_singleline(label.to_string(), font(p, size, bold), color);
    job.wrap = text::TextWrapping::truncate_at_width(r.width());
    let galley = p.layout_job(job);
    p.with_clip_rect(r).galley(
        pos2(r.left(), r.center().y - galley.size().y / 2.),
        galley,
        color,
    );
}
pub fn center(p: &Painter, at: Pos2, label: &str, size: f32, color: Color32, bold: bool) {
    p.text(at, Align2::CENTER_CENTER, label, font(p, size, bold), color);
}
pub fn hit(ui: &mut Ui, r: Rect, id: impl std::hash::Hash, label: &str) -> Response {
    let res = ui
        .interact(r, ui.make_persistent_id(id), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    res.widget_info(|| WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), label));
    if res.has_focus() {
        ui.painter().rect_stroke(
            r.expand(1.),
            8,
            Stroke::new(1.5_f32, COPPER),
            StrokeKind::Outside,
        );
    }
    res
}
pub fn icon(p: &Painter, c: Pos2, key: &str, col: Color32) {
    let pt = |x: i8, y: i8| c + vec2(f32::from(x), f32::from(y));
    let s = Stroke::new(1.45_f32, col);
    let paths: &[&[i8]] = match key {
        "info" => {
            p.circle_stroke(c, 6.5, s);
            &[&[0, 3, 0, 0], &[0, -3, 0, -2]]
        }
        "lang" => &[
            &[-7, -4, 1, -4],
            &[-3, -6, -3, -4],
            &[-1, -4, -3, 0, -7, 4],
            &[-5, -2, -2, 1, 0, 2],
            &[0, 6, 4, -3, 7, 6],
            &[2, 3, 6, 3],
        ],
        "theme" => {
            p.circle_stroke(c, 3., s);
            &[
                &[0, -7, 0, -5],
                &[0, 5, 0, 7],
                &[-7, 0, -5, 0],
                &[5, 0, 7, 0],
                &[4, 4, 5, 5],
                &[-4, -4, -5, -5],
                &[4, -4, 5, -5],
                &[-4, 4, -5, 5],
            ]
        }
        "folder" => &[
            &[-7, 5, -7, -5, -2, -5, 0, -3, 7, -3, 7, 5, -7, 5],
            &[-2, 1, 2, 1],
            &[0, -1, 0, 3],
        ],
        "file" => &[
            &[-5, -7, 1, -7, 5, -3, 5, 7, -5, 7, -5, -7],
            &[1, -7, 1, -3, 5, -3],
            &[0, 0, 0, 4],
            &[-2, 2, 2, 2],
        ],
        "list" => &[
            &[-7, -5, 6, -5],
            &[-7, 0, -1, 0],
            &[-7, 5, -2, 5],
            &[2, -1, 7, 2, 2, 6, 2, -1],
        ],
        "video" => &[
            &[-6, -7, 2, -7, 6, -3, 6, 7, -6, 7, -6, -7],
            &[2, -7, 2, -3, 6, -3],
            &[-2, -2, 2, 1, -2, 4, -2, -2],
        ],
        "settings" => {
            p.circle_stroke(pt(-2, -3), 2., s);
            p.circle_stroke(pt(2, 3), 2., s);
            &[
                &[-7, -3, -4, -3],
                &[0, -3, 7, -3],
                &[7, 3, 4, 3],
                &[0, 3, -7, 3],
            ]
        }
        "convert" => &[
            &[-6, 0, -6, -4, 5, -4, 2, -7],
            &[5, -4, 2, -1],
            &[6, 0, 6, 4, -5, 4, -2, 1],
            &[-5, 4, -2, 7],
        ],
        "compress" => &[
            &[-6, 1, -1, 1, -1, 6],
            &[-1, 1, -6, 6],
            &[6, -1, 1, -1, 1, -6],
            &[1, -1, 6, -6],
        ],
        "right" => &[&[-6, 0, 6, 0, 1, -5], &[6, 0, 1, 5]],
        "close" => &[&[-4, -4, 4, 4], &[-4, 4, 4, -4]],
        "edit" => {
            p.circle_stroke(pt(-4, 4), 2.3, s);
            p.circle_stroke(pt(4, 4), 2.3, s);
            &[&[-3, 2, 4, -7], &[3, 2, -4, -7]]
        }
        "check" => &[&[-5, 0, -1, 4, 5, -4]],
        "down" => &[&[-4, -2, 0, 2, 4, -2]],
        "up" => &[&[-4, 2, 0, -2, 4, 2]],
        "retry" => &[
            &[-6, -5, -6, 0, -1, 0],
            &[-6, 0, -4, -4, 1, -6, 5, -3, 6, 2, 3, 5, -2, 5, -5, 3],
        ],
        "open" => &[&[-6, 5, -6, -4, -2, -4, 0, -2, 6, -2, 6, 5, -6, 5]],
        "external" => &[
            &[-1, -5, -6, -5, -6, 6, 5, 6, 5, 1],
            &[0, 0, 6, -6, 1, -6],
            &[6, -6, 6, -1],
        ],
        "lock" => {
            p.rect_stroke(
                Rect::from_center_size(c + vec2(0., 2.), vec2(10., 8.)),
                2,
                s,
                StrokeKind::Middle,
            );
            &[&[-3, -2, -3, -5, 0, -7, 3, -5, 3, -2]]
        }
        "more" => {
            for x in [-5, 0, 5] {
                p.circle_filled(pt(x, 0), 1.4, col);
            }
            &[]
        }
        _ => &[],
    };
    for path in paths {
        p.add(Shape::line(
            path.as_chunks::<2>()
                .0
                .iter()
                .map(|v| pt(v[0], v[1]))
                .collect(),
            s,
        ));
    }
}
pub fn button(ui: &mut Ui, r: Rect, key: &str, label: &str, pal: Palette, solid: bool) -> Response {
    let res = hit(ui, r, (key, label), label);
    let p = ui.painter();
    if solid || res.hovered() {
        p.rect_filled(
            r,
            8,
            if solid {
                if res.hovered() { pal.muted } else { pal.ink }
            } else {
                pal.line
            },
        );
    }
    let col = if solid { pal.bg } else { pal.ink };
    let offset = if label.is_empty() {
        0.
    } else {
        (p.layout_no_wrap(label.to_owned(), font(p, 13., true), col)
            .size()
            .x
            + 7.)
            / 2.
    };
    icon(p, r.center() - vec2(offset, 0.), key, col);
    if !label.is_empty() {
        center(p, r.center() + vec2(11., 0.), label, 13., col, true);
    }
    res
}

pub fn folder(p: &Painter, at: Pos2, k: f32, pal: Palette) {
    let pos = |x: f32, y: f32| at + vec2(x - 50., y - 38.) * 0.92;
    let path = |points: &[(f32, f32)], fill: Color32, width: f32| {
        p.add(Shape::convex_polygon(
            points.iter().map(|&(x, y)| pos(x, y)).collect(),
            fill,
            Stroke::new(width, pal.ink),
        ));
    };
    p.add(Shape::ellipse_filled(
        pos(50., 68.),
        vec2(36., 4.),
        pal.ink.gamma_multiply(0.07),
    ));
    p.rect_filled(Rect::from_two_pos(pos(11., 15.), pos(41., 39.)), 5, pal.ink);
    p.rect_filled(Rect::from_two_pos(pos(11., 22.), pos(89., 57.)), 5, pal.ink);
    let y = 7. * k;
    path(
        &[
            (30., 8. - y),
            (77., 13. - y),
            (72., 54. - y),
            (26., 48. - y),
        ],
        pal.copper,
        0.,
    );
    let paper = |x: f32, y: f32| {
        let a = -0.14 + 0.105 * k;
        let (s, c) = a.sin_cos();
        (46. + x * c - y * s, 29. - 7. * k + x * s + y * c)
    };
    path(
        &[
            paper(-23., -20.),
            paper(-21., -22.),
            paper(21., -22.),
            paper(23., -20.),
            paper(23., 21.),
            paper(-23., 21.),
        ],
        pal.surface,
        1.9,
    );
    path(
        &[paper(-3., -13.), paper(-3., 0.), paper(8., -6.)],
        pal.copper,
        0.,
    );
    path(
        &[
            (9., 36.),
            (10., 33.),
            (14., 31.),
            (86., 31.),
            (90., 33.),
            (91., 36.),
            (86., 61.),
            (84., 65.),
            (80., 66.),
            (20., 66.),
            (16., 65.),
            (14., 61.),
        ],
        pal.bag,
        1.9,
    );
    let stroke = Stroke::new(2.7_f32, pal.ink);
    p.line_segment([pos(50., 57.), pos(50., 40.)], stroke);
    p.add(Shape::line(
        vec![pos(43., 47.), pos(50., 40.), pos(57., 47.)],
        stroke,
    ));
    for (a, b) in [
        ((83., 11.), (88., 5.)),
        ((88., 17.), (95., 16.)),
        ((11., 9.), (7., 5.)),
    ] {
        p.line_segment(
            [pos(a.0, a.1), pos(b.0, b.1)],
            Stroke::new(2.3_f32, pal.copper.gamma_multiply(k)),
        );
    }
}
