//! Media tools packed into the single-file desktop build. They are unpacked
//! once per user and then verified exactly like the tools of a folder build.
use super::{Result, err};
use std::{
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
    sync::Mutex,
};

static PAYLOAD: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/tools.zst"));

pub(super) fn tool(name: &str, check: impl Fn(&Path) -> Result<()>) -> Result<PathBuf> {
    static LOCK: Mutex<()> = Mutex::new(());
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let dir = folder();
    let path = dir.join(name);
    if path.is_file() && check(&path).is_ok() {
        return Ok(path);
    }
    if dir.exists() {
        fs::remove_dir_all(&dir).map_err(err)?;
    }
    unpack(&dir)?;
    check(&path)?;
    Ok(path)
}

fn folder() -> PathBuf {
    let base = if cfg!(windows) {
        std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
    } else {
        std::env::var_os("XDG_CACHE_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))
    };
    base.filter(|p| p.is_absolute())
        .unwrap_or_else(std::env::temp_dir)
        .join("YONTU")
        .join("tools")
        .join(env!("YONTU_EMBED_ID"))
}

fn unpack(dir: &Path) -> Result<()> {
    let parent = dir.parent().ok_or("tools")?;
    fs::create_dir_all(parent).map_err(err)?;
    let temp = tempfile::Builder::new()
        .prefix(".unpack-")
        .tempdir_in(parent)
        .map_err(err)?;
    let mut input = zstd::stream::read::Decoder::with_buffer(PAYLOAD).map_err(err)?;
    input.window_log_max(27).map_err(err)?;
    for _ in 0..2 {
        let mut len = [0; 1];
        input.read_exact(&mut len).map_err(err)?;
        let mut name = vec![0; len[0].into()];
        input.read_exact(&mut name).map_err(err)?;
        let name = String::from_utf8(name).map_err(|e| e.to_string())?;
        if name.contains(['/', '\\']) || name.starts_with('.') {
            return Err("tools".into());
        }
        let mut size = [0; 8];
        input.read_exact(&mut size).map_err(err)?;
        let size = u64::from_le_bytes(size);
        let path = temp.path().join(&name);
        let mut file = fs::File::create(&path).map_err(err)?;
        if io::copy(&mut (&mut input).take(size), &mut file).map_err(err)? != size {
            return Err("tools".into());
        }
        file.sync_all().map_err(err)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).map_err(err)?;
        }
    }
    let staged = temp.keep();
    if let Err(e) = fs::rename(&staged, dir) {
        let _ = fs::remove_dir_all(&staged);
        // Another YONTU process may have unpacked the same tools first.
        if !dir.is_dir() {
            return Err(err(e));
        }
    }
    Ok(())
}
