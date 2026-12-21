"""Verify native programs before staging them or publishing their hashes."""
import hashlib
import json
import os
import platform
import subprocess
import sys
from pathlib import Path


def sha(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def verify(root):
    system = {"darwin": "macos", "linux": "linux", "win32": "windows"}[sys.platform]
    arch = {"amd64": "x64", "x86_64": "x64", "arm64": "arm64", "aarch64": "arm64"}[platform.machine().lower()]
    target = f"{system}-{arch}"
    meta = json.loads((root / "media.json").read_text())
    here = Path(__file__).resolve().parent
    if (meta["target"] != target or meta["recipe_sha256"] != sha(here / "build.sh")
            or meta["lock_sha256"] != sha(here / "sources.lock")):
        raise ValueError("Media recipe, platform or source lock mismatch")
    for rel, digest in meta["sha256"].items():
        if sha(root / rel) != digest:
            raise ValueError(f"Checksum mismatch: {rel}")
    for name in ("configuration.txt", "media-source.tar.gz", "LICENSE"):
        if name not in meta["sha256"]:
            raise ValueError("Missing build entry " + name)
    for component in "ffmpeg x264 x265 opus vpx dav1d lame zlib".split():
        if not any(k.startswith(f"licenses/{component}/") for k in meta["sha256"]):
            raise ValueError("Missing notices for " + component)
    suffix = ".exe" if system == "windows" else ""
    tools = [root / (name + suffix) for name in ("ffmpeg", "ffprobe")]
    for p in tools:
        if p.name not in meta["sha256"]:
            raise ValueError("Missing build entry " + p.name)
    def run(exe, arg):
        result = subprocess.run([exe, "-hide_banner", arg], timeout=30, text=True,
                                stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
        if result.returncode:
            raise RuntimeError(f"{exe.name} {arg} failed ({result.returncode}): {result.stdout[-1200:]}")
        return result.stdout
    for exe in tools:
        exe.chmod(0o755)
        config = run(exe, "-buildconf").split()
        license_text = run(exe, "-L")
        if ("--enable-nonfree" in config or "nonfree" in license_text.lower()
                or "version 3 of the License" not in license_text
                or not {"--enable-gpl", "--enable-version3", "--disable-network"} <= set(config)):
            raise ValueError("Redistribution blocked: " + exe.name)
        print(run(exe, "-version").splitlines()[0], "GPL-3.0-or-later")
    ff = tools[0]
    encoders = {"libx264", "libx265", "libvpx-vp9", "libmp3lame", "libopus", "mpeg4", "mpeg2video",
                "wmv2", "aac", "wmav2", "ac3", "mp2", "mov_text", "subrip", "webvtt"}
    decoders = {"libdav1d", "h264", "hevc", "vp9", "mpeg2video"}
    accelerators = set()
    if system == "macos":
        encoders.add("h264_videotoolbox")
        accelerators.add("videotoolbox")
    else:
        encoders.add("h264_nvenc")
        accelerators.add("cuda")
        backends = ["cuvid"]
        if arch == "x64":
            backends.append("qsv")
            encoders.add("h264_qsv")
            accelerators.add("qsv")
        for backend in backends:
            decoders.update(f"{codec}_{backend}" for codec in ("av1", "vp9", "h264", "hevc", "mpeg2"))
        if system == "windows":
            encoders.add("h264_amf")
        else:
            encoders.add("h264_vaapi")
            accelerators.add("vaapi")
    for arg, required in (("-encoders", encoders), ("-decoders", decoders), ("-hwaccels", accelerators)):
        lines = [line.split() for line in run(ff, arg).splitlines()]
        i = 0 if arg == "-hwaccels" else 1
        missing = required - {row[i] for row in lines if len(row)>i}
        if missing:
            raise ValueError(f"Missing {arg}: {sorted(missing)}")
        print("PASS", arg, sorted(required))
    env = {"YONTU_MEDIA_LICENSE": "GPL-3.0-or-later"}
    for name, exe in zip(("FFMPEG", "FFPROBE"), tools):
        env["YONTU_" + name + "_SHA256"] = sha(exe)
    os.environ.update(env)
    if "GITHUB_ENV" in os.environ:
        with open(os.environ["GITHUB_ENV"], "a", encoding="utf8") as f:
            for key, value in env.items():
                print(f"{key}={value}", file=f)
    return meta


if __name__ == "__main__":
    verify(Path(sys.argv[1]).resolve())
