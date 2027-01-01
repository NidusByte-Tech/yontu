use super::kit::*;
use super::{
    App,
    media::{Details, Update},
};
use eframe::egui::*;
use std::{path::PathBuf, time::Instant};
use yontu_core::i18n::Message as Msg;
use yontu_core::{Decoder, JobSpec, Profile, edit::Edit};
use yontu_queue::Control;

#[derive(Debug, PartialEq)]
pub enum State {
    Reading,
    Invalid(String),
    Ready,
    Waiting,
    Running,
    Failed(String),
    Cancelled,
    Done(PathBuf, u64),
}
use State::*;
pub struct Row {
    pub id: u64,
    pub path: PathBuf,
    pub details: Option<Details>,
    pub state: State,
    /// The user agreed to lose the listed content for this batch.
    pub allow_loss: bool,
    pub edit: Edit,
}
impl Row {
    fn status(&self) -> String {
        match &self.state {
            Reading => Msg::Reading.text().into(),
            Ready => Msg::Ready.text().into(),
            Waiting => Msg::Waiting.text().into(),
            Running => Msg::Processing.text().into(),
            Invalid(e) | Failed(e) => format!("{} · {e}", Msg::Error.text()),
            Cancelled => Msg::Cancelled.text().into(),
            Done(_, bytes) => {
                let size = *bytes as f64 / 1e6;
                let mut s = format!("{} · {size:.2} MB", Msg::Done.text());
                if let Some(d) = &self.details
                    && d.bytes > 0
                {
                    let delta = (*bytes as f64 / d.bytes as f64 - 1.) * 100.;
                    s.push_str(&format!(" ({delta:+.1}%)"));
                }
                s
            }
        }
    }
}
fn open_folder(path: PathBuf) {
    std::thread::spawn(move || {
        let Some(dir) = path.parent() else { return };
        #[cfg(windows)]
        let mut cmd = std::process::Command::new(
            std::path::PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_default())
                .join("explorer.exe"),
        );
        #[cfg(target_os = "macos")]
        let mut cmd = std::process::Command::new("/usr/bin/open");
        #[cfg(all(unix, not(target_os = "macos")))]
        let mut cmd = std::process::Command::new("xdg-open");
        let _ = cmd.arg(dir).status();
    });
}
#[derive(Clone, Copy)]
enum Action {
    Remove,
    Up,
    Down,
    Retry,
    Edit,
    Cancel,
}
fn move_to(rows: &mut [Row], i: usize, up: bool) {
    let eligible = |n: &usize| rows[*n].state == rows[i].state;
    let dest = if up {
        (0..i).rev().find(eligible)
    } else {
        (i + 1..rows.len()).find(eligible)
    };
    if let Some(j) = dest {
        rows.swap(i, j);
    }
}
impl App {
    pub fn poll(&mut self, ctx: &Context) {
        for _ in 0..32 {
            let Ok(update) = self.library.updates.try_recv() else {
                break;
            };
            match update {
                Update::File(path) => {
                    if !self.rows.iter().any(|r| r.path == path) {
                        self.next_id += 1;
                        self.library.analyze(self.next_id, path.clone());
                        self.rows.push(Row {
                            id: self.next_id,
                            path,
                            details: None,
                            state: Reading,
                            allow_loss: false,
                            edit: Edit::default(),
                        });
                    }
                }
                Update::Info(id, result) => {
                    if let Some(r) = self.rows.iter_mut().find(|r| r.id == id) {
                        match result {
                            Ok(d) => {
                                r.details = Some(d);
                                r.state = Ready
                            }
                            Err(e) => r.state = Invalid(e),
                        }
                    }
                }
                Update::End => self.library.pending -= 1,
                Update::Error(e) => self.library.warning = Some(e),
            }
        }
        if self.library.pending > 0 || self.rows.iter().any(|r| r.state == Reading) {
            ctx.request_repaint_after(std::time::Duration::from_millis(120));
        }
        if let Some(rx) = &self.rx {
            let event = match rx.try_recv() {
                Ok(v) => Some(v),
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self
                    .rows
                    .iter()
                    .find(|r| r.state == Running)
                    .map(|r| (r.id, Err(Msg::Stopped.text().into()))),
                _ => None,
            };
            if let Some((id, res)) = event {
                if let Some(row) = self.rows.iter_mut().find(|r| r.id == id) {
                    row.state = match res {
                        Ok((path, size)) => {
                            self.done = Some((Instant::now(), self.compress));
                            Done(path, size)
                        }
                        Err(_) if self.control.cancelled() => Cancelled,
                        Err(e) => Failed(e),
                    };
                }
                self.rx = None;
            }
        }
        if !self.rows.iter().any(|r| r.state == Waiting) {
            self.paused = false;
        }
        if self.rx.is_none()
            && !self.paused
            && !self.closing
            && let Some(row) = self.rows.iter_mut().find(|r| r.state == Waiting)
        {
            row.state = Running;
            self.control = Control::default();
            let job = JobSpec {
                source: row.path.clone(),
                out_dir: self.directory.clone(),
                compress: self.compress,
                target: self.target,
                copy_only: false,
                allow_loss: row.allow_loss,
                edit: row.edit,
                decoder: if !self.compress {
                    Decoder::Cpu
                } else if matches!(self.profile, Profile::Custom(_)) {
                    self.decoder
                } else {
                    Decoder::Auto
                },
                profile: if self.compress {
                    self.profile
                } else {
                    Profile::Balanced
                },
            };
            let ctx = ctx.clone();
            self.rx = Some(yontu_queue::start_one(
                row.id,
                job,
                self.control.clone(),
                move || ctx.request_repaint(),
            ));
        }
    }
    /// Content this row would lose with the current output settings.
    pub fn losses(&self, row: &Row) -> Vec<String> {
        row.details.as_ref().map_or_else(Vec::new, |d| {
            yontu_core::losses(
                &d.media,
                &row.path,
                self.target,
                self.compress,
                self.profile,
                &row.edit,
            )
        })
    }
    /// Queues ready rows. Rows that would lose content wait unless they are approved.
    pub fn start_batch(&mut self, ctx: &Context, approved: &[u64]) {
        let blocked: Vec<_> = self
            .rows
            .iter()
            .filter(|r| !approved.contains(&r.id) && !self.losses(r).is_empty())
            .map(|r| r.id)
            .collect();
        self.done = None;
        self.paused = false;
        for row in &mut self.rows {
            row.allow_loss = approved.contains(&row.id);
            if row.state == Ready && !blocked.contains(&row.id) {
                row.state = Waiting;
            }
        }
        ctx.request_repaint();
    }
    pub fn cancel_all(&mut self) {
        for r in &mut self.rows {
            if r.state == Waiting {
                r.state = Cancelled;
            }
        }
        self.paused = false;
        self.control.cancel();
    }
    pub fn busy(&self) -> bool {
        self.rx.is_some() || self.rows.iter().any(|r| r.state == Waiting)
    }
    pub fn list(&mut self, ui: &mut Ui, pal: Palette) {
        let mut action = None;
        let p = ui.painter().clone();
        icon(&p, pos2(28., 323.), "list", pal.copper);
        let title = Msg::Queue.text();
        let end = p.text(
            pos2(43., 323.),
            Align2::LEFT_CENTER,
            title,
            font(&p, 14., true),
            pal.ink,
        );
        text(
            &p,
            rect(end.right() + 8., 312., 50., 22.),
            &self.rows.len().to_string(),
            12.,
            pal.muted,
            false,
        );
        let waiting = self.rows.iter().any(|r| r.state == Waiting);
        if waiting {
            let label = if self.paused { Msg::Resume } else { Msg::Pause }.text();
            if hit(ui, rect(174., 307., 153., 32.), "pause", label).clicked() {
                self.paused = !self.paused;
                ui.ctx().request_repaint();
            }
            center(&p, pos2(250., 323.), label, 12., pal.ink, true);
        }
        if !self.rows.is_empty() {
            let menu = button(ui, rect(361., 308., 28., 30.), "more", "", pal, false)
                .on_hover_text(Msg::Options.text());
            let id = menu.id.with("queue-menu");
            if menu.clicked() {
                ui.memory_mut(|m| m.toggle_popup(id));
            }
            let mut anchor = menu.clone();
            anchor.rect = rect(179., 308., 210., 30.);
            popup_above_or_below_widget(
                ui,
                id,
                &anchor,
                AboveOrBelow::Above,
                PopupCloseBehavior::CloseOnClick,
                |ui| {
                    if ui.button(Msg::Clear.text()).clicked() {
                        self.rows.retain(|r| !matches!(r.state, Done(..)));
                    }
                    if ui.button(Msg::Requeue.text()).clicked() {
                        let busy = self.busy();
                        for r in &mut self.rows {
                            if matches!(r.state, Failed(_) | Cancelled) {
                                r.state = if busy { Waiting } else { Ready };
                            }
                        }
                    }
                },
            );
            let clear = if self.busy() {
                Msg::Clear
            } else {
                Msg::ClearAll
            };
            let response = hit(ui, rect(390., 308., 79., 30.), "clear", clear.text());
            if response.clicked() {
                if self.busy() {
                    self.rows.retain(|r| !matches!(r.state, Done(..)))
                } else {
                    self.rows.clear()
                }
            }
            center(
                &p,
                pos2(429., 323.),
                Msg::ClearAll.text(),
                12.,
                if response.hovered() {
                    pal.ink
                } else {
                    pal.muted
                },
                true,
            );
        }
        if self.rows.is_empty() {
            text(
                &p,
                rect(20., 347., 400., 24.),
                Msg::EmptyQueue.text(),
                12.,
                pal.muted,
                false,
            );
            return;
        }
        ui.scope_builder(
            UiBuilder::new().max_rect(rect(20., 344., 449., 130.)),
            |ui| {
                ui.spacing_mut().item_spacing.y = 0.;
                ScrollArea::vertical()
                    .max_height(130.)
                    .id_salt("jobs")
                    .show_rows(ui, 63., self.rows.len(), |ui, range| {
                        for i in range {
                            let row = &self.rows[i];
                            let (area, _) = ui.allocate_exact_size(
                                vec2(ui.available_width(), 63.),
                                Sense::hover(),
                            );
                            let p = ui.painter().clone();
                            let y = area.top();
                            let x = area.right();
                            p.hline(area.x_range(), y + 0.5, Stroke::new(1.0_f32, pal.line));
                            p.rect_filled(rect(20., y + 11., 36., 40.), 9, pal.surface);
                            icon(&p, pos2(38., y + 31.), "video", pal.muted);
                            let status = row.status();
                            let filename =
                                row.path.file_name().unwrap_or_default().to_string_lossy();
                            let info = row.details.as_ref().map(|d| d.text.as_str()).unwrap_or("");
                            let details = if let Done(path, _) = &row.state {
                                format!("{} · {}", status, path.display())
                            } else {
                                status.clone()
                            };
                            let main = rect(63., y + 4., x - 63. - 166., 53.);
                            let response =
                                hit(ui, main, ("job", row.id), &filename).on_hover_ui(|ui| {
                                    let mut tip =
                                        format!("{}\n{info}\n{details}", row.path.display());
                                    let changes = row.edit.summary();
                                    if !changes.is_empty() {
                                        tip.push_str(&format!("\n{changes}"));
                                    }
                                    if matches!(row.state, Ready | Waiting) {
                                        let lost = self.losses(row);
                                        if !lost.is_empty() {
                                            tip.push_str(&format!(
                                                "\n{}\n{}",
                                                Msg::LossTitle.text(),
                                                lost.join("\n")
                                            ));
                                        }
                                    }
                                    ui.label(tip);
                                });
                            text(
                                &p,
                                rect(63., y + 10., main.width(), 21.),
                                &filename,
                                13.,
                                pal.ink,
                                true,
                            );
                            let progress = if row.state == Running {
                                self.control.progress()
                            } else {
                                None
                            };
                            let changes = row.edit.summary();
                            let summary = row.details.as_ref().map_or("", |d| d.summary.as_str());
                            let ready = if changes.is_empty() {
                                summary.to_owned()
                            } else {
                                format!("{changes} · {summary}")
                            };
                            let second = match &row.state {
                                Failed(_) | Invalid(_) | Done(..) => status.as_str(),
                                Running => progress.as_ref().map_or("", |p| p.text.as_str()),
                                _ => ready.as_str(),
                            };
                            text(
                                &p,
                                rect(63., y + 31., main.width(), 20.),
                                second,
                                12.,
                                pal.muted,
                                false,
                            );
                            if row.state == Running {
                                if let Some(progress) = progress {
                                    if let Some(v) = progress.fraction {
                                        let bar = rect(63., y + 53., main.width(), 3.);
                                        p.rect_filled(bar, 2, pal.line);
                                        p.rect_filled(
                                            bar.with_max_x(bar.left() + v * bar.width()),
                                            2,
                                            pal.copper,
                                        );
                                    }
                                    let label = progress
                                        .fraction
                                        .map(|v| format!("{:.0}%", 100. * v))
                                        .unwrap_or_else(|| Msg::Processing.text().into());
                                    text(
                                        &p,
                                        rect(x - 124., y + 19., 85., 24.),
                                        &label,
                                        12.,
                                        pal.ink,
                                        false,
                                    );
                                    response.on_hover_text(format!(
                                        "{} {}",
                                        progress.text,
                                        self.control.message()
                                    ));
                                }
                            } else {
                                let short = match row.state {
                                    Done(..) => Msg::Done.text(),
                                    Failed(_) | Invalid(_) => Msg::Error.text(),
                                    Reading => "…",
                                    _ => &status,
                                };
                                let width = p
                                    .layout_no_wrap(short.into(), font(&p, 12., false), pal.ink)
                                    .size()
                                    .x
                                    .min(65.);
                                let left = x - 38. - width;
                                p.circle_filled(pos2(left - 8., y + 31.), 3., pal.copper);
                                text(
                                    &p,
                                    rect(left, y + 19., width + 3., 24.),
                                    short,
                                    12.,
                                    pal.ink,
                                    false,
                                );
                            }
                            ui.push_id(row.id, |ui| {
                                let tool = |ui: &mut Ui, offset: f32, key: &str, msg: Msg| {
                                    let b = rect(x - offset, y + 17., 24., 28.);
                                    let r = hit(ui, b, key, msg.text()).on_hover_text(msg.text());
                                    if r.hovered() {
                                        p.rect_filled(b, 6, pal.line);
                                    }
                                    let on = key == "edit" && row.edit != Edit::default();
                                    icon(
                                        &p,
                                        b.center(),
                                        key,
                                        if on { pal.copper } else { pal.muted },
                                    );
                                    r.clicked()
                                };
                                if row.state == Running {
                                    if tool(ui, 26., "close", Msg::CancelJob) {
                                        action = Some((i, Action::Cancel));
                                    }
                                } else {
                                    if tool(ui, 26., "close", Msg::Remove) {
                                        action = Some((i, Action::Remove));
                                    }
                                    if matches!(row.state, Ready | Failed(_) | Cancelled | Done(..))
                                        && tool(ui, 164., "edit", Msg::Edit)
                                    {
                                        action = Some((i, Action::Edit));
                                    }
                                    if matches!(row.state, Waiting | Ready) && self.rows.len() > 1 {
                                        if tool(ui, 140., "up", Msg::Up) {
                                            action = Some((i, Action::Up));
                                        }
                                        if tool(ui, 116., "down", Msg::Down) {
                                            action = Some((i, Action::Down));
                                        }
                                    }
                                    if matches!(
                                        row.state,
                                        Failed(_) | Invalid(_) | Cancelled | Done(..)
                                    ) && tool(ui, 116., "retry", Msg::Retry)
                                    {
                                        action = Some((i, Action::Retry));
                                    }
                                    if let Done(path, _) = &row.state
                                        && tool(ui, 140., "open", Msg::OpenFolder)
                                    {
                                        open_folder(path.clone());
                                    }
                                }
                            });
                        }
                    });
            },
        );
        if let Some((i, action)) = action {
            match action {
                Action::Remove => {
                    self.rows.remove(i);
                }
                Action::Up | Action::Down => {
                    move_to(&mut self.rows, i, matches!(action, Action::Up))
                }
                Action::Retry => {
                    let busy = self.busy();
                    let row = &mut self.rows[i];
                    if matches!(row.state, Invalid(_)) {
                        row.state = Reading;
                        self.library.analyze(row.id, row.path.clone());
                    } else {
                        row.state = if busy { Waiting } else { Ready };
                    }
                }
                Action::Edit => self.open_editor(i),
                Action::Cancel => self.control.cancel(),
            }
            ui.ctx().request_repaint();
        }
    }
}
#[test]
fn reorder() {
    let mut rows: Vec<_> = [Waiting, Running, Waiting]
        .into_iter()
        .enumerate()
        .map(|(id, state)| Row {
            id: id as u64,
            path: PathBuf::new(),
            details: None,
            state,
            allow_loss: false,
            edit: Edit::default(),
        })
        .collect();
    move_to(&mut rows, 2, true);
    assert_eq!(rows.iter().map(|r| r.id).collect::<Vec<_>>(), [2, 1, 0]);
    assert_eq!(rows[1].state, Running);
}
