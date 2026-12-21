use super::{App, kit::*, updates::Status};
use eframe::egui::{self, *};
use yontu_core::i18n::{self, Message as Msg};

fn upload(p: &Painter, color: Color32) {
    let r = rect(20., 84., 449., 211.);
    let mut points = vec![];
    for (c, from) in [
        (r.right_top() + vec2(-13., 13.), -90.),
        (r.right_bottom() - vec2(13., 13.), 0.),
        (r.left_bottom() + vec2(13., -13.), 90.),
        (r.left_top() + vec2(13., 13.), 180.),
    ] {
        for i in 0..=12 {
            points.push(c + Vec2::angled((from + i as f32 * 7.5).to_radians()) * 13.);
        }
    }
    points.push(points[0]);
    p.extend(Shape::dashed_line(
        &points,
        Stroke::new(1.0_f32, color),
        3.,
        3.,
    ));
}
impl App {
    pub fn shell(
        &mut self,
        ui: &mut Ui,
        pal: Palette,
        drag: bool,
        files: &mut Vec<std::path::PathBuf>,
    ) {
        let p = ui.painter().clone();
        let dark = ui.visuals().dark_mode;
        let logo = self.logo(ui);
        p.image(
            logo,
            rect(12., 9., 143., 48.),
            rect(0., 0., 1., 1.),
            Color32::WHITE,
        );
        text(
            &p,
            rect(160., 35., 125., 18.),
            "by NidusByte",
            9.,
            pal.muted,
            false,
        );
        p.hline(0.0..=760., 65.5, Stroke::new(1.0_f32, pal.line));
        if button(
            ui,
            rect(541., 16., 100., 34.),
            "info",
            Msg::About.text(),
            pal,
            false,
        )
        .clicked()
        {
            self.about = true;
        }
        let en = i18n::english();
        if button(
            ui,
            rect(646., 16., 57., 34.),
            "lang",
            if en { "EN" } else { "TR" },
            pal,
            false,
        )
        .clicked()
        {
            let code = if en { "tr" } else { "en" };
            i18n::init(code);
            self.language = Some(code.into());
            ui.ctx().request_repaint();
        }
        let theme = button(ui, rect(708., 16., 34., 34.), "theme", "", pal, false)
            .on_hover_text(Msg::Theme.text());
        if theme.clicked() {
            let next = if dark { "light" } else { "dark" };
            self.theme = next.into();
            ui.ctx().set_theme(if dark {
                ThemePreference::Light
            } else {
                ThemePreference::Dark
            });
        }
        theme.context_menu(|ui| {
            for (id, label, mode) in [
                ("system", Msg::System, ThemePreference::System),
                ("light", Msg::Light, ThemePreference::Light),
                ("dark", Msg::Dark, ThemePreference::Dark),
            ] {
                if ui
                    .selectable_value(&mut self.theme, id.to_string(), label.text())
                    .clicked()
                {
                    ui.ctx().set_theme(mode);
                    ui.close_menu();
                }
            }
        });
        let r = rect(20., 84., 449., 211.);
        let animate = ui.ctx().animate_bool_with_time(
            Id::new("hover-folder"),
            drag || ui.rect_contains_pointer(r),
            0.24,
        );
        p.rect_filled(r, 13, pal.surface);
        if drag {
            p.rect_filled(r, 13, pal.copper.gamma_multiply(0.13));
            p.rect_stroke(r, 13, Stroke::new(1.5_f32, pal.copper), StrokeKind::Inside);
        } else {
            upload(&p, pal.copper.gamma_multiply(0.74));
        }
        folder(&p, pos2(244.5, 136.), animate, pal);
        center(
            &p,
            pos2(244.5, 191.),
            if drag { Msg::Release } else { Msg::DropVideos }.text(),
            19.,
            pal.ink,
            true,
        );
        center(
            &p,
            pos2(244.5, 217.),
            Msg::LocalOnly.text(),
            12.,
            pal.muted,
            false,
        );
        let pick = button(
            ui,
            rect(109., 240., 125., 34.),
            "file",
            Msg::ChooseFiles.text(),
            pal,
            true,
        );
        let area = hit(ui, rect(20., 84., 449., 151.), "drop", Msg::Select.text());
        if pick.clicked() || area.clicked() {
            files.extend(
                rfd::FileDialog::new()
                    .add_filter("Video", yontu_core::EXTENSIONS)
                    .pick_files()
                    .unwrap_or_default(),
            );
        }
        if button(
            ui,
            rect(241., 240., 139., 34.),
            "folder",
            Msg::AddFolder.text(),
            pal,
            false,
        )
        .clicked()
            && let Some(path) = rfd::FileDialog::new().pick_folder()
        {
            files.push(path);
        }
        self.library.add(std::mem::take(files));
        self.list(ui, pal);
        self.output(ui, pal);
        let warn = self.store.warning.or(self.library.warning.as_deref());
        icon(
            &p,
            pos2(30., 497.),
            if warn.is_some() { "info" } else { "lock" },
            pal.muted,
        );
        text(
            &p,
            rect(45., 487., 565., 20.),
            warn.unwrap_or(Msg::Offline.text()),
            11.,
            pal.muted,
            false,
        );
        p.text(
            pos2(738., 497.),
            Align2::RIGHT_CENTER,
            concat!("NidusByte  /  ", env!("CARGO_PKG_VERSION")),
            font(&p, 11., false),
            pal.muted,
        );
    }
    pub fn about_dialog(&mut self, ctx: &Context, pal: Palette) {
        let modal = Modal::new(Id::new("about"))
            .frame(
                egui::Frame::new()
                    .fill(pal.surface)
                    .corner_radius(16)
                    .inner_margin(22),
            )
            .show(ctx, |ui| {
                const W: f32 = 400.;
                let (bounds, _) = ui.allocate_exact_size(vec2(W, 420.), Sense::hover());
                let r = |x, y, w, h| rect(x, y, w, h).translate(bounds.min.to_vec2());
                let p = ui.painter().clone();
                // The wordmark canvas has wide transparent margins; show only the mark.
                p.image(
                    self.logo(ui),
                    r(0., 0., 146., 44.),
                    Rect::from_min_max(pos2(0.0975, 0.18375), pos2(0.79625, 0.81375)),
                    Color32::WHITE,
                );
                let close = button(ui, r(W - 30., -6., 32., 32.), "close", "", pal, false)
                    .on_hover_text(Msg::Close.text())
                    .clicked();
                text(
                    &p,
                    r(0., 52., W, 18.),
                    Msg::Motto.text(),
                    12.,
                    pal.copper,
                    true,
                );
                let g = p.layout(
                    Msg::Description.text().into(),
                    font(&p, 13., false),
                    pal.ink,
                    W,
                );
                p.galley(r(0., 78., W, 58.).min, g, pal.ink);
                for y in [146., 280., 370.] {
                    let a = r(0., y, W, 1.);
                    p.hline(a.x_range(), a.top(), Stroke::new(1.0_f32, pal.line));
                }
                let license = option_env!("YONTU_MEDIA_LICENSE").unwrap_or(Msg::ToolLicense.text());
                let platform = format!(
                    "{} {}{}",
                    match std::env::consts::OS {
                        "windows" => "Windows",
                        "macos" => "macOS",
                        "linux" => "Linux",
                        other => other,
                    },
                    match std::env::consts::ARCH {
                        "x86_64" => "x64",
                        "aarch64" => "arm64",
                        other => other,
                    },
                    if cfg!(feature = "single") {
                        format!(" · {}", Msg::Portable.text())
                    } else {
                        String::new()
                    }
                );
                for (i, (key, value)) in [
                    (Msg::Version.text(), env!("CARGO_PKG_VERSION")),
                    (Msg::Platform.text(), platform.as_str()),
                    (Msg::Developer.text(), "NidusByte"),
                    (Msg::License.text(), env!("CARGO_PKG_LICENSE")),
                    ("FFmpeg / FFprobe", license),
                ]
                .iter()
                .enumerate()
                {
                    let y = 154. + i as f32 * 24.;
                    text(&p, r(0., y, 150., 22.), key, 12., pal.muted, false);
                    text(&p, r(150., y, W - 150., 22.), value, 13., pal.ink, true);
                }
                // Developer credit: the NidusByte mark, the label and a link to the studio.
                let credit = hit(ui, r(0., 380., W, 40.), "nidusbyte", Msg::Website.text());
                if credit.hovered() {
                    p.rect_filled(credit.rect, 8, pal.line);
                }
                p.image(
                    self.studio(ui),
                    r(6., 383., 51., 34.),
                    rect(0., 0., 1., 1.),
                    Color32::WHITE,
                );
                text(
                    &p,
                    r(68., 382., 250., 18.),
                    "by NidusByte",
                    13.,
                    pal.ink,
                    true,
                );
                text(
                    &p,
                    r(68., 400., 250., 16.),
                    "© 2026 NidusByte · nidusbyte.com",
                    11.,
                    pal.muted,
                    false,
                );
                icon(
                    &p,
                    r(W - 32., 384., 32., 32.).center(),
                    "external",
                    pal.muted,
                );
                if credit.clicked() {
                    ctx.open_url(OpenUrl::new_tab("https://nidusbyte.com"));
                }
                if !matches!(
                    &self.updates.status,
                    Status::Checking | Status::Downloading { .. }
                ) && button(
                    ui,
                    r(0., 324., W / 2. - 4., 34.),
                    "update",
                    if matches!(&self.updates.status, Status::Ready { .. }) {
                        Msg::UpdateShowPackage.text()
                    } else {
                        Msg::UpdateCheckAgain.text()
                    },
                    pal,
                    false,
                )
                .clicked()
                {
                    if matches!(&self.updates.status, Status::Ready { .. }) {
                        self.updates.show_download();
                    } else {
                        self.updates.start(ctx.clone());
                    }
                }
                if button(
                    ui,
                    r(W / 2. + 4., 324., W / 2. - 4., 34.),
                    "external",
                    Msg::Github.text(),
                    pal,
                    false,
                )
                .clicked()
                {
                    ctx.open_url(OpenUrl::new_tab("https://github.com/NidusByte-Tech/yontu"));
                }
                let status = if let Some(error) = self.updates.open_error.as_deref() {
                    format!("{} {error}", Msg::UpdateOpenFailed.text())
                } else {
                    match &self.updates.status {
                        Status::Idle => Msg::UpdateIdle.text().to_owned(),
                        Status::Checking => Msg::UpdateChecking.text().to_owned(),
                        Status::NoRelease => Msg::UpdateNoRelease.text().to_owned(),
                        Status::UpToDate => Msg::UpdateUpToDate.text().to_owned(),
                        Status::Downloading { version } => {
                            format!("{} {version}", Msg::UpdateDownloading.text())
                        }
                        Status::Ready { version, .. } => format!(
                            "{} {version}. {}",
                            Msg::UpdateReady.text(),
                            Msg::UpdateManual.text()
                        ),
                        Status::Failed(error) => {
                            format!("{} {error}", Msg::UpdateFailed.text())
                        }
                    }
                };
                let status = p.layout(status, font(&p, 11., false), pal.muted, W);
                p.galley(r(0., 288., W, 30.).min, status, pal.muted);
                close
            });
        if modal.inner || modal.should_close() {
            self.about = false;
        }
    }
}
