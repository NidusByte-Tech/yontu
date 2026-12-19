"""Collect corresponding media sources before any binary leaves the build runner."""
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tarfile
import tempfile


def sha(p):
    with p.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def main(target):
    base = Path("target") / ("media-" + target)
    recipe = Path(__file__).resolve().parent
    out = base / "tools"
    config = (out / "configuration.txt").read_text()
    if "--enable-nonfree" in config or not all(k in config for k in ("--enable-gpl", "--enable-version3")):
        sys.exit("Refusing non-GPL tool configuration")
    components = "zlib opus lame dav1d vpx x264 x265 ffmpeg".split()
    if not target.startswith("macos"):
        components.append("nvcodec")
        if target.endswith("x64"):
            components.append("vpl")
    if target == "windows-x64":
        components.append("amf")
    lock = (recipe / "sources.lock").read_text()
    with tempfile.TemporaryDirectory() as tmp:
        folder = Path(tmp) / "media"
        archives = folder / "archives"
        archives.mkdir(parents=True)
        for name in ("build.sh", "mingw.ini", "README.md", "bundle.py"):
            shutil.copyfile(recipe / name, folder / name)
        shutil.copyfile(recipe / "sources.lock", folder / "upstream.lock")
        for n in components:
            src = base / "download" / (n + ".tar")
            dest = archives / src.name
            expected = next(line.split()[1] for line in lock.splitlines() if line.startswith(n + " "))
            if sha(src) != expected or not any((out / "licenses" / n).iterdir()):
                sys.exit("Incomplete source or license for " + n)
            if n == "amf":
                # Only the MIT headers and notice were used. Omit SDK examples and binaries.
                with tarfile.open(src) as original, tarfile.open(dest, "w:gz") as slim:
                    for item in original:
                        rel = item.name.partition("/")[2]
                        if item.isfile() and (rel == "LICENSE.txt" or rel.startswith("amf/public/include/")):
                            slim.addfile(item, original.extractfile(item))
                lock = lock.replace(expected, sha(dest))
            else:
                shutil.copyfile(src, dest)
        (folder / "sources.lock").write_text(lock)
        (folder / "target.txt").write_text(target + "\n")
        shutil.copyfile(out / "configuration.txt", folder / "configuration.txt")
        with tarfile.open(out / "media-source.tar.gz", "w:gz", compresslevel=3) as tar:
            tar.add(folder, "media")
    files = {p.relative_to(out).as_posix():sha(p) for p in sorted(out.rglob("*"))
             if p.is_file() and p.name != "media.json"}
    manifest = dict(target=target, sha256=files, license="GPL-3.0-or-later",
                    recipe_sha256=sha(recipe / "build.sh"), lock_sha256=sha(recipe / "sources.lock"))
    (out / "media.json").write_text(json.dumps(manifest, indent=2) + "\n")
    print("Built", target, "with corresponding sources", files["media-source.tar.gz"])


if __name__ == "__main__":
    main(sys.argv[1])
