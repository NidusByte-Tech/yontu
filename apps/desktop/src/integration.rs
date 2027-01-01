use super::*;
use jobs::State::*;
#[test]
#[ignore = "development benchmark, run explicitly"]
fn startup_cost() {
    let mut samples = Vec::new();
    for _ in 0..5 {
        let ctx = Context::default();
        let start = Instant::now();
        let mut app = App::new(&ctx);
        tick(&mut app, &ctx);
        samples.push(start.elapsed().as_micros());
    }
    samples.sort();
    println!("App initialization + first egui frame, microseconds: {samples:?}");
}
use std::{thread, time::Duration};

fn tick(app: &mut App, ctx: &Context) {
    frame(app, ctx, vec![]);
}
fn frame(app: &mut App, ctx: &Context, events: Vec<Event>) {
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(760., 517.))),
        events,
        ..Default::default()
    };
    let _ = ctx.run(input, |ctx| app.render(ctx));
}
fn click(app: &mut App, ctx: &Context, x: f32, y: f32) {
    let pos = pos2(x, y);
    // Arriving and pressing in one frame would count as dragging the list.
    frame(app, ctx, vec![Event::PointerMoved(pos)]);
    for pressed in [true, false] {
        frame(
            app,
            ctx,
            vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                },
            ],
        );
    }
    tick(app, ctx);
    tick(app, ctx);
}
fn key(key: Key) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}
fn check_controls(app: &mut App, ctx: &Context) {
    tick(app, ctx);
    tick(app, ctx);
    click(app, ctx, 597., 32.);
    assert!(app.about);
    frame(app, ctx, vec![key(Key::Escape)]);
    tick(app, ctx);
    assert!(!app.about);
    let lang = yontu_core::i18n::english();
    click(app, ctx, 675., 33.);
    assert_ne!(lang, yontu_core::i18n::english());
    click(app, ctx, 675., 33.);
    assert_eq!(lang, yontu_core::i18n::english());
    click(app, ctx, 610., 217.);
    click(app, ctx, 662., 256.);
    assert_eq!(app.target.ext, "mkv");
    click(app, ctx, 610., 217.);
    click(app, ctx, 548., 256.);
    assert_eq!(app.target.ext, "mp4");
    click(app, ctx, 675., 138.);
    assert!(app.compress);
    click(app, ctx, 608., 254.);
    click(app, ctx, 570., 377.);
    assert!(matches!(app.profile, Profile::Size { .. }));
    click(app, ctx, 565., 138.);
    assert!(!app.compress);
}
fn wait(app: &mut App, ctx: &Context, until: impl Fn(&App) -> bool) {
    let t = Instant::now();
    loop {
        tick(app, ctx);
        if until(app) {
            return;
        }
        assert!(t.elapsed() < Duration::from_secs(60), "queue timeout");
        thread::sleep(Duration::from_millis(40));
    }
}
#[test]
#[ignore = "run with tests/desktop.py in a private staged directory"]
fn desktop_workflow() {
    let dir = PathBuf::from(std::env::var_os("YONTU_TEST_DIR").unwrap());
    let ctx = Context::default();
    let mut app = App::new(&ctx);
    let english = std::env::var("YONTU_TEST_LANG").as_deref() == Ok("en");
    check_controls(&mut app, &ctx);
    assert_eq!(
        yontu_core::i18n::Message::Start.text(),
        if english { "Start" } else { "Başlat" }
    );
    app.directory = Some(dir.join("out"));
    app.theme = "dark".into();
    app.library
        .add(vec![dir.join("input"), dir.join("input/a.mkv")]);
    wait(&mut app, &ctx, |a| {
        a.library.pending == 0 && !a.rows.iter().any(|r| r.state == Reading)
    });
    assert_eq!(app.rows.len(), 3);
    assert_eq!(app.rows.iter().filter(|r| r.state == Ready).count(), 2);
    assert_eq!(
        app.rows
            .iter()
            .filter(|r| matches!(r.state, Invalid(_)))
            .count(),
        1
    );
    for row in app.rows.iter().filter(|r| r.state == Ready) {
        assert!(row.details.as_ref().unwrap().text.contains("320×180"));
    }
    click(&mut app, &ctx, 615., 441.);
    assert_eq!(app.rows.iter().filter(|r| r.state == Running).count(), 1);
    app.paused = true;
    wait(&mut app, &ctx, |a| a.rx.is_none());
    assert_eq!(app.rows.iter().filter(|r| r.state == Waiting).count(), 1);
    assert_eq!(
        app.rows
            .iter()
            .filter(|r| matches!(r.state, Done(..)))
            .count(),
        1
    );
    app.paused = false;
    tick(&mut app, &ctx);
    app.control.cancel();
    wait(&mut app, &ctx, |a| !a.busy());
    app.rows
        .iter_mut()
        .find(|r| r.state == Cancelled)
        .unwrap()
        .state = Ready;
    app.start_batch(&ctx, &[]);
    wait(&mut app, &ctx, |a| !a.busy());
    assert_eq!(
        app.rows
            .iter()
            .filter(|r| matches!(r.state, Done(..)))
            .count(),
        2
    );
    assert_eq!(dir.join("out").read_dir().unwrap().count(), 2);
    // A video with content the target cannot keep asks first and only runs once approved.
    let row = app.rows.iter_mut().find(|r| matches!(r.state, Done(..)));
    let row = row.unwrap();
    let id = row.id;
    row.state = Ready;
    row.details
        .as_mut()
        .unwrap()
        .media
        .tracks
        .push(yontu_core::tracks::Track {
            index: 9,
            kind: yontu_core::tracks::Kind::Subtitle,
            codec: "hdmv_pgs_subtitle".into(),
            language: Some("tur".into()),
            channels: None,
            bytes: 0,
        });
    let state = |a: &App| {
        let row = a.rows.iter().find(|r| r.id == id).unwrap();
        (row.state == Ready, row.allow_loss)
    };
    click(&mut app, &ctx, 615., 441.);
    assert!(app.confirm && !app.busy());
    app.start_batch(&ctx, &[]);
    assert_eq!(state(&app), (true, false));
    app.start_batch(&ctx, &[id]);
    assert_eq!(state(&app), (false, true));
    app.confirm = false;
    wait(&mut app, &ctx, |a| !a.busy());
    assert_eq!(dir.join("out").read_dir().unwrap().count(), 3);
    // The edit button opens a dialog whose changes apply to that video only.
    let edited = app.rows[0].id;
    assert!(matches!(app.rows[0].state, Done(..)));
    click(&mut app, &ctx, 317., 375.);
    assert!(app.editor.is_some());
    frame(&mut app, &ctx, vec![key(Key::Escape)]);
    tick(&mut app, &ctx);
    assert!(app.editor.is_none() && matches!(app.rows[0].state, Done(..)));
    click(&mut app, &ctx, 317., 375.);
    click(&mut app, &ctx, 483., 212.);
    let mut select = key(Key::A);
    if let Event::Key { modifiers, .. } = &mut select {
        *modifiers = Modifiers::COMMAND;
    }
    frame(&mut app, &ctx, vec![select, Event::Text("0,5".into())]);
    frame(&mut app, &ctx, vec![key(Key::Enter)]);
    tick(&mut app, &ctx);
    assert!(app.editor.is_none());
    assert_eq!(app.rows[0].edit.end, Some(0.5));
    assert!(app.rows[1].edit == Default::default() && app.rows[0].state == Ready);
    app.start_batch(&ctx, &[edited]);
    wait(&mut app, &ctx, |a| !a.busy());
    let Done(clip, _) = &app.rows[0].state else {
        panic!("{:?}", app.rows[0].state)
    };
    let clip = yontu_engine::info(&yontu_engine::probe(clip).unwrap()).unwrap();
    assert!((clip.seconds.unwrap() - 0.5).abs() < 0.1, "{clip:?}");
    app.compress = true;
    app.profile = Profile::Custom(Default::default());
    app.decoder = yontu_core::Decoder::Cpu;
    tick(&mut app, &ctx);
    drop(app);
    let restored = App::new(&Context::default());
    assert_eq!(restored.directory, Some(dir.join("out")));
    assert_eq!(restored.theme, "dark");
    assert!(restored.compress && restored.rows.is_empty());
    assert_eq!(restored.profile, Profile::Custom(Default::default()));
    assert_eq!(restored.decoder, yontu_core::Decoder::Cpu);
}
