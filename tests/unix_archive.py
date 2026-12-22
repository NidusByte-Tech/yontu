"""Validate a freshly extracted, locally built Unix archive without system media tools."""
from pathlib import Path
import hashlib
import os
import platform
import plistlib
import subprocess
import sys
import tempfile
import time

mac = sys.platform == "darwin"
archive = Path(sys.argv[1]) if len(sys.argv) == 2 else None
if archive is None:
    archive, = Path("target").glob("YONTU-*-dev-macos-*.zip" if mac else "YONTU-*-dev-linux-*.tar.gz")

def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()

assert digest(archive) == Path(str(archive)+".sha256").read_text().split()[0]
with tempfile.TemporaryDirectory(prefix="YONTU deneme ") as temp:
    tmp = Path(temp)
    if mac:
        subprocess.run(["ditto", "-x", "-k", archive, tmp], check=True)
        root = tmp / "Yontu.app"
        binary = root / "Contents/MacOS"
        assets = root / "Contents/Resources"
        plist = plistlib.loads((root / "Contents/Info.plist").read_bytes())
        assert plist["CFBundleExecutable"] == "yontu-desktop"
        assert (assets / plist["CFBundleIconFile"]).is_file()
    else:
        subprocess.run(["tar","-xzf",archive,"-C",tmp],check=True)
        root = binary = assets = tmp / archive.name.removesuffix(".tar.gz")
    for line in (assets/"SHA256SUMS").read_text().splitlines():
        expected, rel = line.split("  ",1)
        assert digest(root / rel) == expected, rel
    cli = binary / "yontu"
    desktop = binary / "yontu-desktop"
    ff = binary / "bin/ffmpeg"
    for tool in [ff, binary/"bin/ffprobe", cli, desktop]:
        assert os.access(tool,os.X_OK), tool
        desc = subprocess.check_output(["file",tool],text=True)
        print(desc)
        assert platform.machine().replace("aarch64","arm64") in desc.replace("x86-64","x86_64").replace("aarch64","arm64")
        if mac:
            deps = subprocess.check_output(["otool","-L",tool],text=True)
            assert "/opt/homebrew/" not in deps and "/usr/local/" not in deps
        else:
            deps = subprocess.run(["ldd",tool],text=True,capture_output=True)
            assert "not found" not in deps.stdout
    home = tmp / "home"
    home.mkdir()
    env = dict(os.environ, PATH=str(tmp / "empty"), HOME=str(home))
    env.pop("XDG_CONFIG_HOME", None)
    def run(*cmd):
        subprocess.run(cmd, env=env, cwd=tmp, check=True, timeout=90)
    src = tmp / "örnek video.mkv"
    run(ff,"-v","error","-f","lavfi","-i","testsrc2=s=320x180:d=2","-c:v","libx264",src)
    before = digest(src)
    run(cli,"compress",src,"--decoder","cpu")
    run(ff,"-v","error","-xerror","-i",tmp/"YONTU/örnek video.mp4","-f","null","-")
    assert digest(src)==before
    with subprocess.Popen([desktop], cwd=tmp, env=env) as app:
        try:
            time.sleep(4)
            assert app.poll() is None, f"Desktop exited early: {app.returncode}"
            assert (home / ("Library/Application Support/Yontu" if mac else ".config/yontu")).is_dir()
            assert not (tmp / "config").exists() and not (binary / "config").exists()
        finally:
            if app.poll() is None:
                app.terminate()
                app.wait(timeout=15)
    print("PASS native desktop startup and per-user settings folder")
    print("PASS extracted archive, payload digests, isolated PATH, video processing and full decode")
