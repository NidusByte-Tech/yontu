use eframe::egui::{Context, ThemePreference};
use serde::{Deserialize, Serialize};
use std::{
    io::Write,
    path::{Path, PathBuf},
    sync::mpsc,
    thread,
    time::Duration,
};
use yontu_core::i18n::Message as Msg;
use yontu_core::{Decoder, Profile, TARGETS, Target};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    version: u32,
    #[serde(default)]
    pub language: Option<String>,
    pub theme: String,
    pub compress: bool,
    pub profile: Profile,
    pub decoder: Decoder,
    pub format: String,
    pub directory: Option<PathBuf>,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            version: 1,
            language: None,
            theme: "system".into(),
            compress: false,
            profile: Profile::Balanced,
            decoder: Decoder::Auto,
            format: "mp4".into(),
            directory: None,
        }
    }
}
impl Settings {
    pub fn target(&self) -> Target {
        TARGETS
            .iter()
            .copied()
            .find(|t| t.ext == self.format)
            .unwrap_or(TARGETS[0])
    }
    pub fn apply(&self, ctx: &Context) {
        ctx.set_theme(match self.theme.as_str() {
            "dark" => ThemePreference::Dark,
            "light" => ThemePreference::Light,
            _ => ThemePreference::System,
        });
    }
    fn valid(&self) -> bool {
        let target = self.target();
        self.version == 1
            && self.format == target.ext
            && matches!(self.theme.as_str(), "system" | "dark" | "light")
            && self.directory.as_ref().is_none_or(|p| p.is_absolute())
            && match self.profile {
                Profile::Custom(a) => a.validate(target).is_ok(),
                Profile::Size { mb, .. } => target.size_enabled() && mb > 0,
                _ => true,
            }
    }
}
fn read(path: &Path) -> Result<Settings, ()> {
    match std::fs::read(path) {
        Ok(bytes) => serde_json::from_slice::<Settings>(&bytes)
            .ok()
            .filter(Settings::valid)
            .ok_or(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Settings::default()),
        _ => Err(()),
    }
}
fn save(path: &Path, s: &Settings) -> std::io::Result<()> {
    let dir = path.parent().unwrap();
    std::fs::create_dir_all(dir)?;
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    file.write_all(&serde_json::to_vec_pretty(s)?)?;
    file.as_file().sync_all()?;
    file.persist(path)?;
    Ok(())
}
pub struct Store {
    pub last: Settings,
    pub warning: Option<&'static str>,
    tx: Option<mpsc::Sender<Settings>>,
    errors: mpsc::Receiver<bool>,
    worker: Option<thread::JoinHandle<()>>,
}
impl Store {
    pub fn load(ctx: Context) -> Self {
        let path = std::env::current_exe().ok().and_then(|p| {
            let parent = p.parent()?;
            #[cfg(target_os = "macos")]
            let parent = if parent.ends_with("Contents/MacOS") {
                parent.ancestors().nth(3)?
            } else {
                parent
            };
            // A bundle copied from the DMG to /Applications, or run from the mounted DMG,
            // cannot write beside itself. Keep its settings in the user's Library instead.
            #[cfg(target_os = "macos")]
            let library = std::env::var_os("HOME")
                .map(|home| PathBuf::from(home).join("Library/Application Support/YONTU"));
            #[cfg(target_os = "macos")]
            let parent = match library.as_deref() {
                Some(dir)
                    if dir.is_absolute()
                        && (parent == Path::new("/Applications")
                            || parent.to_string_lossy().starts_with("/Volumes/YONTU")) =>
                {
                    dir
                }
                _ => parent,
            };
            // An AppImage runs from a read-only mount. Keep settings beside the AppImage file.
            #[cfg(target_os = "linux")]
            let appimage = std::env::var_os("APPIMAGE").map(PathBuf::from);
            #[cfg(target_os = "linux")]
            let parent = match appimage.as_deref().and_then(Path::parent) {
                Some(dir) if dir.is_absolute() => dir,
                _ => parent,
            };
            Some(parent.join("config/settings.json"))
        });
        let loaded = path.as_deref().ok_or(()).and_then(read);
        let choice = std::env::args_os()
            .skip(1)
            .collect::<Vec<_>>()
            .windows(2)
            .find(|a| a[0] == "--lang")
            .and_then(|a| a[1].to_str())
            .filter(|v| matches!(*v, "en" | "tr"))
            .map(str::to_owned);
        let preferred = choice
            .as_deref()
            .or_else(|| loaded.as_ref().ok()?.language.as_deref())
            .unwrap_or("tr");
        yontu_core::i18n::init(preferred);
        let mut warning = loaded.is_err().then_some(Msg::Unreadable.text());
        let last = loaded.unwrap_or_default();
        last.apply(&ctx);
        let (tx, rx) = mpsc::channel::<Settings>();
        let (err, errors) = mpsc::channel();
        let worker = path.filter(|_| warning.is_none()).map(|p| {
            if p.parent().is_none_or(|dir| {
                std::fs::create_dir_all(dir)
                    .and_then(|_| tempfile::NamedTempFile::new_in(dir))
                    .is_err()
            }) {
                warning = Some(Msg::ReadOnly.text());
            }
            thread::spawn(move || {
                while let Ok(mut current) = rx.recv() {
                    while let Ok(next) = rx.recv_timeout(Duration::from_millis(250)) {
                        current = next;
                    }
                    let _ = err.send(save(&p, &current).is_err());
                    ctx.request_repaint();
                }
            })
        });
        let mut store = Self {
            last,
            warning,
            tx: Some(tx),
            errors,
            worker,
        };
        if let Some(lang) = choice {
            let mut next = store.last.clone();
            next.language = Some(lang);
            store.update(next);
        }
        store
    }
    pub fn update(&mut self, s: Settings) {
        for failed in self.errors.try_iter() {
            self.warning = failed.then_some(Msg::Unsaved.text());
        }
        if self.last != s && s.valid() {
            self.last = s.clone();
            if self.worker.is_some() {
                let _ = self.tx.as_ref().unwrap().send(s);
            }
        }
    }
}
impl Drop for Store {
    fn drop(&mut self) {
        self.tx.take();
        if let Some(w) = self.worker.take() {
            let _ = w.join();
        }
    }
}
#[test]
fn round_trip() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("config/settings.json");
    let mut s = read(&p).unwrap();
    save(&p, &s).unwrap();
    s.directory = Some(dir.path().join(Msg::Output.text()));
    s.profile = Profile::Custom(Default::default());
    s.compress = true;
    s.theme = "dark".into();
    save(&p, &s).unwrap();
    assert_eq!(read(&p), Ok(s.clone()));
    s.version = 99;
    save(&p, &s).unwrap();
    assert!(read(&p).is_err());
    std::fs::write(&p, b"{").unwrap();
    assert!(read(&p).is_err());
}
