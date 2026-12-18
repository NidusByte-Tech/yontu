"""Prepare a pinned, self-contained FFmpeg pair for private Unix test builds."""
from pathlib import Path
import hashlib
import os
import platform
import subprocess
import sys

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
    "linux-x64": (
        "e7e7fb30477f717e6f55f9180a70386c62677ef8a4d4d1a5d948f4098aa3eb99",
        "4f231a1960d83e403d08f7971e271707bec278a9ae18e21b8b5b03186668450d",
        "8ceb4b9ee5adedde47b31e975c1d90c73ad27b6b165a1dcd80c7c545eb65b903"),
    "linux-arm64": (
        "6bb182d0d75d23028db82e9e4f723ca69b853d055698486e6984ddb2c06fb8ce",
        "d17ae9b4c297d48e2521ba14e417bb0537c6ff77c584cdbcd6bb0d8d0307a2e8",
        "8ceb4b9ee5adedde47b31e975c1d90c73ad27b6b165a1dcd80c7c545eb65b903"),
}

arch = {"arm64":"arm64","aarch64":"arm64","x86_64":"x64"}[platform.machine()]
key = f"{sys.platform}-{arch}"
dest = Path("target/native-tools")
dest.mkdir(exist_ok=True, parents=True)
for name, expected in zip(("ffmpeg","ffprobe","LICENSE"), DIGESTS[key], strict=True):
    filename = key + ".LICENSE" if name == "LICENSE" else f"{name}-{key}"
    path = dest / name
    subprocess.run(["curl", "-fsSL", "--retry", "3", "-o", path, f"{RELEASE}/{filename}"], check=True)
    with path.open("rb") as f:
        if hashlib.file_digest(f, "sha256").hexdigest() != expected:
            sys.exit(f"Unexpected digest for {filename}")
    if name != "LICENSE":
        path.chmod(0o755)
        version = subprocess.check_output([path, "-version"], text=True)
        print(key, version.splitlines()[0])
        env_key = f"YONTU_{name.upper()}_SHA256"
        os.environ[env_key] = expected
        if "GITHUB_ENV" in os.environ:
            with open(os.environ["GITHUB_ENV"],"a") as env:
                print(f"{env_key}={expected}", file=env)
subprocess.run([sys.executable, "packaging/stage.py", dest], check=True)
