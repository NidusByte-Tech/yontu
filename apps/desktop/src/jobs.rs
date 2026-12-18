use super::{
    App,
    media::{Details, Update},
};
use eframe::egui::*;
use std::{path::PathBuf, time::Instant};
use yontu_core::{Decoder, JobSpec, Profile};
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
}
impl Row {
    fn status(&self) -> String {
        match &self.state {
            Reading => "Analiz ediliyor…".into(),
            Ready => "Hazır".into(),
            Waiting => "Bekliyor".into(),
            Running => "İşleniyor".into(),
            Invalid(e) | Failed(e) => format!("Hata · {e}"),
            Cancelled => "İptal edildi".into(),
            Done(_, bytes) => {
                let size = *bytes as f64 / 1e6;
                let mut s = format!("Tamamlandı · {size:.2} MB");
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
                    .map(|r| (r.id, Err("İşlem beklenmedik biçimde durdu".into()))),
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
    pub fn start_batch(&mut self, ctx: &Context) {
        self.done = None;
        self.paused = false;
        for row in &mut self.rows {
            if row.state == Ready {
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
    pub fn list(&mut self, ui: &mut Ui) {
        let mut action = None;
        let waiting = self.rows.iter().any(|r| r.state == Waiting);
        if let Some(w) = self.store.warning {
            ui.label(w);
        }
        if let Some(e) = &self.library.warning {
            ui.label(e);
        }
        if self.rows.is_empty() {
            return;
        }
        ui.horizontal(|ui| {
            ui.strong(format!("Kuyruk · {}", self.rows.len()));
            if waiting
                && ui
                    .small_button(if self.paused {
                        "Devam et"
                    } else {
                        "Sonraki işi beklet"
                    })
                    .clicked()
            {
                self.paused = !self.paused;
                ui.ctx().request_repaint();
            }
            if ui.small_button("Tamamlananları temizle").clicked() {
                self.rows.retain(|r| !matches!(r.state, Done(..)));
            }
            if self
                .rows
                .iter()
                .any(|r| matches!(r.state, Failed(_) | Cancelled))
                && ui.small_button("Yeniden sıraya al").clicked()
            {
                for r in &mut self.rows {
                    if matches!(r.state, Failed(_) | Cancelled) {
                        r.state = if waiting || self.rx.is_some() {
                            Waiting
                        } else {
                            Ready
                        };
                    }
                }
            }
        });
        let available = (ui.available_height() - 84.).max(82.);
        ScrollArea::vertical()
            .id_salt("queue")
            .max_height(available)
            .show_rows(ui, 82., self.rows.len(), |ui, range| {
                for i in range {
                    let row = &self.rows[i];
                    ui.push_id(row.id, |ui| {
                        ui.set_height(82.);
                        ui.separator();
                        ui.horizontal(|ui| {
                            let name = row.path.file_name().unwrap_or_default().to_string_lossy();
                            ui.allocate_ui_with_layout(
                                vec2((ui.available_width() - 245.).max(140.), 22.),
                                Layout::left_to_right(Align::Center),
                                |ui| {
                                    ui.add(Label::new(RichText::new(name).strong()).truncate())
                                        .on_hover_text(row.path.display().to_string());
                                },
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if row.state == Running {
                                    if ui.small_button("İşi iptal et").clicked() {
                                        action = Some((i, Action::Cancel));
                                    }
                                } else {
                                    if ui.small_button("Kaldır").clicked() {
                                        action = Some((i, Action::Remove));
                                    }
                                    if matches!(row.state, Ready | Waiting) {
                                        if ui
                                            .small_button("↓")
                                            .on_hover_text("Aşağı taşı")
                                            .clicked()
                                        {
                                            action = Some((i, Action::Down));
                                        }
                                        if ui
                                            .small_button("↑")
                                            .on_hover_text("Yukarı taşı")
                                            .clicked()
                                        {
                                            action = Some((i, Action::Up));
                                        }
                                    }
                                    if matches!(
                                        row.state,
                                        Invalid(_) | Failed(_) | Cancelled | Done(..)
                                    ) && ui.small_button("Yinele").clicked()
                                    {
                                        action = Some((i, Action::Retry));
                                    }
                                    if let Done(path, _) = &row.state
                                        && ui.small_button("Klasörü aç").clicked()
                                    {
                                        open_folder(path.clone());
                                    }
                                }
                            });
                        });
                        if let Some(d) = &row.details {
                            ui.add(Label::new(RichText::new(&d.text).small()).truncate())
                                .on_hover_text(&d.text);
                        }
                        if row.state == Running
                            && let Some(p) = self.control.progress()
                        {
                            ui.horizontal(|ui| {
                                if let Some(v) = p.fraction {
                                    ui.add(
                                        ProgressBar::new(v).desired_width(100.).show_percentage(),
                                    );
                                } else {
                                    ui.spinner();
                                }
                                let text = format!("{}  {}", p.text, self.control.message());
                                ui.add(Label::new(&text).truncate()).on_hover_text(text);
                            });
                        } else {
                            let text = row.status();
                            let tip = if let Done(p, _) = &row.state {
                                p.display().to_string()
                            } else {
                                text.clone()
                            };
                            ui.add(Label::new(text).truncate()).on_hover_text(tip);
                        }
                    });
                }
            });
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
        })
        .collect();
    move_to(&mut rows, 2, true);
    assert_eq!(rows.iter().map(|r| r.id).collect::<Vec<_>>(), [2, 1, 0]);
    assert_eq!(rows[1].state, Running);
}
