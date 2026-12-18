#![cfg_attr(windows, windows_subsystem = "windows")]
mod advanced;
use eframe::egui::{self, *};
use std::{path::PathBuf, sync::mpsc::Receiver, time::Instant};
use yontu_core::Profile;
use yontu_queue::Control;
use yontu_queue::Event;
const PAPER: Color32 = Color32::from_rgb(240, 236, 228);
const INK: Color32 = Color32::from_rgb(32, 36, 40);
const COPPER: Color32 = Color32::from_rgb(187, 107, 69);
fn main() -> eframe::Result {
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../../../assets/brand/yontu.ico"))
        .unwrap();
    eframe::run_native(
        "YONTU",
        eframe::NativeOptions {
            viewport: ViewportBuilder::default()
                .with_inner_size([820., 640.])
                .with_min_inner_size([620., 540.])
                .with_icon(icon),
            ..Default::default()
        },
        Box::new(|cc| {
            let logos = [
                include_bytes!("../../../assets/brand/yontu-logo-yatay-acik_tema.png").as_slice(),
                include_bytes!("../../../assets/brand/yontu-logo-yatay-koyu_tema.png").as_slice(),
            ]
            .map(|data| {
                let img = image::load_from_memory(data)
                    .unwrap()
                    .thumbnail(720, 240)
                    .into_rgba8();
                cc.egui_ctx.load_texture(
                    "logo",
                    ColorImage::from_rgba_unmultiplied([img.width() as _, img.height() as _], &img),
                    Default::default(),
                )
            });
            Ok(Box::new(App {
                logos,
                rows: vec![],
                compress: false,
                profile: Profile::Balanced,
                panel: Default::default(),
                decoder: Default::default(),
                control: Control::default(),
                closing: false,
                target: yontu_core::TARGETS[0],
                rx: None,
                index: 0,
                done: None,
            }))
        }),
    )
}
struct App {
    logos: [TextureHandle; 2],
    rows: Vec<(PathBuf, String)>,
    compress: bool,
    profile: Profile,
    panel: advanced::Panel,
    decoder: yontu_core::Decoder,
    control: Control,
    closing: bool,
    target: yontu_core::Target,
    rx: Option<Receiver<Event>>,
    index: usize,
    done: Option<(Instant, bool)>,
}
fn finish(p: &Painter, c: Pos2, zip: bool, t: f32, ink: Color32) {
    let k = 1. - (1. - t.min(1.)).powi(3);
    if zip {
        for i in 0..12 {
            let y = i as f32 * 3. - 16.;
            let gap = (16. - 32. * k - y).max(0.) * 0.32;
            for side in [-1., 1.] {
                p.rect_filled(
                    Rect::from_center_size(
                        c + vec2(side * (3. + gap), y + side * 0.6),
                        vec2(5., 2.),
                    ),
                    1.,
                    ink,
                );
            }
        }
        p.rect_filled(
            Rect::from_center_size(c + vec2(0., 16. - 32. * k), vec2(10., 12.)),
            3.,
            COPPER,
        );
    } else {
        p.rect_filled(
            Rect::from_min_size(c + vec2(-20., 0.), vec2(40., 18.)),
            3.,
            ink,
        );
        let angle = -0.75 * (1. - k);
        let u = vec2(angle.cos(), angle.sin());
        let a = c + vec2(-20., -5.);
        p.line_segment([a, a + u * 40.], Stroke::new(7.0_f32, ink));
        for i in 0..4 {
            let b = a + u * (4. + 9. * i as f32);
            p.line_segment(
                [b - u.rot90() * 3., b + u.rot90() * 3. + u * 4.],
                Stroke::new(3.0_f32, COPPER),
            );
        }
        if t > 0.8 {
            for i in -1..=1 {
                let d = vec2(1., i as f32 - 1.).normalized();
                let b = c + vec2(20., -6.);
                p.line_segment([b + d * 5., b + d * 11.], Stroke::new(2.0_f32, COPPER));
            }
        }
    }
}
impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        let dark = ctx.style().visuals.dark_mode;
        let (bg, fg, card) = if dark {
            (INK, PAPER, Color32::from_rgb(45, 50, 55))
        } else {
            (PAPER, INK, Color32::WHITE)
        };
        if let Some(rx) = &self.rx {
            while let Ok((i, r)) = rx.try_recv() {
                self.index = i + 1;
                self.rows[i].1 = match r {
                    Ok(path) => {
                        self.done = Some((Instant::now(), self.compress));
                        format!(
                            "Kaydedildi  ·  {}",
                            path.file_name().unwrap().to_string_lossy()
                        )
                    }
                    Err(e) => e,
                };
            }
            if self.index == self.rows.len() {
                self.rx = None;
            }
        }
        let busy = self.rx.is_some();
        if !busy
            && self.compress
            && let Profile::Custom(a) = &mut self.profile
        {
            self.panel.show(ctx, a, self.target, &mut self.decoder);
        }

        if busy {
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
            if ctx.input(|i| i.viewport().close_requested()) {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                self.closing = true;
                self.control.cancel();
            }
        } else if self.closing {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }

        let mut files = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .collect::<Vec<_>>()
        });
        let drag = ctx.input(|i| !i.raw.hovered_files.is_empty());
        CentralPanel::default()
            .frame(egui::Frame::new().fill(bg).inner_margin(30))
            .show(ctx, |ui| {
                ui.visuals_mut().override_text_color = Some(fg);
                ui.spacing_mut().button_padding = vec2(14., 9.);
                ui.horizontal(|ui| {
                    ui.image((self.logos[dark as usize].id(), vec2(180., 60.)));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .button(if dark { "Açık tema" } else { "Koyu tema" })
                            .clicked()
                        {
                            ctx.set_theme(if dark { Theme::Light } else { Theme::Dark });
                        }
                    });
                });
                ui.add_space(18.);
                ui.add_enabled_ui(!busy && !self.panel.open, |ui| {
                    ui.horizontal(|ui| {
                        for (v, s) in [(false, "Dönüştür"), (true, "Sıkıştır")] {
                            if ui
                                .add(
                                    Button::new(
                                        RichText::new(s)
                                            .color(if self.compress == v { bg } else { fg })
                                            .size(15.),
                                    )
                                    .fill(if self.compress == v { fg } else { card })
                                    .corner_radius(18),
                                )
                                .clicked()
                            {
                                self.compress = v;
                            }
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ComboBox::from_id_salt("format")
                                .selected_text(self.target.ext.to_uppercase())
                                .show_ui(ui, |ui| {
                                    for &target in yontu_core::TARGETS {
                                        ui.selectable_value(
                                            &mut self.target,
                                            target,
                                            target.ext.to_uppercase(),
                                        );
                                    }
                                });
                            ui.label("Çıktı");
                        });
                    });
                    if self.compress {
                        if self.target.video != "h264"
                            || (!self.target.size_enabled()
                                && matches!(self.profile, Profile::Size { .. }))
                        {
                            self.profile = Profile::Balanced;
                        }
                        if self.target.video == "h264" {
                            ui.add_space(8.);
                            ui.horizontal(|ui| {
                                let title = match self.profile {
                                    Profile::Quality => "Maksimum kalite",
                                    Profile::Balanced => "Dengeli",
                                    Profile::Small => "Maksimum sıkıştırma",
                                    Profile::Custom(_) => "Özel",
                                    Profile::Size { .. } => "Hedef boyut",
                                };
                                ComboBox::from_id_salt("quality")
                                    .selected_text(title)
                                    .width(178.)
                                    .show_ui(ui, |ui| {
                                        ui.selectable_value(
                                            &mut self.profile,
                                            Profile::Quality,
                                            "Maksimum kalite",
                                        );
                                        ui.selectable_value(
                                            &mut self.profile,
                                            Profile::Balanced,
                                            "Dengeli",
                                        );
                                        ui.selectable_value(
                                            &mut self.profile,
                                            Profile::Small,
                                            "Maksimum sıkıştırma",
                                        );
                                        if ui
                                            .selectable_label(
                                                matches!(self.profile, Profile::Custom(_)),
                                                "Özel",
                                            )
                                            .clicked()
                                        {
                                            if !matches!(self.profile, Profile::Custom(_)) {
                                                self.profile = Profile::Custom(Default::default());
                                            }
                                            self.panel.open = true;
                                        }
                                        if self.target.size_enabled()
                                            && ui
                                                .selectable_label(
                                                    matches!(self.profile, Profile::Size { .. }),
                                                    "Hedef boyut",
                                                )
                                                .clicked()
                                            && !matches!(self.profile, Profile::Size { .. })
                                        {
                                            self.profile = Profile::Size {
                                                mb: 100,
                                                strict: false,
                                            };
                                        }
                                    });
                                if let Profile::Custom(a) = &mut self.profile {
                                    if self.target.ext != "mkv" {
                                        a.hevc = false;
                                    }
                                    if ui.button("Gelişmiş ayarlar").clicked() {
                                        self.panel.open = true;
                                    }
                                    ui.label(a.backend.name());
                                } else if let Profile::Size { mb, strict } = &mut self.profile {
                                    ui.add(DragValue::new(mb).range(1..=1_000_000).suffix(" MB"));
                                    ui.checkbox(strict, "Kesin üst sınır");
                                } else {
                                    ui.label(format!("H.264  ·  CRF {}", self.profile.crf()));
                                }
                            });
                        }
                    }
                    ui.add_space(16.);
                    let h = if self.rows.is_empty() {
                        ui.available_height() - 132.
                    } else {
                        124.
                    };
                    let (r, res) = ui.allocate_exact_size(
                        vec2(ui.available_width(), h.max(120.)),
                        Sense::click(),
                    );
                    let res = res.on_hover_cursor(CursorIcon::PointingHand);
                    res.widget_info(|| WidgetInfo::labeled(WidgetType::Button, !busy, "Video seç"));
                    let k = ctx.animate_bool_with_time(res.id, drag || res.hovered(), 0.2);
                    let p = ui.painter();
                    p.rect_filled(r, 18., card);
                    p.rect_stroke(
                        r,
                        18.,
                        Stroke::new(1. + k, COPPER.gamma_multiply(0.32 + 0.68 * k)),
                        StrokeKind::Inside,
                    );
                    let c = r.center() + vec2(0., -29. - 5. * k);
                    p.circle_filled(c, 22. + 2. * k, COPPER.gamma_multiply(0.14));
                    p.arrow(
                        c + vec2(0., 6.),
                        vec2(0., -16.),
                        Stroke::new(2.0_f32, COPPER),
                    );
                    p.line_segment(
                        [c + vec2(-10., 10.), c + vec2(10., 10.)],
                        Stroke::new(2.0_f32, COPPER),
                    );
                    p.text(
                        r.center() + vec2(0., 12.),
                        Align2::CENTER_CENTER,
                        if drag {
                            "Buraya bırakın"
                        } else {
                            "Video sürükleyin veya dosya seçin"
                        },
                        FontId::proportional(19.),
                        fg,
                    );
                    p.text(
                        r.center() + vec2(0., 39.),
                        Align2::CENTER_CENTER,
                        "MP4  ·  MKV  ·  MOV  ·  WebM  ·  AVI  ve diğerleri",
                        FontId::proportional(13.),
                        fg.gamma_multiply(0.8),
                    );
                    if res.clicked() {
                        files.extend(
                            rfd::FileDialog::new()
                                .add_filter("Video", yontu_core::EXTENSIONS)
                                .pick_files()
                                .unwrap_or_default(),
                        );
                    }
                });
                if !busy {
                    for f in files {
                        if !self.rows.iter().any(|r| r.0 == f) {
                            self.rows.push((f, String::new()));
                        }
                    }
                }
                ui.add_space(10.);
                let mut remove = None;
                ScrollArea::vertical()
                    .max_height((ui.available_height() - 104.).max(36.))
                    .show(ui, |ui| {
                        for (i, (path, msg)) in self.rows.iter().enumerate() {
                            ui.horizontal(|ui| {
                                if !busy && ui.small_button("Sil").clicked() {
                                    remove = Some(i)
                                }
                                if busy && self.index == i {
                                    if let Some(progress) = self.control.progress() {
                                        if let Some(value) = progress.fraction {
                                            ui.add(
                                                ProgressBar::new(value)
                                                    .desired_width(65.)
                                                    .show_percentage(),
                                            );
                                        } else {
                                            ui.spinner();
                                        }
                                        ui.label(&progress.text);
                                        if !self.control.message().is_empty() {
                                            ui.label(self.control.message());
                                        }
                                    } else {
                                        ui.spinner();
                                    }
                                }
                                ui.add_sized(
                                    [ui.available_width() * 0.45, 28.],
                                    Label::new(
                                        path.file_name().unwrap_or_default().to_string_lossy(),
                                    )
                                    .truncate(),
                                )
                                .on_hover_text(path.display().to_string());
                                ui.add(Label::new(msg).truncate()).on_hover_text(msg);
                            });
                        }
                    });
                if let Some(i) = remove {
                    self.rows.remove(i);
                }
                ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new(if busy && self.control.cancelled() {
                                    "İptal ediliyor…"
                                } else if self.compress
                                    && matches!(self.profile, Profile::Size { .. })
                                {
                                    "İki geçiş · Varsa ses AAC 128 kb/sn"
                                } else if self.compress
                                    && matches!(self.profile,Profile::Custom(a) if a.audio_kbps!=0)
                                {
                                    "Görüntü ve varsa ses yeniden kodlanır"
                                } else if self.compress {
                                    "Görüntü yeniden kodlanır · Uyumlu ses korunur"
                                } else {
                                    "Uyumlu akışlar kopyalanır, diğerleri dönüştürülür"
                                })
                                .strong(),
                            );
                            ui.label("Çıktı, videonun yanındaki YONTU klasörüne kaydedilir.");
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui
                                .add_enabled(
                                    !self.panel.open
                                        && !self.rows.is_empty()
                                        && !(busy && self.control.cancelled()),
                                    Button::new(
                                        RichText::new(if busy { "İptal et" } else { "Başlat" })
                                            .size(16.)
                                            .color(bg),
                                    )
                                    .fill(fg)
                                    .min_size(vec2(120., 46.))
                                    .corner_radius(12),
                                )
                                .clicked()
                            {
                                if busy {
                                    self.control.cancel();
                                } else {
                                    self.control = Control::default();
                                    self.done = None;
                                    let jobs = self
                                        .rows
                                        .iter_mut()
                                        .map(|(path, msg)| {
                                            msg.clear();
                                            yontu_core::JobSpec {
                                                source: path.clone(),
                                                out_dir: None,
                                                compress: self.compress,
                                                target: self.target,
                                                copy_only: false,
                                                decoder: if !self.compress {
                                                    yontu_core::Decoder::Cpu
                                                } else if matches!(self.profile, Profile::Custom(_))
                                                {
                                                    self.decoder
                                                } else {
                                                    yontu_core::Decoder::Auto
                                                },
                                                profile: if self.compress {
                                                    self.profile
                                                } else {
                                                    Profile::Balanced
                                                },
                                            }
                                        })
                                        .collect();
                                    let ctx = ctx.clone();
                                    self.index = 0;
                                    self.rx = Some(yontu_queue::start(
                                        jobs,
                                        self.control.clone(),
                                        move || ctx.request_repaint(),
                                    ));
                                }
                            }
                            if let Some((start, zip)) = self.done {
                                let t = start.elapsed().as_secs_f32();
                                if t < 2.5 {
                                    let (r, _) =
                                        ui.allocate_exact_size(vec2(68., 46.), Sense::hover());
                                    finish(ui.painter(), r.center(), zip, t * 1.6, fg);
                                    ctx.request_repaint_after(std::time::Duration::from_millis(
                                        if t < 0.85 { 16 } else { 100 },
                                    ));
                                }
                            }
                        });
                    });
                    ui.separator();
                });
            });
    }
}
