"""Run real CPU and available hardware encoders against a small local fixture."""
import json
import os
from pathlib import Path
import subprocess
import tempfile

base = Path(os.getenv("YONTU_BIN", "target/YONTU-dev")).resolve()
suffix = ".exe" if os.name == "nt" else ""
ff = base / "bin" / ("ffmpeg" + suffix)
cli = base / ("yontu" + suffix)

def run(*cmd):
    result = subprocess.run(cmd, capture_output=True, timeout=90)
    assert result.returncode == 0, result.stderr
    return result

with tempfile.TemporaryDirectory() as d:
    src = Path(d) / "ölçek testi.mkv"
    run(ff, "-v", "error", "-f", "lavfi", "-i", "testsrc2=s=640x360:r=25:d=3",
        "-f", "lavfi", "-i", "sine=d=3", "-c:v", "libx264", "-c:a", "aac", src)
    report = run(cli, "hardware").stdout.decode()
    print(report)
    def check(label, ext, codec, size, fps, *args):
        dest = Path(d) / label
        r = run(cli, "compress", src, "--format", ext, "--profile", "custom",
                "--out-dir", dest, *args)
        output = dest / src.with_suffix("." + ext).name
        video, audio = json.loads(run(cli, "probe", output, "--json").stdout)["streams"]
        assert video["codec_name"] == codec and audio["codec_name"] == "aac"
        assert (video["width"], video["height"]) == size
        assert video["avg_frame_rate"] == fps
        run(ff, "-v", "error", "-xerror", "-i", output, "-f", "null", "-")
        print(label, r.stderr.decode().strip(), size, fps)
        return r.stderr

    check("cpu", "mp4", "h264", (640, 360), "25/1", "--engine", "cpu",
          "--max-height", "1080", "--crf", "22", "--threads", "2")
    check("hevc", "mkv", "hevc", (640, 360), "25/1", "--codec", "hevc", "--crf", "27")
    check("auto", "mp4", "h264", (512, 288), "20/1", "--engine", "auto",
          "--max-height", "288", "--fps", "20", "--video-kbps", "900", "--audio-kbps", "96")
    for line in report.splitlines():
        name = line.partition(" |")[0].split()[-1].lower()
        if "encode=true" in line:
            log = check(name, "mp4", "h264", (640, 360), "25/1", "--engine", name)
            assert ("h264_" + name).encode() in log
        else:
            result = subprocess.run([cli, "compress", src, "--engine", name], capture_output=True, timeout=90)
            assert result.returncode != 0
    for options in (["--crf", "23", "--video-kbps", "500"], ["--fps", "300"],
                    ["--codec", "hevc", "--format", "mp4"], ["--engine", "qsv", "--crf", "20"]):
        assert subprocess.run([cli, "compress", src, *options], capture_output=True).returncode != 0
    assert not (src.parent / "YONTU").exists()
    print("PASS advanced settings")
