//! Single-window desktop host. Only the interface uses a CPU surface.
mod paint;
use super::{App, egui};
use std::{num::NonZeroU32, sync::Arc, time::Instant};
use winit::{
    application::ApplicationHandler,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    window::{Window, WindowId},
};

type Error = Box<dyn std::error::Error>;

#[test]
#[ignore = "release rendering benchmark"]
fn render_cost() {
    for scale in [1., 1.5, 2.] {
        let ctx = egui::Context::default();
        let mut app = App::new(&ctx);
        let mut painter = paint::Painter::default();
        let width = (760. * scale) as usize;
        let mut pixels = vec![0; width * (517_f32 * scale).ceil() as usize];
        let mut samples = vec![];
        for i in 0..65 {
            let mut input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(760., 517.),
                )),
                time: Some(i as f64 / 60.),
                ..Default::default()
            };
            input
                .viewports
                .get_mut(&egui::ViewportId::ROOT)
                .unwrap()
                .native_pixels_per_point = Some(scale);
            let x = if i % 30 < 15 { 120. } else { 520. };
            input
                .events
                .push(egui::Event::PointerMoved(egui::pos2(x, 170.)));
            let start = Instant::now();
            let output = ctx.run(input, |ctx| app.render(ctx));
            painter.update(&output.textures_delta);
            let meshes = ctx.tessellate(output.shapes, output.pixels_per_point);
            painter.draw(&mut pixels, width, output.pixels_per_point, &meshes);
            painter.free(&output.textures_delta);
            std::hint::black_box(&pixels);
            if i >= 5 {
                samples.push(start.elapsed().as_micros());
            }
        }
        samples.sort();
        println!(
            "Scale {scale}, render median {} us, p95 {} us",
            samples[30], samples[56]
        );
    }
}

pub fn run(viewport: egui::ViewportBuilder) -> Result<(), Error> {
    let events = EventLoop::<Instant>::with_user_event().build()?;
    let proxy = events.create_proxy();
    let ctx = egui::Context::default();
    ctx.set_request_repaint_callback(move |request| {
        if let Some(at) = Instant::now().checked_add(request.delay) {
            let _ = proxy.send_event(at);
        }
    });
    let mut host = Host {
        ctx,
        viewport,
        view: None,
        wake: None,
        error: None,
    };
    events.run_app(&mut host)?;
    host.error.map_or(Ok(()), Err)
}

struct Host {
    ctx: egui::Context,
    viewport: egui::ViewportBuilder,
    view: Option<View>,
    wake: Option<Instant>,
    error: Option<Error>,
}

struct View {
    window: Arc<Window>,
    surface: softbuffer::Surface<Arc<Window>, Arc<Window>>,
    input: egui_winit::State,
    app: App,
    painter: paint::Painter,
    closing: bool,
}

impl View {
    fn new(host: &Host, events: &ActiveEventLoop) -> Result<Self, Error> {
        let ctx = &host.ctx;
        let window = Arc::new(egui_winit::create_window(ctx, events, &host.viewport)?);
        let display = softbuffer::Context::new(window.clone())?;
        let surface = softbuffer::Surface::new(&display, window.clone())?;
        let input = egui_winit::State::new(
            ctx.clone(),
            egui::ViewportId::ROOT,
            events,
            Some(window.scale_factor() as f32),
            window.theme(),
            None,
        );
        window.request_redraw();
        let mut app = App::new(ctx);
        app.updates.start(ctx.clone());
        Ok(Self {
            window,
            surface,
            input,
            app,
            painter: Default::default(),
            closing: false,
        })
    }

    fn draw(&mut self, ctx: &egui::Context, events: &ActiveEventLoop) -> Result<(), Error> {
        let size = self.window.inner_size();
        let mut input = self.input.take_egui_input(&self.window);
        let info = input.viewports.entry(egui::ViewportId::ROOT).or_default();
        egui_winit::update_viewport_info(info, ctx, &self.window, ctx.cumulative_pass_nr() == 0);
        if self.closing {
            info.events.push(egui::ViewportEvent::Close);
        }
        let output = ctx.run(input, |ctx| self.app.frame(ctx));
        self.input
            .handle_platform_output(&self.window, output.platform_output);
        for command in &output.viewport_output[&egui::ViewportId::ROOT].commands {
            match command {
                egui::ViewportCommand::CancelClose => self.closing = false,
                egui::ViewportCommand::Close => self.closing = true,
                _ => {}
            }
        }
        if self.closing {
            events.exit();
            return Ok(());
        }
        self.painter.update(&output.textures_delta);
        if let (Some(w), Some(h)) = (NonZeroU32::new(size.width), NonZeroU32::new(size.height)) {
            self.surface.resize(w, h)?;
            let mut pixels = self.surface.buffer_mut()?;
            let scale = output.pixels_per_point;
            let meshes = ctx.tessellate(output.shapes, scale);
            self.painter
                .draw(&mut pixels, size.width as usize, scale, &meshes);
            self.window.pre_present_notify();
            pixels.present()?;
        }
        self.painter.free(&output.textures_delta);
        Ok(())
    }
}

impl ApplicationHandler<Instant> for Host {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if self.view.is_none() {
            match View::new(self, events) {
                Ok(view) => self.view = Some(view),
                Err(e) => {
                    self.error = Some(e);
                    events.exit();
                }
            }
        }
    }
    fn user_event(&mut self, _: &ActiveEventLoop, at: Instant) {
        self.wake = Some(self.wake.map_or(at, |old| old.min(at)));
    }
    fn about_to_wait(&mut self, events: &ActiveEventLoop) {
        if let Some(at) = self.wake {
            if at > Instant::now() {
                events.set_control_flow(ControlFlow::WaitUntil(at));
                return;
            }
            self.wake = None;
            if let Some(view) = &self.view {
                view.window.request_redraw();
            }
        }
        events.set_control_flow(ControlFlow::Wait);
    }
    fn window_event(&mut self, events: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some(view) = &mut self.view else { return };
        if matches!(event, WindowEvent::CloseRequested) {
            view.closing = true;
        }
        let response = view.input.on_window_event(&view.window, &event);
        if matches!(event, WindowEvent::RedrawRequested) || view.closing {
            if let Err(e) = view.draw(&self.ctx, events) {
                self.error = Some(e);
                events.exit();
            }
        } else if response.repaint {
            view.window.request_redraw();
        }
    }
}
