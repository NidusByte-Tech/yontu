"""Prepare a pinned, self-contained FFmpeg pair for private Unix test builds."""
from pathlib import Path
import hashlib
import os
import platform
import subprocess
import sys
import tarfile
import shutil

RELEASE = "https://github.com/eugeneware/ffmpeg-static/releases/download/b6.1.1"
# Upstream release asset SHA-256, in ffmpeg / ffprobe / license order.
DIGESTS = {
    "darwin-arm64": (
        "a90e3db6a3fd35f6074b013f948b1aa45b31c6375489d39e572bea3f18336584",
        "bb2db6f5d8cef919da12fbf592119a987202a8c060a886f3cab091f9cab90b64",
        "cb48bf09a11f5fb576cddb0431c8f5ed0a60157a9ec942adffc13907cbe083f2"),
    "darwin-x64": (
        "ebdddc936f61e14049a2d4b549a412b8a40deeff6540e58a9f2a2da9e6b18894",
        "fa3add0ce901f7241abe0dfc0155d958fc834aca3f8ce61f87cc712ae669c1e0",
        "2e1d16c72fd74e12063776371da757322f8b77589386532f4fd8634bde7de1af"),
    "linux-arm64": (
        "6bb182d0d75d23028db82e9e4f723ca69b853d055698486e6984ddb2c06fb8ce",
        "d17ae9b4c297d48e2521ba14e417bb0537c6ff77c584cdbcd6bb0d8d0307a2e8",
        "8ceb4b9ee5adedde47b31e975c1d90c73ad27b6b165a1dcd80c7c545eb65b903"),
}

arch = {"arm64":"arm64","aarch64":"arm64","x86_64":"x64"}[platform.machine()]
key = f"{sys.platform}-{arch}"
dest = Path("target/native-tools")
dest.mkdir(exist_ok=True, parents=True)
def download(url, path, expected):
    subprocess.run(["curl", "-fsSL", "--retry", "3", "-o", path, url], check=True)
    with path.open("rb") as f:
        if hashlib.file_digest(f, "sha256").hexdigest() != expected:
            sys.exit(f"Unexpected digest for {url}")

if key == "linux-x64":
    # The original static x64 pair failed MPEG-TS verification on the native host.
    archive = dest / "ffmpeg.tar.xz"
    download("https://github.com/BtbN/FFmpeg-Builds/releases/download/autobuild-2026-12-18-12-47/"
             "ffmpeg-n8.1.4-43-gfc652537fd-linux64-gpl-8.1.tar.xz", archive,
             "268c09feb9b8ce794f5d4321a8623de1859f8ab1547a0bdeb70673a080654c6a")
    with tarfile.open(archive, "r|xz") as tar:
        for member in tar:
            item = Path(member.name)
            if not member.isfile():
                continue
            if item.parent.name == "bin" and item.name in ("ffprobe", "ffmpeg"):
                name = item.name
            elif item.stem.upper() in ("LICENSE", "COPYING"):
                name = "LICENSE"
            else:
                continue
            with tar.extractfile(member) as src, (dest / name).open("wb") as out:
                shutil.copyfileobj(src, out)
    if not (dest / "LICENSE").is_file():
        sys.exit("Missing FFmpeg license")
else:
    for name, expected in zip(("ffmpeg","ffprobe","LICENSE"), DIGESTS[key], strict=True):
        filename = key + ".LICENSE" if name == "LICENSE" else f"{name}-{key}"
        download(f"{RELEASE}/{filename}", dest / name, expected)

for name in ("ffmpeg", "ffprobe"):
    path = dest / name
    path.chmod(0o755)
    version = subprocess.check_output([path, "-version"], text=True)
    print(key, version.splitlines()[0])
    env_key = f"YONTU_{name.upper()}_SHA256"
    with path.open("rb") as f:
        expected = hashlib.file_digest(f, "sha256").hexdigest()
    os.environ[env_key] = expected
    if "GITHUB_ENV" in os.environ:
        with open(os.environ["GITHUB_ENV"],"a") as env:
            print(f"{env_key}={expected}", file=env)
if "--tools-only" not in sys.argv:
    subprocess.run([sys.executable, "packaging/stage.py", dest], check=True)
