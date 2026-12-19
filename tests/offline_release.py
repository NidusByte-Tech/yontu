"""Run only on disposable runners. Never execute a package before checking its pinned hash."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import socket
import subprocess
import sys
import time
import tarfile

base = Path("target/offline").resolve()
install = base / "install"
work = base / "work"
logs = base / "results"
win = os.name == "nt"
mac = sys.platform == "darwin"
suffix = ".exe" if win else ""



def sha(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def connect(ip):
    with socket.create_connection((ip, 443), timeout=6):
        pass


def prepare():
    archive, = [p for p in base.glob("YONTU-*") if p.suffix in (".gz", ".zip")]
    source = base / ("Sources-" + archive.name[6:].removesuffix(".zip").removesuffix(".tar.gz") + ".tar.gz")
    for file in (archive, source):
        assert Path(str(file)+".sha256").read_text().split() == [sha(file), file.name]
    with tarfile.open(source) as tar:
        files = set(tar.getnames())
        assert not any(n.startswith("source/assets/brand/") for n in files)
        assert {"source/LICENSE", "source/LICENSING.md", "source/Cargo.lock",
                "source/.cargo/config.toml", "source/vendor", "source/media-source.tar.gz"} <= files
        with tar.extractfile("source/media-source.tar.gz") as stream:
            digest = hashlib.file_digest(stream, "sha256").hexdigest()
    (base / "media-digest").write_text(digest)
    for folder in (install, work, logs, work / "home", work / "empty"):
        folder.mkdir()
    if mac:
        subprocess.run(["ditto", "-x", "-k", archive, install], check=True)
    else:
        shutil.unpack_archive(archive, install)
    # The same address must be reachable before, and unreachable during, isolation.
    ip = socket.gethostbyname("api.github.com")
    connect(ip)
    (work / "address").write_text(ip)
    if not win:
        for path in [*install.rglob("*"), install]:
            path.chmod(path.stat().st_mode & ~0o222)
    print("PASS pinned archive and positive network control", archive.name)


def check():
    try:
        connect((work / "address").read_text())
    except OSError as err:
        print("PASS isolated network control", type(err).__name__, err.errno)
    else:
        raise AssertionError("Network reachable")
    root, = install.iterdir()
    binary = root / "Contents/MacOS" if mac else root
    assets = root / "Contents/Resources" if mac else root
    for folder in (install, binary):
        try:
            (folder / "write-probe").touch(exist_ok=False)
        except PermissionError:
            continue
        raise AssertionError(f"Writable install: {folder}")
    print("PASS read-only directory")
    paths = sorted(install.rglob("*"))
    meta = json.loads((assets / "media/media.json").read_text())
    assert meta["license"] == "GPL-3.0-or-later"
    assert meta["sha256"]["media-source.tar.gz"] == (base / "media-digest").read_text()
    for name, expected in meta["sha256"].items():
        if name != "media-source.tar.gz":
            folder = binary / "bin" if name.startswith("ff") else assets / "media"
            assert sha(folder / name) == expected
    assert (assets / "LICENSE").read_text() == Path("LICENSE").read_text()
    assert "GPL-3.0-or-later" in (assets / "LICENSING.md").read_text(encoding="utf8")
    assert (assets / "THIRD_PARTY.txt").stat().st_size > 10000
    print("PASS licensing, matching source and media checksums")
    manifest = (assets / "SHA256SUMS").read_text().splitlines()

    def verify():
        assert paths == sorted(install.rglob("*"))
        for line in manifest:
            expected, item = line.split("  ", 1)
            assert sha(root / item) == expected
    verify()
    env = dict(os.environ, HOME=str(work / "home"), PATH=str(work / "empty"))
    if win:
        env.update(USERPROFILE=env["HOME"], PATH=str(Path(os.environ["SystemRoot"]) / "System32"))
    for tool in ("ffmpeg", "ffprobe"):
        assert shutil.which(tool, path=env["PATH"]) is None
    cli = binary / ("yontu" + suffix)
    desktop = binary / ("yontu-desktop" + suffix)
    ff = binary / "bin" / ("ffmpeg" + suffix)
    probe = binary / "bin" / ("ffprobe" + suffix)

    def run(*args):
        return subprocess.check_output(args, env=env, cwd=work, timeout=90)
    for tool in (ff, probe):
        for option in ("-version", "-buildconf", "-L", "-codecs"):
            data = run(tool, "-hide_banner", option)
            (logs / (tool.stem + option + ".txt")).write_bytes(data)
    src = work / "çevrimdışı test.mkv"
    run(ff, "-v", "error", "-f", "lavfi", "-i", "testsrc2=s=480x270:r=24:d=3",
        "-f", "lavfi", "-i", "sine=d=3", "-c:v", "libx264", "-c:a", "aac", src)
    original = sha(src)
    with subprocess.Popen([desktop], env=env, cwd=work) as app:
        try:
            time.sleep(4)
            assert app.poll() is None, app.returncode
            for action, opts in [("convert", ["--copy-only"]), ("compress", ["--decoder", "cpu"])]:
                out = work / action
                run(cli, action, src, *opts, "--out-dir", out)
                video = out / src.with_suffix(".mp4").name
                streams = json.loads(run(cli, "probe", video, "--json"))["streams"]
                assert [s["codec_name"] for s in streams] == ["h264", "aac"]
                run(ff, "-v", "error", "-xerror", "-i", video, "-f", "null", "-")
                assert original == sha(src)
                print("PASS", action, "full decode, source intact", video.stat().st_size)
            assert app.poll() is None, app.returncode
            print("PASS desktop stayed alive during offline CLI operations")
        finally:
            if app.poll() is None:
                app.terminate()
                app.wait(timeout=15)
    verify()
    print("PASS install unchanged")


if __name__ == "__main__":
    {"prepare": prepare, "check": check}[sys.argv[1]]()
