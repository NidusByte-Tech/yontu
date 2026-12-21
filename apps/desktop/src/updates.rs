use eframe::egui::Context;
use semver::Version;
use serde::Deserialize;
use sha2::{Digest, Sha256};
#[cfg(windows)]
use std::ffi::OsString;
use std::{
    fs::{self, File},
    io::{Read, Write},
    path::{Path, PathBuf},
    process::Command,
    sync::mpsc::{self, Receiver, Sender},
    thread,
};

const RELEASES_API: &str =
    "https://api.github.com/repos/NidusByte-Tech/yontu/releases?per_page=100";
const RELEASE_DOWNLOADS: &str = "https://github.com/NidusByte-Tech/yontu/releases/download/";
const MAX_ARCHIVE_SIZE: u64 = 512 * 1024 * 1024;

#[derive(Debug, PartialEq)]
pub enum Status {
    Idle,
    Checking,
    NoRelease,
    UpToDate,
    Downloading { version: String },
    Ready { version: String, path: PathBuf },
    Failed(String),
}

pub struct Manager {
    pub status: Status,
    receiver: Receiver<Status>,
    sender: Sender<Status>,
    pub open_error: Option<String>,
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
    size: u64,
}

impl Manager {
    pub fn new() -> Self {
        let (sender, receiver) = mpsc::channel();
        Self {
            status: Status::Idle,
            receiver,
            sender,
            open_error: None,
        }
    }

    pub fn start(&mut self, ctx: Context) {
        if matches!(&self.status, Status::Checking | Status::Downloading { .. }) {
            return;
        }
        self.status = Status::Checking;
        self.open_error = None;
        let sender = self.sender.clone();
        let result = thread::Builder::new()
            .name("release-update-check".into())
            .spawn(move || {
                let publish = |status| {
                    if sender.send(status).is_ok() {
                        ctx.request_repaint();
                    }
                };
                match check_and_download(&publish) {
                    Ok(status) => publish(status),
                    Err(error) => publish(Status::Failed(error)),
                }
            });
        if let Err(error) = result {
            self.status = Status::Failed(format!("Could not start update check: {error}"));
        }
    }

    pub fn poll(&mut self) {
        for status in self.receiver.try_iter() {
            self.status = status;
        }
    }

    pub fn show_download(&mut self) {
        self.open_error = match &self.status {
            Status::Ready { path, .. } => reveal_package(path).err(),
            _ => None,
        };
    }
}

fn check_and_download(publish: &impl Fn(Status)) -> Result<Status, String> {
    let response = request(RELEASES_API)?;
    let releases: Vec<Release> = serde_json::from_str(&response)
        .map_err(|error| format!("Could not read the GitHub releases response: {error}"))?;
    let Some((latest, release)) = latest_stable_release(releases)? else {
        return Ok(Status::NoRelease);
    };
    let current = Version::parse(env!("CARGO_PKG_VERSION"))
        .map_err(|error| format!("Invalid application version: {error}"))?;
    if latest <= current {
        return Ok(Status::UpToDate);
    }

    let version = latest.to_string();
    publish(Status::Downloading {
        version: version.clone(),
    });
    let filename = package_name(&latest)?;
    let expected_tag = format!("v{version}");
    if release.tag_name != expected_tag {
        return Err(format!(
            "Release tag {} does not match its version.",
            release.tag_name
        ));
    }
    let archive = release
        .assets
        .iter()
        .find(|asset| asset.name == filename)
        .ok_or_else(|| format!("Release is missing the package {filename}."))?;
    let checksum_name = format!("{filename}.sha256");
    let checksum_asset = release
        .assets
        .iter()
        .find(|asset| asset.name == checksum_name)
        .ok_or_else(|| format!("Release is missing the checksum {checksum_name}."))?;
    let archive_url = checked_asset_url(
        &release.tag_name,
        &archive.name,
        &archive.browser_download_url,
    )?;
    let checksum_url = checked_asset_url(
        &release.tag_name,
        &checksum_asset.name,
        &checksum_asset.browser_download_url,
    )?;
    if checksum_asset.size > 1024 {
        return Err("The release checksum file is unexpectedly large.".into());
    }
    let checksum = request(checksum_url)?;
    if checksum.len() > 1024 {
        return Err("The release checksum response is unexpectedly large.".into());
    }
    let expected_checksum = parse_checksum(&checksum, &filename)?;
    let directory = update_directory()?;
    let path = directory.join(&filename);
    if path.exists() {
        let actual = checksum_file(&path)
            .map_err(|error| format!("Could not verify the existing update package: {error}"))?;
        if actual.eq_ignore_ascii_case(&expected_checksum) {
            return Ok(Status::Ready { version, path });
        }
        return Err(format!(
            "The cached update package failed its checksum: {}",
            path.display()
        ));
    }
    download_asset(archive, archive_url, &expected_checksum, &path)?;
    Ok(Status::Ready { version, path })
}

fn request(url: &str) -> Result<String, String> {
    let mut response = ureq::get(url)
        .header("User-Agent", concat!("YONTU/", env!("CARGO_PKG_VERSION")))
        .header("Accept", "application/vnd.github+json")
        .call()
        .map_err(|error| format!("GitHub request failed: {error}"))?;
    response
        .body_mut()
        .read_to_string()
        .map_err(|error| format!("Could not read GitHub response: {error}"))
}

fn latest_stable_release(releases: Vec<Release>) -> Result<Option<(Version, Release)>, String> {
    let mut candidates = Vec::new();
    let mut published = false;
    for release in releases {
        if release.draft || release.prerelease {
            continue;
        }
        published = true;
        if let Some(version) = release
            .tag_name
            .strip_prefix('v')
            .and_then(|value| Version::parse(value).ok())
            .filter(|version| format!("v{version}") == release.tag_name)
        {
            candidates.push((version, release));
        }
    }
    let latest = candidates
        .into_iter()
        .max_by(|(left, _), (right, _)| left.cmp(right));
    if published && latest.is_none() {
        return Err("No published release uses a valid vMAJOR.MINOR.PATCH tag.".into());
    }
    Ok(latest)
}

fn package_name(version: &Version) -> Result<String, String> {
    let platform = match std::env::consts::OS {
        "windows" => "windows",
        "linux" => "linux",
        "macos" => "macos",
        other => return Err(format!("Updates are not supported on {other}.")),
    };
    let arch = match std::env::consts::ARCH {
        "x86_64" => "x64",
        "aarch64" => "arm64",
        other => return Err(format!("Updates are not supported on {other}.")),
    };
    package_name_for(version, platform, arch)
}

fn package_name_for(version: &Version, platform: &str, arch: &str) -> Result<String, String> {
    let extension = match (platform, arch) {
        ("windows", "x64") | ("macos", "arm64") => "zip",
        ("linux", "x64") => "tar.gz",
        _ => return Err(format!("Updates are not supported on {platform} {arch}.")),
    };
    Ok(format!("YONTU-{version}-{platform}-{arch}.{extension}"))
}

fn checked_asset_url<'a>(tag: &str, name: &str, url: &'a str) -> Result<&'a str, String> {
    let prefix = format!("{RELEASE_DOWNLOADS}{tag}/");
    if url.strip_prefix(&prefix) == Some(name) {
        Ok(url)
    } else {
        Err(format!("Unexpected URL for release asset {name}."))
    }
}

fn parse_checksum(contents: &str, filename: &str) -> Result<String, String> {
    let mut fields = contents.split_whitespace();
    let checksum = fields.next().unwrap_or_default();
    let asset_name = fields.next().unwrap_or_default();
    if fields.next().is_some()
        || asset_name != filename
        || checksum.len() != 64
        || !checksum.bytes().all(|byte| byte.is_ascii_hexdigit())
    {
        return Err("The release checksum file is invalid.".into());
    }
    Ok(checksum.to_ascii_lowercase())
}

fn download_asset(
    asset: &Asset,
    url: &str,
    expected_checksum: &str,
    destination: &Path,
) -> Result<(), String> {
    if asset.size == 0 || asset.size > MAX_ARCHIVE_SIZE {
        return Err(format!(
            "Release package size is outside the supported range: {} bytes.",
            asset.size
        ));
    }
    let mut response = ureq::get(url)
        .header("User-Agent", concat!("YONTU/", env!("CARGO_PKG_VERSION")))
        .call()
        .map_err(|error| format!("Could not download the update package: {error}"))?;
    let mut temporary = tempfile::NamedTempFile::new_in(destination.parent().unwrap())
        .map_err(|error| format!("Could not create a temporary update file: {error}"))?;
    let mut reader = response.body_mut().as_reader();
    let mut hasher = Sha256::new();
    let mut buffer = [0; 64 * 1024];
    let mut total = 0_u64;
    loop {
        let count = reader
            .read(&mut buffer)
            .map_err(|error| format!("Could not read the update package: {error}"))?;
        if count == 0 {
            break;
        }
        total = total
            .checked_add(count as u64)
            .ok_or_else(|| "Update package size overflowed.".to_string())?;
        if total > asset.size || total > MAX_ARCHIVE_SIZE {
            return Err("Downloaded package size does not match the release metadata.".into());
        }
        hasher.update(&buffer[..count]);
        temporary
            .write_all(&buffer[..count])
            .map_err(|error| format!("Could not save the update package: {error}"))?;
    }
    if total != asset.size {
        return Err("Downloaded package size does not match the release metadata.".into());
    }
    let actual_checksum = format!("{:x}", hasher.finalize());
    if !actual_checksum.eq_ignore_ascii_case(expected_checksum) {
        return Err("Downloaded package failed its SHA-256 checksum.".into());
    }
    temporary
        .as_file()
        .sync_all()
        .map_err(|error| format!("Could not flush the update package: {error}"))?;
    temporary.persist(destination).map_err(|error| {
        format!(
            "Could not save the verified update package: {}",
            error.error
        )
    })?;
    Ok(())
}

fn checksum_file(path: &Path) -> std::io::Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = [0; 64 * 1024];
    loop {
        let count = file.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        hasher.update(&buffer[..count]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

fn update_directory() -> Result<PathBuf, String> {
    #[cfg(windows)]
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .ok_or_else(|| "LOCALAPPDATA is not set.".to_string())?;
    #[cfg(target_os = "macos")]
    let base = std::env::var_os("HOME")
        .map(|home| PathBuf::from(home).join("Library").join("Caches"))
        .ok_or_else(|| "HOME is not set.".to_string())?;
    #[cfg(all(unix, not(target_os = "macos")))]
    let base = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".cache")))
        .ok_or_else(|| "No user cache directory is available.".to_string())?;
    let directory = base.join("YONTU").join("updates");
    fs::create_dir_all(&directory)
        .map_err(|error| format!("Could not create the update download folder: {error}"))?;
    Ok(directory)
}

fn reveal_package(path: &Path) -> Result<(), String> {
    #[cfg(all(unix, not(target_os = "macos")))]
    let parent = path
        .parent()
        .ok_or_else(|| "Downloaded package has no parent folder.".to_string())?;
    #[cfg(windows)]
    let mut command = {
        let root =
            std::env::var_os("SystemRoot").ok_or_else(|| "SystemRoot is not set.".to_string())?;
        let mut selection = OsString::from("/select,");
        selection.push(path.as_os_str());
        let mut command = Command::new(PathBuf::from(root).join("explorer.exe"));
        command.arg(selection);
        command
    };
    #[cfg(target_os = "macos")]
    let mut command = Command::new("/usr/bin/open");
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut command = Command::new("xdg-open");
    #[cfg(target_os = "macos")]
    command.args(["-R"]).arg(path);
    #[cfg(all(unix, not(target_os = "macos")))]
    command.arg(parent);
    command
        .spawn()
        .map(|_| ())
        .map_err(|error| format!("Could not open the download folder: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn package_names_match_release_archives() {
        let version = Version::parse("1.2.3").unwrap();
        assert_eq!(
            package_name_for(&version, "windows", "x64").unwrap(),
            "YONTU-1.2.3-windows-x64.zip"
        );
        assert_eq!(
            package_name_for(&version, "linux", "x64").unwrap(),
            "YONTU-1.2.3-linux-x64.tar.gz"
        );
        assert_eq!(
            package_name_for(&version, "macos", "arm64").unwrap(),
            "YONTU-1.2.3-macos-arm64.zip"
        );
        assert!(package_name_for(&version, "windows", "arm64").is_err());
        // Only Windows x64, Linux x64 and macOS Apple Silicon are released.
        assert!(package_name_for(&version, "linux", "arm64").is_err());
        assert!(package_name_for(&version, "macos", "x64").is_err());
    }

    #[test]
    fn release_selection_ignores_drafts_and_prereleases() {
        let release = |tag_name: &str, draft, prerelease| Release {
            tag_name: tag_name.into(),
            draft,
            prerelease,
            assets: vec![],
        };
        let (version, _) = latest_stable_release(vec![
            release("v1.2.0", false, false),
            release("v1.3.0-rc.1", false, true),
            release("v1.4.0", true, false),
        ])
        .unwrap()
        .unwrap();
        assert_eq!(version, Version::parse("1.2.0").unwrap());
    }

    #[test]
    fn checksum_requires_the_exact_asset_name() {
        let checksum = "a".repeat(64);
        assert_eq!(
            parse_checksum(&format!("{checksum}  update.zip\n"), "update.zip").unwrap(),
            checksum
        );
        assert!(parse_checksum(&format!("{checksum}  other.zip\n"), "update.zip").is_err());
    }

    #[test]
    fn release_asset_url_must_match_the_repository_tag_and_name() {
        let url = "https://github.com/NidusByte-Tech/yontu/releases/download/v1.2.3/update.zip";
        assert!(checked_asset_url("v1.2.3", "update.zip", url).is_ok());
        assert!(
            checked_asset_url(
                "v1.2.3",
                "update.zip",
                "https://github.com/berksemerci/yontu/releases/download/v1.2.3/update.zip"
            )
            .is_err()
        );
        assert!(
            checked_asset_url("v1.2.3", "update.zip", "https://example.com/update.zip").is_err()
        );
    }
}
