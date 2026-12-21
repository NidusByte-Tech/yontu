from pathlib import Path
import subprocess
import tempfile
import os

base = Path(os.getenv("YONTU_BIN", "target/YONTU-dev")).resolve()
suffix = ".exe" if os.name == "nt" else ""
ff = base / "bin" / ("ffmpeg" + suffix)
cli = base / ("yontu" + suffix)

def run(*args):
    return subprocess.check_output(args)

def hashes(path):
    data = run(ff, "-v", "error", "-i", path, "-map", "0", "-c", "copy", "-f", "streamhash", "-hash", "sha256", "-")
    return [line for line in data.splitlines() if line.startswith((b"0,", b"1,"))]

with tempfile.TemporaryDirectory() as d:
    source = Path(d) / "örnek & test.mkv"
    run(ff, "-v", "error", "-f", "lavfi", "-i", "testsrc2=s=320x180:d=2", "-f", "lavfi", "-i", "sine=d=2", "-c:v", "libx264", "-c:a", "aac", source)
    original = source.read_bytes()
    run(cli, "convert", source, "--copy-only")
    out = source.parent / "YONTU" / "örnek & test.mp4"
    before = out.read_bytes()
    assert len(hashes(source)) == 2 and hashes(source) == hashes(out)
    run(cli, "compress", source, "--profile", "balanced")
    assert original == source.read_bytes() and before == out.read_bytes()
    for p in (out, out.with_name("örnek & test (1).mp4")):
        run(ff, "-v", "error", "-xerror", "-i", p, "-f", "null", "-")
    print("PASS", len(original), len(before), p.stat().st_size)

    def reject(path, *options):
        dest = Path(d) / "rejected"
        result = subprocess.run([cli, "convert", path, "--out-dir", dest, *options],
                                capture_output=True, timeout=30)
        assert result.returncode != 0 and not dest.exists(), result

    reject(source, "--format", "webm", "--copy-only")
    multi = Path(d) / "multi.mkv"
    run(ff, "-v", "error", "-i", source, "-map", "0", "-map", "0:a", "-c", "copy", multi)
    run(cli, "convert", multi, "--copy-only")
    assert hashes(multi) == hashes(out.parent / "multi.mp4")
    reject(multi, "--format", "avi")
    hdr = Path(d) / "hdr.mkv"
    run(ff, "-v", "error", "-i", source, "-c:v", "copy", "-bsf:v",
        "h264_metadata=transfer_characteristics=16:colour_primaries=9:matrix_coefficients=9", "-an", hdr)
    assert b"smpte2084" in run(cli, "probe", hdr, "--json")
    reject(hdr, "--format", "webm")
    silent = Path(d) / "silent.mov"
    run(ff, "-v", "error", "-i", source, "-an", "-c:v", "copy", silent)
    run(cli, "convert", silent, "--format", "webm")
    assert len(hashes(out.parent / "silent.webm")) == 1
    audio = Path(d) / "audio.mkv"
    run(ff, "-v", "error", "-i", source, "-c:v", "copy", "-c:a", "libopus", audio)
    run(cli, "convert", audio)
    assert hashes(audio)[0] == hashes(out.parent / "audio.mp4")[0]
    print("PASS copy-only, multi-audio, HDR tag, silent video, audio-only transcode")
