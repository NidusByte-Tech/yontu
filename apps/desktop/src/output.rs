use super::{App, jobs::State, kit::*};
use eframe::egui::*;
use yontu_core::{Profile, SOUNDS, TARGETS, i18n::Message as Msg};

fn choices(
    ui: &mut Ui,
    r: Rect,
    key: &str,
    options: &[String],
    selected: usize,
    pal: Palette,
) -> Option<usize> {
    let res = hit(ui, r, key, &options[selected]);
    let id = res.id.with("menu");
    let toggle = res.clicked() || res.has_focus() && ui.input(|i| i.key_pressed(Key::ArrowDown));
    if toggle {
        ui.memory_mut(|m| m.toggle_popup(id));
    }
    let open = ui.memory(|m| m.is_popup_open(id));
    let p = ui.painter();
    p.rect_filled(r, 8, pal.surface);
    p.rect_stroke(
        r,
        8,
        Stroke::new(
            1.0_f32,
            if open || res.hovered() || res.has_focus() {
                pal.copper
            } else {
                pal.line
            },
        ),
        StrokeKind::Inside,
    );
    text(
        p,
        r.shrink2(vec2(9., 0.))
            .shrink2(vec2(0., 2.))
            .with_max_x(r.right() - 22.),
        &options[selected],
        12.,
        pal.ink,
        true,
    );
    icon(
        p,
        r.right_center() - vec2(15., 0.),
        if open { "up" } else { "down" },
        pal.muted,
    );
    if !open {
        return None;
    }
    let mut anchor = res.clone();
    let dir = if key == "dest" {
        AboveOrBelow::Above
    } else {
        AboveOrBelow::Below
    };
    anchor.rect = rect(501., r.top() - 4., 225., r.height() + 8.);
    let cols = if key == "format" { 2 } else { 1 };
    let mut result = None;
    popup_above_or_below_widget(
        ui,
        id,
        &anchor,
        dir,
        PopupCloseBehavior::CloseOnClick,
        |ui| {
            let w = (ui.available_width() - 2. * (cols - 1) as f32) / cols as f32;
            let (area, _) = ui.allocate_exact_size(
                vec2(
                    ui.available_width(),
                    29. * options.len().div_ceil(cols) as f32 - 2.,
                ),
                Sense::hover(),
            );
            let mut cursor = ui
                .data(|d| d.get_temp::<usize>(id))
                .unwrap_or(selected)
                .min(options.len() - 1);
            if toggle {
                cursor = selected;
            } else {
                let step = ui.input(|i| {
                    if i.key_pressed(Key::ArrowDown) {
                        cols as isize
                    } else if i.key_pressed(Key::ArrowUp) {
                        -(cols as isize)
                    } else if i.key_pressed(Key::ArrowRight) {
                        1
                    } else if i.key_pressed(Key::ArrowLeft) {
                        -1
                    } else {
                        0
                    }
                });
                if step != 0 {
                    cursor = cursor.saturating_add_signed(step).min(options.len() - 1);
                }
                if ui.input(|i| i.key_pressed(Key::Enter)) {
                    result = Some(cursor);
                }
            }
            ui.data_mut(|d| d.insert_temp(id, cursor));
            for (i, name) in options.iter().enumerate() {
                let a = Rect::from_min_size(
                    area.min + vec2((i % cols) as f32 * (w + 2.), (i / cols) as f32 * 29.),
                    vec2(w, 27.),
                );
                let response = hit(ui, a, ("option", i), name);
                let p = ui.painter();
                if i == selected || response.hovered() || i == cursor {
                    p.rect_filled(
                        a,
                        7,
                        if i == selected {
                            pal.copper.gamma_multiply(0.15)
                        } else {
                            pal.bg
                        },
                    );
                }
                text(
                    p,
                    a.shrink2(vec2(8., 0.)),
                    name,
                    12.,
                    pal.ink,
                    i == selected,
                );
                if i == selected {
                    icon(p, a.right_center() - vec2(14., 0.), "check", pal.copper);
                }
                if response.clicked() {
                    result = Some(i);
                }
            }
        },
    );
    if result.is_some() {
        ui.memory_mut(|m| m.close_popup());
    }
    result
}

impl App {
    pub fn output(&mut self, ui: &mut Ui, pal: Palette) {
        let busy = self.busy();
        let p = ui.painter().clone();
        p.rect_filled(rect(487., 84., 253., 390.), 13, pal.surface);
        icon(&p, pos2(509., 107.), "settings", pal.copper);
        text(
            &p,
            rect(524., 96., 200., 22.),
            Msg::OutputSettings.text(),
            14.,
            pal.ink,
            true,
        );
        ui.scope_builder(
            UiBuilder::new().max_rect(rect(501., 122., 225., 265.)),
            |ui| {
                if busy {
                    ui.disable();
                }
                let p = ui.painter().clone();
                p.rect_filled(rect(501., 122., 225., 35.), 10, pal.bg);
                for (i, key, title) in
                    [(0, "convert", Msg::Convert), (1, "compress", Msg::Compress)]
                {
                    let r = rect(504. + 110.5 * i as f32, 125., 108.5, 29.);
                    let resp = hit(ui, r, key, title.text());
                    if resp.clicked() {
                        self.compress = i == 1;
                    }
                    if self.compress == (i == 1) {
                        p.rect_filled(r.translate(vec2(0., 1.)), 7, pal.line);
                        p.rect_filled(r, 7, pal.surface);
                    } else if resp.hovered() {
                        p.rect_filled(r, 7, pal.line);
                    }
                    icon(&p, r.left_center() + vec2(19., 0.), key, pal.ink);
                    center(
                        &p,
                        r.center() + vec2(10., 0.),
                        title.text(),
                        12.,
                        pal.ink,
                        true,
                    );
                }
                // A sound file has no picture to compress.
                if self.compress && self.target.sound_only() {
                    self.target = TARGETS[0];
                }
                let hint = if self.compress {
                    Msg::CompressHint
                } else if self.target.sound_only() {
                    Msg::SoundHint
                } else {
                    Msg::ConvertHint
                };
                let g = p.layout(
                    hint.text().to_owned(),
                    font(&p, 12., false),
                    pal.muted,
                    225.,
                );
                p.galley(pos2(501., 163.), g, pal.muted);
                let label = |y: f32, msg: Msg| {
                    text(
                        &p,
                        rect(501., y, 56., 30.),
                        msg.text(),
                        12.,
                        pal.muted,
                        false,
                    )
                };
                label(203., Msg::Format);
                let sounds = if self.compress { &[] } else { SOUNDS };
                let targets: Vec<_> = TARGETS.iter().chain(sounds).copied().collect();
                let formats = targets
                    .iter()
                    .map(|t| t.ext.to_ascii_uppercase())
                    .collect::<Vec<_>>();
                if let Some(i) = choices(
                    ui,
                    rect(558., 203., 168., 30.),
                    "format",
                    &formats,
                    targets.iter().position(|t| *t == self.target).unwrap_or(0),
                    pal,
                ) {
                    self.target = targets[i];
                }
                if self.compress {
                    if self.target.video != "h264"
                        || (!self.target.size_enabled()
                            && matches!(self.profile, Profile::Size { .. }))
                    {
                        self.profile = Profile::Balanced;
                    }
                    if self.target.video == "h264" {
                        label(238., Msg::Profile);
                        let mut profiles = vec![
                            (Profile::Balanced, Msg::Balanced),
                            (Profile::Quality, Msg::Quality),
                            (Profile::Small, Msg::Small),
                        ];
                        if self.target.size_enabled() {
                            profiles.push((
                                Profile::Size {
                                    mb: 100,
                                    strict: false,
                                },
                                Msg::TargetSize,
                            ));
                        }
                        profiles.push((Profile::Custom(Default::default()), Msg::Custom));
                        let active = profiles
                            .iter()
                            .position(|(v, _)| {
                                std::mem::discriminant(v) == std::mem::discriminant(&self.profile)
                            })
                            .unwrap_or_default();
                        let names = profiles
                            .iter()
                            .map(|(_, msg)| msg.text().to_owned())
                            .collect::<Vec<_>>();
                        if let Some(i) = choices(
                            ui,
                            rect(558., 238., 168., 30.),
                            "profile",
                            &names,
                            active,
                            pal,
                        ) && i != active
                        {
                            self.profile = profiles[i].0;
                        }
                        match &mut self.profile {
                            Profile::Size { mb, strict } => {
                                label(273., Msg::Target);
                                ui.put(
                                    rect(558., 273., 138., 30.),
                                    DragValue::new(mb).range(1..=1_000_000),
                                );
                                text(&p, rect(703., 273., 24., 30.), "MB", 12., pal.muted, false);
                                ui.put(
                                    rect(558., 308., 168., 21.),
                                    Checkbox::new(
                                        strict,
                                        RichText::new(Msg::Strict.text()).size(12.),
                                    ),
                                );
                            }
                            Profile::Custom(a) => {
                                if self.target.ext != "mkv" {
                                    a.hevc = false;
                                }
                                if button(
                                    ui,
                                    rect(501., 273., 225., 25.),
                                    "settings",
                                    Msg::Advanced.text(),
                                    pal,
                                    false,
                                )
                                .clicked()
                                {
                                    self.panel.open = true;
                                }
                                label(301., Msg::DecoderShort);
                                let choices_list = self.panel.decoders(ui.ctx(), self.decoder);
                                let names = choices_list
                                    .iter()
                                    .map(|d| d.name().to_owned())
                                    .collect::<Vec<_>>();
                                if let Some(i) = choices(
                                    ui,
                                    rect(558., 301., 168., 30.),
                                    "decoder",
                                    &names,
                                    choices_list
                                        .iter()
                                        .position(|d| *d == self.decoder)
                                        .unwrap_or_default(),
                                    pal,
                                ) {
                                    self.decoder = choices_list[i];
                                }
                            }
                            _ => {}
                        }
                    } else {
                        text(
                            &p,
                            rect(501., 239., 225., 24.),
                            &format!(
                                "{}  /  {}",
                                self.target.video.to_ascii_uppercase(),
                                self.target.audio.to_ascii_uppercase()
                            ),
                            12.,
                            pal.muted,
                            true,
                        );
                    }
                }
                text(
                    &p,
                    rect(501., 336., 225., 17.),
                    Msg::OutputFolder.text(),
                    12.,
                    pal.muted,
                    false,
                );
                let mut places = vec![Msg::Beside.text().to_string()];
                if let Some(dir) = &self.directory {
                    places.push(
                        dir.file_name()
                            .unwrap_or(dir.as_os_str())
                            .to_string_lossy()
                            .chars()
                            .take(23)
                            .collect(),
                    );
                }
                places.push(Msg::Destination.text().into());
                if let Some(i) = choices(
                    ui,
                    rect(501., 356., 225., 30.),
                    "dest",
                    &places,
                    usize::from(self.directory.is_some()),
                    pal,
                ) {
                    if i == 0 {
                        self.directory = None;
                    } else if i == places.len() - 1
                        && let Some(d) = rfd::FileDialog::new().pick_folder()
                    {
                        self.directory = Some(d);
                    }
                }
            },
        );
        let count = self.rows.len();
        let total = format!(
            "{count} video{}  →  {}",
            if yontu_core::i18n::english() && count != 1 {
                "s"
            } else {
                ""
            },
            self.target.ext.to_ascii_uppercase()
        );
        if let Some((start, zip)) = self.done
            && start.elapsed().as_secs_f32() < 2.5
        {
            let t = start.elapsed().as_secs_f32();
            super::finish(&p, pos2(517., 405.), zip, t * 1.6, pal.copper);
            text(
                &p,
                rect(538., 393., 188., 24.),
                Msg::Done.text(),
                12.,
                pal.muted,
                false,
            );
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(if t < 0.9 {
                    16
                } else {
                    100
                }));
        } else {
            text(
                &p,
                rect(501., 393., 225., 24.),
                &total,
                12.,
                pal.muted,
                false,
            );
        }
        let ready = self.library.pending == 0
            && self.rows.iter().any(|r| r.state == State::Ready)
            && !self.rows.iter().any(|r| r.state == State::Reading);
        let title = if busy { Msg::CancelAll } else { Msg::Start }.text();
        let r = rect(501., 422., 225., 38.);
        let allowed = if busy {
            self.rx.is_none() || !self.control.cancelled()
        } else {
            ready
        };
        let res = hit(ui, r, "start", title);
        p.rect_filled(
            r,
            8,
            if !allowed {
                pal.muted
            } else if res.hovered() {
                pal.ink.gamma_multiply(0.9)
            } else {
                pal.ink
            },
        );
        text(&p, r.shrink2(vec2(13., 0.)), title, 14., pal.bg, true);
        icon(
            &p,
            pos2(705., 441.),
            if busy { "close" } else { "right" },
            pal.bg,
        );
        if allowed && res.clicked() {
            if busy {
                self.cancel_all()
            } else {
                self.request_start(ui.ctx())
            }
        }
    }
}
