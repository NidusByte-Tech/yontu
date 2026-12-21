"""Release acceptance checks. Set YONTU_BIN to a directory containing both CLI and bin/."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

root = Path(os.getenv("YONTU_BIN", "target/release")).resolve()
ext = ".exe" if os.name == "nt" else ""
cli = root / ("yontu" + ext)
ff = root / "bin" / ("ffmpeg" + ext)
probe = root / "bin" / ("ffprobe" + ext)


def run(*args, reject=False):
    p = subprocess.run(args, capture_output=True, timeout=900)
    if p.returncode not in ((3, 4, 5) if reject else (0,)):
        raise RuntimeError(args, p.returncode, p.stderr.decode(errors="replace")[-600:])
    return p.stdout


def create(path, video, *options):
    run(ff, "-v", "error", "-f", "lavfi", "-i", video, *options,
        "-c:v", "libx264", "-preset", "ultrafast", "-c:a", "aac", path)


def digest(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def packets(path):
    data = json.loads(run(probe, "-v", "error", "-show_packets", "-show_data_hash",
                          "sha256", "-of", "json", path))["packets"]
    return {i: [p["data_hash"] for p in data if p["stream_index"] == i] for i in (0, 1)}


def size_test(tmp):
    src = tmp / "600s.mkv"
    create(src, "testsrc2=s=640x360:r=15:d=600", "-f", "lavfi", "-i", "sine=d=600")
    before = digest(src)
    for strict in (False, True):
        folder = tmp / str(strict)
        run(cli, "compress", src, "--out-dir", folder, "--target-mb", "100",
            *(["--strict-max"] if strict else []))
        out = folder / "600s.mp4"
        size = out.stat().st_size
        print("strict" if strict else "normal", size, flush=True)
        assert (0 < size <= 100_000_000 if strict else 95_000_000 <= size <= 105_000_000)
        run(ff, "-v", "error", "-xerror", "-i", out, "-f", "null", "-")
        assert digest(src) == before


def cases(tmp):
    src = tmp / "İş & (örnek) % !.mkv"
    video = "testsrc2=s=180x320:r=24:d=2"
    create(src, video, "-f", "lavfi", "-i", "sine=d=2")
    before = digest(src)
    dest = tmp / "YONTU" / src.with_suffix(".mp4").name
    run(cli, "convert", src, "--copy-only")
    original = packets(src)
    assert all(original.values()) and original == packets(dest)
    keep = digest(dest)
    run(cli, "convert", src, "--copy-only")
    assert digest(dest) == keep and digest(src) == before
    assert len(list(dest.parent.glob("*.mp4"))) == 2
    run(cli, "convert", src, "--copy-only", "--out-dir", dest, reject=True)
    assert digest(dest) == keep and digest(src) == before
    print("PASS packet hashes, paths and collision")
    for name, opts in [
        ("silent", []),
        ("vfr", ["-vf", "select='if(lt(t,1),1,mod(n,2))'", "-fps_mode", "vfr"]),
        ("hdr", ["-x264-params", "transfer=smpte2084:colorprim=bt2020", "-pix_fmt", "yuv420p10le"]),
        ("multi", ["-f", "lavfi", "-i", "sine=d=2", "-map", "0:v", "-map", "1:a", "-map", "1:a"]),
        ("corrupt", None),
    ]:
        path = tmp / (name + ".mkv")
        if opts is None:
            path.write_bytes(b"invalid")
        else:
            create(path, video, *opts)
        before = digest(path)
        reject = name in ("hdr", "corrupt")
        if name == "hdr":
            stream = json.loads(run(probe, "-v", "error", "-show_streams", "-of", "json", path))["streams"][0]
            assert stream["color_transfer"] == "smpte2084" and stream["pix_fmt"] == "yuv420p10le"
        run(cli, "compress", path, "--decoder", "cpu", reject=reject)
        out = dest.parent / (name + ".mp4")
        assert digest(path) == before and out.exists() != reject
        if not reject:
            def times(p):
                frames = json.loads(run(probe, "-v", "error", "-select_streams", "v",
                                        "-show_frames", "-show_streams",
                                        "-of", "json", p))
                stream, = frames["streams"]
                assert (stream["width"], stream["height"]) == (180, 320)
                return [float(f["pts_time"]) for f in frames["frames"]]
            a, b = times(path), times(out)
            assert len(a) == len(b) and max(abs(x-y) for x, y in zip(a, b)) < .002
        if name == "multi":
            assert packets(path)[1] == packets(out)[1]
            streams = json.loads(run(probe, "-v", "error", "-show_streams", "-of", "json", out))["streams"]
            assert [s["codec_name"] for s in streams] == ["h264", "aac", "aac"], streams
            run(cli, "convert", path, "--format", "avi", reject=True)
            assert not (dest.parent / "multi.avi").exists()
        print("PASS", name)


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as folder:
        (size_test if "--size" in sys.argv else cases)(Path(folder))
