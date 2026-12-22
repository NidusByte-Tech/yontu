"""Archive and checksum a native build."""
import hashlib
import json
import os
from pathlib import Path
import plistlib
import shutil
import subprocess
import sys
import tarfile
import tempfile
import tomllib
import zipfile

os.chdir(Path(__file__).resolve().parents[1])
release = os.getenv("YONTU_RELEASE") == "1"
public_release = os.getenv("YONTU_PUBLIC_RELEASE") == "1"
if public_release and not release:
    sys.exit("Public release metadata requires YONTU_RELEASE=1")
stage = Path("target/YONTU-release" if release else "target/YONTU-dev")
version = tomllib.loads(Path("apps/desktop/Cargo.toml").read_text())["package"]["version"]
host = subprocess.check_output(["rustc", "-vV"], text=True).split("host: ")[1].splitlines()[0]
platform = {"win32": "windows", "linux": "linux", "darwin": "macos"}[sys.platform]
arch = {"x86_64": "x64", "aarch64": "arm64"}[host.split("-")[0]]
if platform == "windows" and arch != "x64":
    sys.exit("Windows development tools are x64 only")
name = f"YONTU-{version}{'' if release else '-dev'}-{platform}-{arch}"
exe = ".exe" if platform == "windows" else ""

def sha(path):
    with path.open("rb") as file:
        return hashlib.file_digest(file, "sha256").hexdigest()

manifest = {}
for line in (stage / "SHA256SUMS").read_text().splitlines():
    digest, item = line.split("  ", 1)
    manifest[item] = digest

metadata = json.loads(subprocess.check_output([
    "cargo", "metadata", "--locked", "--offline", "--format-version", "1", "--filter-platform", host]))
if release and "LICENSE" not in manifest:
    sys.exit("Missing FFmpeg license")
notices = ["YONTU public release package." if public_release else "YONTU private build. Not for distribution.",
           "Third-party inventory (includes build dependencies)."]
for pkg in sorted(metadata["packages"], key=lambda p: p["name"]):
    if pkg["source"]:
        notices.append(f'{pkg["name"]} {pkg["version"]} | {pkg["license"] or "review required"} | https://crates.io/crates/{pkg["name"]}/{pkg["version"]}')
notices.append("FFmpeg and FFprobe: https://ffmpeg.org/")
if release:
    notices.append("FFmpeg and FFprobe GPL-3.0-or-later. See media/ and LICENSING.md.")
else:
    notices.append("Development tools only. Not for redistribution.")
with tempfile.TemporaryDirectory(dir="target") as tmp:
    root = Path(tmp) / ("Yontu.app" if platform == "macos" else name)
    binary = root / "Contents/MacOS" if platform == "macos" else root
    assets = root / "Contents/Resources" if platform == "macos" else root
    (binary / "bin").mkdir(parents=True)
    assets.mkdir(parents=True, exist_ok=True)
    icon = {"windows":"yontu.ico","macos":"yontu.icns","linux":"yontu.svg"}[platform]
    items = [f"{n}{exe}" for n in ("yontu", "yontu-desktop", "bin/ffmpeg", "bin/ffprobe")]
    for item in items + ["README.md", icon] + (["LICENSE"] if "LICENSE" in manifest else []):
        src = stage / item
        if sha(src) != manifest[item]:
            sys.exit(f"Stage checksum mismatch: {item}")
        shutil.copy2(src, (binary if item in items else assets) / item)
    if platform == "macos":
        (root / "Contents/Info.plist").write_bytes(plistlib.dumps({
            "CFBundleExecutable":"yontu-desktop", "CFBundleIconFile":icon,
            "CFBundleName":"Yontu", "CFBundlePackageType":"APPL",
            "CFBundleIdentifier":"com.nidusbyte.yontu", "CFBundleVersion":version,
            "CFBundleShortVersionString":version, "NSHighResolutionCapable":True}))
    if release:
        from distribution import distribute
        distribute(name, assets, stage, notices)
    (assets / "THIRD_PARTY.txt").write_text("\n".join(notices), encoding="utf8")
    profile = "release" if release else "debug"
    revision = subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip()
    build_notice = ("Unsigned release build. macOS package is not notarized."
                    if public_release else f"Unsigned {profile} build. Private testing only.")
    (assets / "BUILD.txt").write_text(
        f"{name}\n{host}\n{revision}\n{build_notice}\n"
        "See THIRD_PARTY.txt and README.md for licensing details.\n")
    checks = "".join(f"{sha(p)}  {p.relative_to(root).as_posix()}\n"
                     for p in sorted(root.rglob("*")) if p.is_file())
    (assets / "SHA256SUMS").write_text(checks, encoding="utf8")
    suffix = ".tar.gz" if platform == "linux" else ".zip"
    archive = Path("target") / (name + suffix)
    temp = Path(tmp) / archive.name
    if platform == "linux":
        with tarfile.open(temp, "w:gz") as output:
            output.add(root, arcname=root.name)
    else:
        with zipfile.ZipFile(temp, "w", zipfile.ZIP_DEFLATED, compresslevel=3) as output:
            for p in root.rglob("*"):
                if p.is_file():
                    output.write(p, p.relative_to(tmp))
        with zipfile.ZipFile(temp) as check:
            if check.testzip() is not None:
                sys.exit("ZIP verification failed")
    temp.replace(archive)
    checksum = sha(archive)
    Path(str(archive) + ".sha256").write_text(f"{checksum}  {archive.name}\n")
    print(archive, checksum)

    # Single-file builds: one click-to-run file per platform, made from the same checked stage.
    # People keep and run this file as it is, so it carries only the app's name.
    app = "Yontu" if release else "Yontu-dev"
    if platform == "windows":
        single = Path("target") / f"{app}.exe"
        env = dict(os.environ, YONTU_EMBED_TOOLS=str((stage / "bin").resolve()))
        # Pin the embedded tools to the digests of the checked stage, like the folder build.
        for tool in ("ffmpeg", "ffprobe"):
            env.setdefault(f"YONTU_{tool.upper()}_SHA256", manifest[f"bin/{tool}.exe"])
        subprocess.run(["cargo", "build", "--locked", "--release", "-p", "yontu-desktop",
                        "--features", "single", "--target-dir", "target/single"], check=True, env=env)
        shutil.copy2("target/single/release/yontu-desktop.exe", single)
    elif platform == "macos":
        image = Path(tmp) / "dmg"
        image.mkdir()
        shutil.copytree(root, image / "Yontu.app", symlinks=True)
        (image / "Applications").symlink_to("/Applications")
        single = Path("target") / f"{app}.dmg"
        icns = root / "Contents/Resources/yontu.icns"
        if icns.is_file():
            # The volume icon ships inside the image; the custom-icon flag is set once mounted.
            shutil.copy2(icns, image / ".VolumeIcon.icns")
        draft = Path(tmp) / "draft.dmg"
        subprocess.run(["hdiutil", "create", "-volname", "Yontu", "-srcfolder", image,
                        "-fs", "HFS+", "-format", "UDRW", "-ov", draft], check=True)
        if icns.is_file():
            mount = Path(tmp) / "mount"
            mount.mkdir()
            subprocess.run(["hdiutil", "attach", draft, "-nobrowse", "-noautoopen",
                            "-mountpoint", mount], check=True)
            try:
                subprocess.run(["SetFile", "-a", "C", mount], check=True)
            finally:
                subprocess.run(["hdiutil", "detach", mount], check=True)
        subprocess.run(["hdiutil", "convert", draft, "-format", "UDZO", "-ov", "-o", single], check=True)
        subprocess.run(["hdiutil", "verify", single], check=True)
    else:
        machine = {"x64": "x86_64", "arm64": "aarch64"}[arch]
        # Stable upstream releases, pinned by the SHA-256 that GitHub publishes for each asset.
        pinned = {
            "appimagetool": ("https://github.com/AppImage/appimagetool/releases/download/1.9.1/appimagetool-{}.AppImage", {
                "x86_64": "ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0",
                "aarch64": "f0837e7448a0c1e4e650a93bb3e85802546e60654ef287576f46c71c126a9158"}),
            "runtime": ("https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-{}", {
                "x86_64": "2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d",
                "aarch64": "00cbdfcf917cc6c0ff6d3347d59e0ca1f7f45a6df1a428a0d6d8a78664d87444"}),
        }
        cache = Path("target/appimage")
        cache.mkdir(exist_ok=True)
        tools = {}
        for key, (url, digests) in pinned.items():
            path = cache / f"{key}-{machine}"
            if not path.is_file() or sha(path) != digests[machine]:
                subprocess.run(["curl", "-fsSL", "--retry", "3", "-o", path, url.format(machine)], check=True)
                if sha(path) != digests[machine]:
                    path.unlink()
                    sys.exit(f"Unexpected digest for {key}")
            path.chmod(0o755)
            tools[key] = path.resolve()
        appdir = Path(tmp) / "YONTU.AppDir"
        shutil.copytree(root, appdir, symlinks=True)
        run = appdir / "AppRun"
        run.write_text('#!/bin/sh\nHERE="$(dirname "$(readlink -f "$0")")"\nexec "$HERE/yontu-desktop" "$@"\n')
        run.chmod(0o755)
        icon = Path("assets/brand/yontu-256.png")
        if icon.is_file():
            # File managers and AppImage launchers read a PNG .DirIcon and the hicolor theme.
            themed = appdir / "usr/share/icons/hicolor/256x256/apps"
            themed.mkdir(parents=True)
            shutil.copy2(icon, themed / "yontu.png")
            shutil.copy2(icon, appdir / "yontu.png")
            shutil.copy2(icon, appdir / ".DirIcon")
        (appdir / "yontu.desktop").write_text(
            "[Desktop Entry]\nType=Application\nName=Yontu\nComment=Video converter and compressor\n"
            "Exec=yontu-desktop\nIcon=yontu\nCategories=AudioVideo;Video;\nTerminal=false\n")
        single = Path("target") / f"{app}.AppImage"
        # The tool is itself an AppImage. Extracting it avoids a FUSE requirement on the builder.
        env = dict(os.environ, ARCH=machine, APPIMAGE_EXTRACT_AND_RUN="1")
        subprocess.run([tools["appimagetool"], "--no-appstream", "--runtime-file", tools["runtime"],
                        appdir, single], check=True, env=env)
    Path(str(single) + ".sha256").write_text(f"{sha(single)}  {single.name}\n")
    print(single, sha(single))
