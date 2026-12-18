use eframe::egui::*;
use std::sync::mpsc::{Receiver, channel};
use yontu_core::i18n::Message as Msg;
use yontu_core::{Advanced, Backend, Rate, Target};
use yontu_queue::Device;

type Report = Result<Vec<Device>, String>;
#[derive(Default)]
pub struct Panel {
    pub open: bool,
    pending: Option<Receiver<Report>>,
    report: Option<Report>,
}
impl Panel {
    fn refresh(&mut self, ctx: &Context) {
        if self.report.is_none() && self.pending.is_none() {
            let (tx, rx) = channel();
            self.pending = Some(rx);
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                let _ = tx.send(yontu_queue::devices());
                ctx.request_repaint();
            });
        }
        if let Some(rx) = &self.pending
            && let Ok(report) = rx.try_recv()
        {
            self.report = Some(report);
            self.pending = None;
        }
    }
    pub fn decoders(
        &mut self,
        ctx: &Context,
        current: yontu_core::Decoder,
    ) -> Vec<yontu_core::Decoder> {
        use yontu_core::Decoder;
        self.refresh(ctx);
        let mut list = vec![Decoder::Auto, Decoder::Cpu];
        if let Some(Ok(devices)) = &self.report {
            for d in devices.iter().filter(|d| d.decode) {
                list.push(match d.backend {
                    Backend::Nvenc => Decoder::Nvdec,
                    Backend::Qsv => Decoder::Qsv,
                    Backend::Vaapi => Decoder::Vaapi,
                    Backend::VideoToolbox => Decoder::VideoToolbox,
                    _ => continue,
                });
            }
        }
        if !list.contains(&current) {
            list.push(current);
        }
        list
    }

    pub fn show(
        &mut self,
        ctx: &Context,
        a: &mut Advanced,
        target: Target,
        decoder: &mut yontu_core::Decoder,
    ) {
        if !self.open {
            return;
        }
        self.refresh(ctx);
        let mut done = false;
        Window::new(Msg::AdvancedTitle.text())
            .open(&mut self.open)
            .resizable(false)
            .max_height(430.)
            .vscroll(true)
            .collapsible(false)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_min_width(416.);
                Grid::new("advanced").spacing([24., 12.]).show(ui, |ui| {
                    ui.label(Msg::VideoCodec.text());
                    ui.horizontal(|ui| {
                        ui.selectable_value(&mut a.hevc, false, "H.264");
                        ui.add_enabled_ui(target.ext == "mkv", |ui| {
                            ui.selectable_value(&mut a.hevc, true, "HEVC")
                                .on_hover_text("MKV · CPU");
                        });
                    });
                    ui.end_row();
                    ui.label(Msg::RateControl.text());
                    ui.horizontal(|ui| {
                        if ui
                            .selectable_label(matches!(a.rate, Rate::Kbps(_)), Msg::Bitrate.text())
                            .clicked()
                            && !matches!(a.rate, Rate::Kbps(_))
                        {
                            a.rate = Rate::Kbps(4000)
                        }
                        if ui
                            .selectable_label(
                                matches!(a.rate, Rate::Crf(_)),
                                Msg::QualityMode.text(),
                            )
                            .clicked()
                            && !matches!(a.rate, Rate::Crf(_))
                        {
                            a.rate = Rate::Crf(if a.hevc { 28 } else { 23 })
                        }
                        match &mut a.rate {
                            Rate::Crf(q) => ui.add(DragValue::new(q).range(0..=51).prefix("CRF ")),
                            Rate::Kbps(k) => ui.add(
                                DragValue::new(k)
                                    .range(32..=200000)
                                    .speed(25)
                                    .suffix(Msg::Kbps.text()),
                            ),
                        };
                    });
                    ui.end_row();
                    ui.label(Msg::Encoder.text());
                    let gpu = !a.hevc && matches!(a.rate, Rate::Kbps(_));
                    if !gpu {
                        a.backend = Backend::Cpu;
                    }
                    ui.add_enabled_ui(gpu, |ui| {
                        ComboBox::from_id_salt("backend")
                            .selected_text(a.backend.name())
                            .show_ui(ui, |ui| {
                                for b in [Backend::Auto, Backend::Cpu] {
                                    ui.selectable_value(&mut a.backend, b, b.name());
                                }
                                if let Some(Ok(devices)) = &self.report {
                                    for d in devices.iter().filter(|d| d.encode) {
                                        ui.selectable_value(
                                            &mut a.backend,
                                            d.backend,
                                            d.backend.name(),
                                        );
                                    }
                                }
                            });
                    });
                    ui.end_row();
                    ui.label(Msg::Decoder.text());
                    use yontu_core::Decoder;
                    ComboBox::from_id_salt("decoder")
                        .selected_text(decoder.name())
                        .show_ui(ui, |ui| {
                            for d in [Decoder::Auto, Decoder::Cpu] {
                                ui.selectable_value(decoder, d, d.name());
                            }
                            if let Some(Ok(devices)) = &self.report {
                                for device in devices.iter().filter(|d| d.decode) {
                                    let d = match device.backend {
                                        Backend::Nvenc => Decoder::Nvdec,
                                        Backend::Qsv => Decoder::Qsv,
                                        Backend::Vaapi => Decoder::Vaapi,
                                        Backend::VideoToolbox => Decoder::VideoToolbox,
                                        _ => continue,
                                    };
                                    ui.selectable_value(decoder, d, d.name());
                                }
                            }
                        });
                    ui.end_row();
                    ui.label(Msg::Height.text());
                    ComboBox::from_id_salt("height")
                        .selected_text(height(a.max_height))
                        .show_ui(ui, |ui| {
                            for h in [0, 360, 480, 720, 1080, 1440, 2160] {
                                ui.selectable_value(&mut a.max_height, h, height(h));
                            }
                        });
                    ui.end_row();
                    ui.label(Msg::Fps.text());
                    ui.horizontal(|ui| {
                        ui.add(DragValue::new(&mut a.fps).range(0..=240).suffix(" FPS"));
                        ui.weak(Msg::ZeroSource.text());
                    });
                    ui.end_row();
                    ui.label(Msg::Audio.text());
                    ComboBox::from_id_salt("audio")
                        .selected_text(audio(a.audio_kbps))
                        .show_ui(ui, |ui| {
                            for k in [0, 64, 96, 128, 160, 192, 256, 320] {
                                ui.selectable_value(&mut a.audio_kbps, k, audio(k));
                            }
                        });
                    ui.end_row();
                    ui.label(Msg::Threads.text());
                    ui.horizontal(|ui| {
                        ui.add(DragValue::new(&mut a.threads).range(0..=128));
                        ui.weak(Msg::ZeroAuto.text());
                    });
                    ui.end_row();
                });
                ui.add_space(10.);
                ui.separator();
                ui.strong(Msg::Hardware.text());
                match &self.report {
                    None => {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(Msg::Testing.text());
                        });
                    }
                    Some(Err(e)) => {
                        ui.label(e);
                    }
                    Some(Ok(devices)) => {
                        for d in devices {
                            ui.label(format!(
                                "{}   ·   {encode} {}   ·   {decode} {}",
                                d.backend.name(),
                                if d.encode {
                                    Msg::Yes.text()
                                } else {
                                    Msg::No.text()
                                },
                                if d.decode { Msg::Yes.text() } else { "—" },
                                encode = Msg::Encoding.text(),
                                decode = Msg::Decoding.text()
                            ));
                        }
                    }
                }
                ui.add_space(8.);
                ui.horizontal(|ui| {
                    if ui.button(Msg::Defaults.text()).clicked() {
                        *a = Advanced::default();
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        done = ui.button(Msg::Ok.text()).clicked();
                    });
                });
            });
        if done {
            self.open = false;
        }
    }
}
fn height(h: u16) -> String {
    if h == 0 {
        Msg::Source.text().into()
    } else {
        format!("{h}p")
    }
}
fn audio(k: u16) -> String {
    if k == 0 {
        Msg::AudioCopy.text().into()
    } else {
        format!("{k}{}", Msg::Kbps.text())
    }
}
