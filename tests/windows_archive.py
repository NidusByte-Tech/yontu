"""Check a locally generated YONTU ZIP without system FFmpeg on PATH."""
import hashlib
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import zipfile


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


archive = Path(sys.argv[1]).resolve()
assert digest(archive) == Path(str(archive) + ".sha256").read_text().split()[0]
with tempfile.TemporaryDirectory(prefix="YONTU deneme ") as tmp:
    with zipfile.ZipFile(archive) as package:
        package.extractall(tmp)
    folder = Path(tmp) / archive.stem
    for line in (folder / "SHA256SUMS").read_text().splitlines():
        checksum, item = line.split("  ", 1)
        assert digest(folder / item) == checksum, item
    env = dict(os.environ, PATH=str(Path(os.environ["SystemRoot"]) / "System32"))
    ff = folder / "bin/ffmpeg.exe"
    cli = folder / "yontu.exe"
    source = Path(tmp) / "örnek.mkv"
    def run(*args):
        subprocess.run(args, cwd=tmp, env=env, check=True, timeout=90)
    run(ff, "-v", "error", "-f", "lavfi", "-i", "testsrc2=s=640x360:d=2",
        "-c:v", "libx264", source)
    before = digest(source)
    run(cli, "compress", source, "--engine", "auto", "--decoder", "auto")
    run(ff, "-v", "error", "-xerror", "-i", source.parent / "YONTU/örnek.mp4", "-f", "null", "-")
    assert digest(source) == before
    print("PASS archive, payload hashes, compression, full decode and source integrity")
