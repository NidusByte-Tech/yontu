//! Asks before a batch drops streams or chapters the target format cannot keep.
use super::{App, kit::*};
use eframe::egui::{self, *};
use yontu_core::i18n::Message as Msg;

const WIDTH: f32 = 440.;

impl App {
    /// Start button: ask first when any ready video would lose content.
    pub fn request_start(&mut self, ctx: &Context) {
        if self.ready_losses().is_empty() {
            self.start_batch(ctx, &[]);
        } else {
            self.confirm = true;
            ctx.request_repaint();
        }
    }
    /// Ready rows that would lose content with the current output settings.
    fn ready_losses(&self) -> Vec<(u64, String, Vec<String>)> {
        self.rows
            .iter()
            .filter(|r| r.state == super::jobs::State::Ready)
            .filter_map(|r| {
                let lost = self.losses(r);
                let name = r.path.file_name().unwrap_or_default().to_string_lossy();
                (!lost.is_empty()).then(|| (r.id, name.into_owned(), lost))
            })
            .collect()
    }
    pub fn loss_dialog(&mut self, ctx: &Context, pal: Palette) {
        let list = self.ready_losses();
        if list.is_empty() {
            self.confirm = false;
            return;
        }
        let ready = self
            .rows
            .iter()
            .filter(|r| r.state == super::jobs::State::Ready)
            .count();
        let modal = Modal::new(Id::new("loss"))
            .frame(
                egui::Frame::new()
                    .fill(pal.surface)
                    .corner_radius(16)
                    .inner_margin(22),
            )
            .show(ctx, |ui| {
                ui.set_width(WIDTH);
                ui.spacing_mut().item_spacing.y = 6.;
                let label = |ui: &mut Ui, s: &str, size, bold, color| {
                    let id = font(ui.painter(), size, bold);
                    ui.add(Label::new(RichText::new(s).font(id).color(color)).wrap());
                };
                let (head, _) = ui.allocate_exact_size(vec2(WIDTH, 26.), Sense::hover());
                text(
                    ui.painter(),
                    head.with_max_x(head.right() - 40.),
                    Msg::LossTitle.text(),
                    17.,
                    pal.ink,
                    true,
                );
                let corner =
                    Rect::from_min_size(pos2(head.right() - 30., head.top() - 3.), vec2(32., 32.));
                let close = button(ui, corner, "close", "", pal, false)
                    .on_hover_text(Msg::Close.text())
                    .clicked();
                label(ui, Msg::LossHint.text(), 12., false, pal.muted);
                ui.add_space(4.);
                ScrollArea::vertical().max_height(230.).show(ui, |ui| {
                    ui.set_width(WIDTH);
                    for (_, name, lost) in &list {
                        label(ui, name, 13., true, pal.ink);
                        for line in lost {
                            label(ui, line, 12., false, pal.muted);
                        }
                        ui.add_space(6.);
                    }
                });
                ui.add_space(4.);
                let (row, _) = ui.allocate_exact_size(vec2(WIDTH, 36.), Sense::hover());
                // Skipping only makes sense when other videos can still run.
                let others = ready > list.len();
                let half = row.with_max_x(row.center().x - 4.);
                let skip =
                    others && button(ui, half, "close", Msg::LossSkip.text(), pal, false).clicked();
                let go = if others {
                    row.with_min_x(row.center().x + 4.)
                } else {
                    row
                };
                let accept = button(ui, go, "right", Msg::LossContinue.text(), pal, true).clicked();
                (close, skip, accept)
            });
        let (close, skip, accept) = modal.inner;
        if accept || skip {
            let approved: Vec<_> = list.iter().filter(|_| accept).map(|l| l.0).collect();
            self.start_batch(ctx, &approved);
        }
        if accept || skip || close || modal.should_close() {
            self.confirm = false;
        }
    }
}
