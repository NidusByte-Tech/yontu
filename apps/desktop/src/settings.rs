use eframe::egui::{Context, ThemePreference};
use serde::{Deserialize, Serialize};
use std::{
    ffi::OsString,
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
/// The per-user settings folder of the operating system.
fn folder(var: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let dir = |name: &str| var(name).map(PathBuf::from).filter(|p| p.is_absolute());
    if cfg!(windows) {
        dir("APPDATA").map(|p| p.join("Yontu"))
    } else if cfg!(target_os = "macos") {
        dir("HOME").map(|p| p.join("Library/Application Support/Yontu"))
    } else {
        dir("XDG_CONFIG_HOME")
            .or_else(|| dir("HOME").map(|p| p.join(".config")))
            .map(|p| p.join("yontu"))
    }
}
/// Where versions up to 1.2.0 kept settings: a `config` folder beside the application.
fn older() -> Vec<PathBuf> {
    let exe = std::env::current_exe().ok();
    let beside = exe.as_deref().and_then(Path::parent).map(|dir| {
        if cfg!(target_os = "macos") && dir.ends_with("Contents/MacOS") {
            dir.ancestors().nth(3).unwrap_or(dir)
        } else {
            dir
        }
        .to_path_buf()
    });
    let mut dirs: Vec<_> = beside.into_iter().collect();
    if cfg!(target_os = "linux") {
        let image = std::env::var_os("APPIMAGE").map(PathBuf::from);
        dirs.extend(image.as_deref().and_then(Path::parent).map(Into::into));
    }
    if cfg!(target_os = "macos") {
        let home = std::env::var_os("HOME").map(PathBuf::from);
        dirs.extend(home.map(|h| h.join("Library/Application Support/YONTU")));
    }
    dirs.retain(|d| d.is_absolute());
    dirs.iter()
        .map(|d| d.join("config/settings.json"))
        .collect()
}
/// Moves settings from an older location once. Files Yontu cannot read are left alone.
fn adopt(path: &Path, older: &[PathBuf]) {
    if path.exists() {
        return;
    }
    for old in older.iter().filter(|p| p.is_file()) {
        if let Ok(settings) = read(old)
            && save(path, &settings).is_ok()
        {
            let _ = std::fs::remove_file(old);
            // Only succeeds when nothing else is in the folder.
            let _ = std::fs::remove_dir(old.parent().unwrap());
            return;
        }
    }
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
        let path = folder(|name| std::env::var_os(name)).map(|dir| dir.join("settings.json"));
        if let Some(path) = &path {
            adopt(path, &older());
        }
        let loaded = path.as_deref().map_or(Ok(Settings::default()), read);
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
        let mut warning = if path.is_none() {
            Some(Msg::ReadOnly.text())
        } else {
            loaded.is_err().then_some(Msg::Unreadable.text())
        };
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
#[test]
fn user_folder() {
    let root = tempfile::tempdir().unwrap();
    let at = |set: &[&str]| {
        folder(|name| set.contains(&name).then(|| root.path().join(name).into()))
            .map(|p| p.strip_prefix(root.path()).unwrap().to_path_buf())
    };
    let all = at(&["APPDATA", "HOME", "XDG_CONFIG_HOME"]).unwrap();
    if cfg!(windows) {
        assert_eq!(all, Path::new("APPDATA/Yontu"));
    } else if cfg!(target_os = "macos") {
        assert_eq!(all, Path::new("HOME/Library/Application Support/Yontu"));
    } else {
        assert_eq!(all, Path::new("XDG_CONFIG_HOME/yontu"));
        assert_eq!(at(&["HOME"]).unwrap(), Path::new("HOME/.config/yontu"));
    }
    assert_eq!(at(&[]), None);
    assert_eq!(folder(|_| Some("relative".into())), None);
}
#[test]
fn moves_older_settings() {
    let root = tempfile::tempdir().unwrap();
    let new = root.path().join("user/settings.json");
    let old = root.path().join("app/config/settings.json");
    let broken = root.path().join("broken/config/settings.json");
    std::fs::create_dir_all(broken.parent().unwrap()).unwrap();
    std::fs::write(&broken, b"{").unwrap();
    let mut s = Settings {
        theme: "dark".into(),
        ..Default::default()
    };
    save(&old, &s).unwrap();
    adopt(&new, &[broken.clone(), old.clone()]);
    assert_eq!(read(&new), Ok(s.clone()));
    assert!(broken.exists() && !old.parent().unwrap().exists());
    // Current settings win, and a folder with other files stays.
    s.theme = "light".into();
    save(&old, &s).unwrap();
    adopt(&new, std::slice::from_ref(&old));
    assert_eq!(read(&new).unwrap().theme, "dark");
    assert!(old.exists());
    std::fs::remove_file(&new).unwrap();
    let other = old.with_file_name("other.txt");
    std::fs::write(&other, b"x").unwrap();
    adopt(&new, std::slice::from_ref(&old));
    assert!(other.exists() && !old.exists());
}
