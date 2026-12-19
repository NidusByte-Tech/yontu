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
if platform == "windows":
    notices.append("Gyan 9.1 essentials build https://www.gyan.dev/ffmpeg/builds/ | see LICENSE")
elif "LICENSE" in manifest:
    source = ("BtbN/FFmpeg-Builds/releases/tag/autobuild-2026-12-18-12-47"
              if platform == "linux" and arch == "x64" else "eugeneware/ffmpeg-static/releases/tag/b6.1.1")
    notices.append(f"Media tools: https://github.com/{source} | see LICENSE")
else:
    notices.append("Native development tools may need system libraries. Not a standalone release.")
with tempfile.TemporaryDirectory(dir="target") as tmp:
    root = Path(tmp) / ("YONTU.app" if platform == "macos" else name)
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
            "CFBundleName":"YONTU", "CFBundlePackageType":"APPL",
            "CFBundleIdentifier":"com.nidusbyte.yontu", "CFBundleVersion":version,
            "CFBundleShortVersionString":version, "NSHighResolutionCapable":True}))
    (assets / "THIRD_PARTY.txt").write_text("\n".join(notices), encoding="utf8")
    profile = "release" if release else "debug"
    revision = subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip()
    build_notice = ("Unsigned release build. macOS package is not notarized."
                    if public_release else f"Unsigned {profile} build. Private testing only.")
    (assets / "BUILD.txt").write_text(
        f"{name}\n{host}\n{revision}\n{build_notice}\n"
        "LICENSE covers FFmpeg only. See README.md for limitations.\n")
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
