use super::*;
use jobs::State::*;
use std::{thread, time::Duration};

fn tick(app: &mut App, ctx: &Context) {
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(880., 720.))),
        ..Default::default()
    };
    let _ = ctx.run(input, |ctx| app.render(ctx));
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
    app.start_batch(&ctx);
    tick(&mut app, &ctx);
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
    app.start_batch(&ctx);
    wait(&mut app, &ctx, |a| !a.busy());
    assert_eq!(
        app.rows
            .iter()
            .filter(|r| matches!(r.state, Done(..)))
            .count(),
        2
    );
    assert_eq!(dir.join("out").read_dir().unwrap().count(), 2);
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
