"""Verify decoding with staged tools. Explicit devices are required when passed."""
from pathlib import Path
import tempfile
import subprocess
import os
import sys

base = Path(os.getenv("YONTU_BIN", "target/YONTU-dev")).resolve()
suffix = ".exe" if os.name == "nt" else ""
cli = base / ("yontu" + suffix)
ff = base / "bin" / ("ffmpeg" + suffix)
probe = base / "bin" / ("ffprobe" + suffix)

def run(*args):
    r = subprocess.run(args, capture_output=True, timeout=120)
    assert r.returncode == 0, (args, r.stderr[-800:])
    return r

def audio(path):
    return run(ff, "-v", "error", "-i", path, "-map", "0:a", "-c", "copy",
               "-f", "hash", "-hash", "sha256", "-").stdout

def count(path):
    return int(run(probe, "-v", "error", "-select_streams", "v:0", "-count_frames",
                   "-show_entries", "stream=nb_read_frames", "-of", "csv=p=0", path).stdout)

codecs = {"h264": ["libx264"], "hevc": ["libx265", "-preset", "ultrafast"],
          "vp9": ["libvpx-vp9", "-deadline", "realtime", "-cpu-used", "6"],
          "av1": ["copy"], "mpeg2": ["mpeg2video"]}
devices = sys.argv[1:] or ["cpu", "auto"]
names = {"nvdec": "NVIDIA NVDEC", "qsv": "Intel QSV", "cpu": "CPU"}
with tempfile.TemporaryDirectory() as folder:
    root = Path(folder)
    for codec, args in codecs.items():
        src = root / (codec + ".mkv")
        # Test decoding even when the platform lacks an AV1 encoder.
        # Fixture: testsrc2=s=320x180:r=25:d=1 -c:v libaom-av1 -cpu-used 8 -crf 38
        video = (["-i", Path(__file__).parent / "fixtures/av1.ivf"] if codec == "av1"
                 else ["-f", "lavfi", "-i", "testsrc2=s=640x360:r=25:d=1"])
        run(ff, "-v", "error", *video,
            "-f", "lavfi", "-i", "sine=d=1", "-c:v", *args, "-c:a", "aac", src)
        digest = audio(src)
        for d in devices:
            dest = root / d
            result = run(cli, "compress", src, "--decoder", d, "--out-dir", dest)
            log = result.stderr.decode()
            if d in names:
                assert names[d] in log, log
            output = dest / (codec + ".mp4")
            assert count(output) == 25, (codec, d, count(output))
            assert audio(output) == digest
            print(codec, d, log.strip(), flush=True)
    invalid = root / "invalid"
    result = subprocess.run([cli, "compress", src, "--decoder", "invalid", "--out-dir", invalid],
                            capture_output=True)
    assert result.returncode == 2 and not invalid.exists()
    print("PASS frames and AAC hashes")
