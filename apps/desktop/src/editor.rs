//! Cuts, mutes or rotates one video before it is processed.
use super::{App, jobs::State, kit::*};
use eframe::egui::{self, *};
use yontu_core::{
    edit::{Edit, Turn, clock, parse_time},
    i18n::Message as Msg,
    plan,
};

const WIDTH: f32 = 400.;

pub struct Editor {
    id: u64,
    name: String,
    total: Option<f64>,
    start: String,
    end: String,
    edit: Edit,
}
impl Editor {
    fn new(id: u64, name: String, total: Option<f64>, edit: Edit) -> Self {
        Self {
            id,
            name,
            total,
            start: clock(edit.start.unwrap_or_default()),
            end: edit.end.or(total).map_or_else(String::new, clock),
            edit,
        }
    }
    /// The typed changes, or why the times cannot be used.
    fn read(&self) -> Result<Edit, String> {
        let time = |text: &str| match text.trim() {
            "" => Ok(None),
            t => parse_time(t).map(Some).ok_or(Msg::ClipHint.text()),
        };
        // The untouched end is a rounded display of the real duration.
        let whole = self
            .total
            .is_some_and(|t| self.end.trim() == clock(t).as_str());
        let mut edit = Edit {
            start: time(&self.start)?.filter(|s| *s > 0.),
            end: if whole { None } else { time(&self.end)? },
            ..self.edit
        };
        if edit.range(self.total)?.is_none() {
            edit = Edit {
                start: None,
                end: None,
                fast: false,
                ..edit
            };
        }
        Ok(edit)
    }
}
impl App {
    pub fn open_editor(&mut self, row: usize) {
        let row = &self.rows[row];
        let name = row.path.file_name().unwrap_or_default().to_string_lossy();
        let total = row.details.as_ref().and_then(|d| d.media.seconds);
        self.editor = Some(Editor::new(row.id, name.into_owned(), total, row.edit));
    }
    pub fn edit_dialog(&mut self, ctx: &Context, pal: Palette) {
        let Some(mut editor) = self.editor.take() else {
            return;
        };
        let Some(row) = self.rows.iter().position(|r| r.id == editor.id) else {
            return;
        };
        let modal = Modal::new(Id::new("edit"))
            .frame(
                egui::Frame::new()
                    .fill(pal.surface)
                    .corner_radius(16)
                    .inner_margin(22),
            )
            .show(ctx, |ui| self.edit_form(ui, pal, &mut editor, row));
        let (close, apply) = modal.inner;
        if let Some(edit) = apply {
            let row = &mut self.rows[row];
            if row.edit != edit {
                row.edit = edit;
                // A finished video gets ready to run again with the new settings.
                if !matches!(row.state, State::Waiting | State::Running) {
                    row.state = State::Ready;
                }
            }
        } else if !close && !modal.should_close() {
            self.editor = Some(editor);
        }
    }
    fn edit_form(
        &self,
        ui: &mut Ui,
        pal: Palette,
        editor: &mut Editor,
        row: usize,
    ) -> (bool, Option<Edit>) {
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
            Msg::EditTitle.text(),
            17.,
            pal.ink,
            true,
        );
        let corner = Rect::from_min_size(pos2(head.right() - 30., head.top() - 3.), vec2(32., 32.));
        let close = button(ui, corner, "close", "", pal, false)
            .on_hover_text(Msg::Close.text())
            .clicked();
        let (line, _) = ui.allocate_exact_size(vec2(WIDTH, 18.), Sense::hover());
        text(ui.painter(), line, &editor.name, 12., pal.muted, false);
        ui.add_space(6.);

        let half = (WIDTH - 12.) / 2.;
        let (top, _) = ui.allocate_exact_size(vec2(WIDTH, 52.), Sense::hover());
        for (i, title, value) in [
            (0, Msg::ClipStart, &mut editor.start),
            (1, Msg::ClipStop, &mut editor.end),
        ] {
            let left = top.left() + i as f32 * (half + 12.);
            let area = rect(left, top.top(), half, 18.);
            text(ui.painter(), area, title.text(), 12., pal.muted, false);
            let field = TextEdit::singleline(value)
                .id(Id::new(("clip", i)))
                .font(font(ui.painter(), 14., false))
                .vertical_align(Align::Center)
                .margin(vec2(10., 6.));
            ui.put(rect(left, top.top() + 20., half, 32.), field)
                .widget_info(|| WidgetInfo::labeled(WidgetType::TextEdit, true, title.text()));
        }
        let result = editor.read();
        let range = result
            .as_ref()
            .ok()
            .and_then(|e| e.range(editor.total).ok().flatten());
        match (&result, range) {
            (Err(e), _) => label(ui, e, 12., true, pal.copper),
            (_, Some(r)) => {
                let length = r.seconds().map_or("—".into(), clock);
                let line = format!("{}: {length}", Msg::ClipLength.text());
                label(ui, &line, 12., false, pal.muted);
            }
            _ => label(ui, Msg::ClipHint.text(), 12., false, pal.muted),
        }

        let media = self.rows[row].details.as_ref().map(|d| &d.media);
        let check = |edit: &Edit| {
            let audio = self.compress && self.profile.encodes_audio();
            media.map(|m| plan(m, self.target, self.compress, false, audio, edit))
        };
        let fast = result.as_ref().is_ok_and(|e| {
            check(&Edit { fast: true, ..*e }).is_some_and(|p| p.is_ok_and(|p| p.fast))
        });
        let option = |ui: &mut Ui, value: &mut bool, title: Msg| {
            let name = RichText::new(title.text()).font(font(ui.painter(), 13., true));
            ui.add(Checkbox::new(value, name));
        };
        if range.is_some() && !self.target.sound_only() {
            ui.add_space(4.);
            ui.add_enabled_ui(fast, |ui| {
                // A choice that has no effect here is kept for other output settings.
                let mut shown = editor.edit.fast && fast;
                option(ui, &mut shown, Msg::FastCut);
                if fast {
                    editor.edit.fast = shown;
                }
            });
            let hint = match (fast, editor.edit.fast) {
                (false, _) => Msg::FastUnavailable,
                (_, true) => Msg::FastHint,
                _ => Msg::ExactHint,
            };
            label(ui, hint.text(), 12., false, pal.muted);
        }
        ui.add_space(6.);
        option(ui, &mut editor.edit.mute, Msg::Mute);
        ui.add_space(6.);
        label(ui, Msg::Rotate.text(), 12., false, pal.muted);
        let (area, _) = ui.allocate_exact_size(vec2(WIDTH, 35.), Sense::hover());
        ui.painter().rect_filled(area, 10, pal.bg);
        let width = (WIDTH - 6.) / Turn::ALL.len() as f32;
        for (i, turn) in Turn::ALL.into_iter().enumerate() {
            let r = rect(
                area.left() + 3. + width * i as f32,
                area.top() + 3.,
                width,
                29.,
            );
            let response = hit(ui, r, ("turn", i), turn.name());
            if response.clicked() {
                editor.edit.turn = turn;
            }
            let p = ui.painter();
            if editor.edit.turn == turn {
                p.rect_filled(r.translate(vec2(0., 1.)), 7, pal.line);
                p.rect_filled(r, 7, pal.surface);
            } else if response.hovered() {
                p.rect_filled(r, 7, pal.line);
            }
            center(p, r.center(), turn.name(), 12., pal.ink, true);
        }
        // Times may be edited after the other choices, so read everything again.
        let result = editor.read();
        // Say now what would stop this video with the current output settings.
        if let Ok(edit) = &result
            && let Some(Err(e)) = check(edit)
        {
            ui.add_space(4.);
            label(ui, &e, 12., true, pal.copper);
        }
        ui.add_space(8.);
        let (foot, _) = ui.allocate_exact_size(vec2(WIDTH, 36.), Sense::hover());
        let left = foot.with_max_x(foot.center().x - 4.);
        if button(ui, left, "retry", Msg::EditReset.text(), pal, false).clicked() {
            let name = std::mem::take(&mut editor.name);
            *editor = Editor::new(editor.id, name, editor.total, Edit::default());
        }
        let right = foot.with_min_x(foot.center().x + 4.);
        let apply = ui
            .add_enabled_ui(result.is_ok(), |ui| {
                button(ui, right, "check", Msg::Apply.text(), pal, true).clicked()
            })
            .inner;
        let enter = ui.input(|i| i.key_pressed(Key::Enter));
        (close, result.ok().filter(|_| apply || enter))
    }
}
#[test]
fn typed_times() {
    let mut e = Editor::new(1, String::new(), Some(20.0404), Edit::default());
    assert_eq!((e.start.as_str(), e.end.as_str()), ("00:00", "00:20.040"));
    assert_eq!(e.read(), Ok(Edit::default()));
    e.start = "5".into();
    e.edit.fast = true;
    let edit = e.read().unwrap();
    assert_eq!((edit.start, edit.end, edit.fast), (Some(5.), None, true));
    e.end = "0:04".into();
    assert!(e.read().is_err());
    e.end = "soon".into();
    assert!(e.read().is_err());
    // Times outside the video keep all of it.
    (e.start, e.end) = (String::new(), "1:00:00".into());
    assert_eq!(e.read(), Ok(Edit::default()));
    let again = Editor::new(1, String::new(), Some(20.0404), edit);
    assert_eq!(again.start, "00:05");
    assert_eq!(again.read(), Ok(edit));
}
