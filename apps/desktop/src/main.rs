#![cfg_attr(windows, windows_subsystem = "windows")]
mod advanced;
mod editor;
#[cfg(test)]
mod integration;
mod jobs;
mod kit;
mod loss;
mod media;
mod output;
mod settings;
mod shell;
mod software_ui;
mod updates;
use eframe::egui::{self, *};
use std::{path::PathBuf, sync::mpsc::Receiver, time::Instant};
use yontu_core::Profile;

use yontu_queue::Control;
use yontu_queue::JobResult;
const PAPER: Color32 = Color32::from_rgb(240, 236, 228);
const INK: Color32 = Color32::from_rgb(32, 36, 40);
const COPPER: Color32 = Color32::from_rgb(187, 107, 69);
fn main() -> Result<(), Box<dyn std::error::Error>> {
    #[cfg(yontu_brand)]
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../../../assets/brand/yontu.ico"))
        .unwrap();
    let viewport = ViewportBuilder::default()
        .with_title("Yontu")
        .with_inner_size([760., 517.])
        .with_resizable(false)
        .with_maximize_button(false);
    #[cfg(yontu_brand)]
    let viewport = viewport.with_icon(icon);
    if std::env::var("YONTU_RENDERER").as_deref() != Ok("gl") {
        return software_ui::run(viewport);
    }
    eframe::run_native(
        "Yontu",
        eframe::NativeOptions {
            viewport,
            ..Default::default()
        },
        Box::new(|cc| {
            let mut app = App::new(&cc.egui_ctx);
            app.updates.start(cc.egui_ctx.clone());
            Ok(Box::new(app))
        }),
    )?;
    Ok(())
}
impl App {
    /// The YONTU wordmark for the current theme.
    fn logo(&self, ui: &Ui) -> TextureId {
        self.art(ui, 0)
    }
    /// The NidusByte mark for the current theme.
    fn studio(&self, ui: &Ui) -> TextureId {
        self.art(ui, 2)
    }
    fn art(&self, ui: &Ui, base: usize) -> TextureId {
        // Light artwork uses dark ink; dark mode needs the light variant.
        let index = base + usize::from(ui.visuals().dark_mode);
        self.logos[index]
            .get_or_init(|| {
                let (data, size) = [
                    (
                        include_bytes!(concat!(env!("OUT_DIR"), "/acik.rgba")).as_slice(),
                        [720, 240],
                    ),
                    (
                        include_bytes!(concat!(env!("OUT_DIR"), "/koyu.rgba")).as_slice(),
                        [720, 240],
                    ),
                    (
                        include_bytes!(concat!(env!("OUT_DIR"), "/nidusbyte-acik.rgba")).as_slice(),
                        [150, 100],
                    ),
                    (
                        include_bytes!(concat!(env!("OUT_DIR"), "/nidusbyte-koyu.rgba")).as_slice(),
                        [150, 100],
                    ),
                ][index];
                ui.ctx().load_texture(
                    "logo",
                    ColorImage::from_rgba_unmultiplied(
                        if data.len() == 4 { [1, 1] } else { size },
                        data,
                    ),
                    Default::default(),
                )
            })
            .id()
    }
    fn new(ctx: &Context) -> Self {
        kit::fonts(ctx);
        let store = settings::Store::load(ctx.clone());
        let prefs = store.last.clone();
        Self {
            store,
            updates: updates::Manager::new(),
            theme: prefs.theme.clone(),
            about: false,
            confirm: false,
            editor: None,
            language: prefs.language.clone(),
            directory: prefs.directory.clone(),
            library: media::Library::new(ctx.clone()),
            paused: false,
            next_id: 0,
            logos: Default::default(),
            rows: vec![],
            compress: prefs.compress,
            profile: prefs.profile,
            panel: Default::default(),
            decoder: prefs.decoder,
            control: Control::default(),
            closing: false,
            target: prefs.target(),
            rx: None,

            done: None,
        }
    }
}
struct App {
    logos: [std::sync::OnceLock<TextureHandle>; 4],
    rows: Vec<jobs::Row>,
    store: settings::Store,
    updates: updates::Manager,
    theme: String,
    about: bool,
    confirm: bool,
    editor: Option<editor::Editor>,
    language: Option<String>,
    directory: Option<PathBuf>,
    library: media::Library,
    paused: bool,
    next_id: u64,
    compress: bool,
    profile: Profile,
    panel: advanced::Panel,
    decoder: yontu_core::Decoder,
    control: Control,
    closing: bool,
    target: yontu_core::Target,
    rx: Option<Receiver<JobResult>>,

    done: Option<(Instant, bool)>,
}
fn finish(p: &Painter, c: Pos2, zip: bool, t: f32, ink: Color32) {
    let k = 1. - (1. - t.min(1.)).powi(3);
    let line = |a: Vec2, b: Vec2| p.line_segment([c + a, c + b], Stroke::new(2.0_f32, ink));
    if zip {
        for side in [-4., 4.] {
            line(vec2(side, -10.), vec2(side, 10.));
        }
        for y in [-3., 2., 7.] {
            line(vec2(-4., y), vec2(4., y));
        }
        p.rect_filled(
            Rect::from_center_size(c + vec2(0., 6. - 14. * k), vec2(10., 7.)),
            2,
            ink,
        );
    } else {
        p.rect_stroke(
            Rect::from_min_size(c + vec2(-10., -3.), vec2(20., 13.)),
            2,
            Stroke::new(2.0_f32, ink),
            StrokeKind::Middle,
        );
        line(vec2(-10., 2.), vec2(10., 2.));
        let u = Vec2::angled(-0.45 * (1. - k));
        let a = vec2(-10., -4.);
        line(a, a + u * 20.);
        for i in [4., 10., 16.] {
            let b = a + u * i;
            line(b, b - vec2(2., 3.));
        }
    }
}
impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.frame(ctx);
    }
}
impl App {
    fn frame(&mut self, ctx: &Context) {
        self.render(ctx);
        #[cfg(feature = "benchmark")]
        if let Some(marker) = std::env::var_os("YONTU_BENCH_READY") {
            match ctx.cumulative_pass_nr() {
                0 => ctx.request_repaint(),
                1 => {
                    let _ = std::fs::File::create_new(marker);
                }
                _ => {}
            }
        }
    }
}
impl App {
    fn render(&mut self, ctx: &Context) {
        let dark = ctx.style().visuals.dark_mode;
        let pal = kit::Palette::new(dark);
        pal.apply(ctx);
        self.poll(ctx);
        self.updates.poll();
        let busy = self.busy();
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
                self.cancel_all();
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
            .frame(egui::Frame::new().fill(pal.bg))
            .show(ctx, |ui| {
                if self.about || self.confirm || self.editor.is_some() || self.panel.open {
                    ui.disable();
                }
                self.shell(ui, pal, drag, &mut files);
            });
        if self.about {
            self.about_dialog(ctx, pal);
        }
        if self.confirm {
            self.loss_dialog(ctx, pal);
        }
        self.edit_dialog(ctx, pal);
        let mut prefs = self.store.last.clone();
        prefs.theme = self.theme.clone();
        prefs.language = self.language.clone();
        prefs.compress = self.compress;
        prefs.profile = match self.profile {
            Profile::Custom(a) if a.validate(self.target).is_err() => Profile::Balanced,
            Profile::Size { .. } if !self.target.size_enabled() => Profile::Balanced,
            value => value,
        };
        prefs.format = self.target.ext.into();
        prefs.decoder = self.decoder;
        prefs.directory = self.directory.clone();
        self.store.update(prefs);
    }
}
