"""Cutting, muting, rotating and saving only the sound."""
import array
from concurrent.futures import ThreadPoolExecutor
import json
import os
from pathlib import Path
import subprocess
import tempfile

base = Path(os.getenv("YONTU_BIN", "target/YONTU-dev")).resolve()
suffix = ".exe" if os.name == "nt" else ""
ff, fp = (base / "bin" / (n + suffix) for n in ("ffmpeg", "ffprobe"))
cli = base / ("yontu" + suffix)
WHITE = 8.0  # The picture turns white and a tone starts at this second.
SOURCES = {
    "mp4": ("libx264", "aac"), "mkv": ("libx264", "aac"), "mov": ("libx264", "aac"),
    "flv": ("libx264", "aac"), "ts": ("libx264", "aac"), "mpg": ("mpeg2video", "mp2"),
    "avi": ("mpeg4", "libmp3lame"), "wmv": ("wmv2", "wmav2"),
}


def ffmpeg(*args):
    subprocess.run([ff, "-v", "error", "-y", *args], check=True)


def yontu(*args, code=0):
    done = subprocess.run([cli, "--lang", "en", *args], capture_output=True, text=True,
                          encoding="utf8", timeout=180)
    assert done.returncode == code, (args, done.returncode, done.stderr)
    return Path(done.stdout.strip()) if code == 0 else done.stderr


def probe(path):
    return json.loads(subprocess.check_output(
        [fp, "-v", "error", "-show_streams", "-show_chapters", "-show_format", "-of", "json", path]))


def codecs(path):
    return [s["codec_name"] for s in probe(path)["streams"]]


def length(path):
    return float(probe(path)["format"]["duration"])


def moments(path):
    """Seconds from the first picture to the white picture and to the tone, and the frame count."""
    frames = json.loads(subprocess.check_output(
        [fp, "-v", "error", "-select_streams", "v:0", "-show_entries", "frame=best_effort_timestamp_time", "-of", "json", path]))
    times = [float(f["best_effort_timestamp_time"]) for f in frames["frames"]]
    light = subprocess.check_output([ff, "-v", "error", "-i", path, "-map", "0:v:0", "-vf", "scale=1:1:flags=area",
                                     "-pix_fmt", "gray", "-fps_mode", "passthrough", "-f", "rawvideo", "-"])
    assert len(light) == len(times), (path, len(light), len(times))
    white = next(t for t, x in zip(times, light) if x > 170)
    start = float(probe(path)["format"]["start_time"])
    sound = array.array("h", subprocess.check_output(
        [ff, "-v", "error", "-i", path, "-map", "0:a:0", "-ac", "1", "-ar", "8000",
         "-af", "aresample=async=1:first_pts=0", "-f", "s16le", "-"]))
    tone = next(i for i, x in enumerate(sound) if abs(x) > 3000) / 8000
    return white - times[0], tone - (times[0] - start), len(times)


def lines(path):
    """Start and end of every subtitle line, in seconds from the first picture."""
    def read(stream, show):
        return json.loads(subprocess.check_output([fp, "-v", "error", "-select_streams", stream, "-show_entries",
                                                   show, "-of", "json", path]))
    first = float(read("v:0", "frame=best_effort_timestamp_time")["frames"][0]["best_effort_timestamp_time"])
    # MP4 fills the gaps between lines with empty two-byte packets.
    shown = [(float(p["pts_time"]) - first, float(p["duration_time"]))
             for p in read("s:0", "packet=pts_time,duration_time,size")["packets"] if int(p["size"]) > 2]
    return [(start, start + duration) for start, duration in shown]


def pixel(path, x, y):
    return subprocess.check_output([ff, "-v", "error", "-i", path, "-map", "0:v:0", "-frames:v", "1", "-vf",
                                    f"crop=8:8:{x}:{y},scale=1:1", "-pix_fmt", "gray", "-f", "rawvideo", "-"])[0]


def source(folder, ext):
    video, audio = SOURCES[ext]
    path = folder / f"clip.{ext}"
    ffmpeg("-f", "lavfi", "-i", f"color=black:s=320x180:r=25:d=20,geq=lum='if(lt(T,{WHITE}),40,235)':cb=128:cr=128",
           "-f", "lavfi", "-i", f"aevalsrc='if(lt(t,{WHITE}),0,0.5*sin(2*PI*880*t))':d=20:s=48000",
           "-c:v", video, "-g", "125", "-bf", "2" if video in ("libx264", "mpeg2video") else "0",
           "-b:v", "1M", "-pix_fmt", "yuv420p", "-c:a", audio, path)
    return path


def exact(job):
    """6.5 to 10.5 seconds: white and the tone come 1.5 seconds into the clip, whatever the container."""
    path, command, target = job
    out = yontu(command, path, "--format", target, "--start", "6.5", "--end", "0:10.5",
                "--out-dir", path.parent / f"{path.suffix[1:]}-{command}-{target}")
    white, tone, frames = moments(out)
    assert abs(white - 1.5) < .09 and abs(tone - 1.5) < .09, (job, white, tone)
    assert 98 <= frames <= 101 and abs(length(out) - 4) < .15, (job, frames, length(out))


def fast(job):
    """Without re-encoding the clip starts at the keyframe at 5 seconds, but picture and sound stay together."""
    path, target = job
    out = yontu("convert", path, "--format", target, "--start", "6.5", "--end", "10.5", "--fast-cut",
                "--out-dir", path.parent / f"{path.suffix[1:]}-fast-{target}")
    white, tone, frames = moments(out)
    assert abs(white - 3) < .09 and abs(tone - 3) < .09, (job, white, tone)
    assert 135 <= frames <= 141 and abs(length(out) - 5.5) < .3, (job, frames, length(out))


with tempfile.TemporaryDirectory() as tmp, ThreadPoolExecutor(3) as pool:
    d = Path(tmp)
    clips = dict(zip(SOURCES, pool.map(lambda e: source(d, e), SOURCES)))
    jobs = [(p, "convert", t) for p in clips.values() for t in ("mp4", "mkv")]
    jobs += [(clips["mp4"], "convert", t) for t in ("webm", "avi", "ts", "mpg", "wmv")]
    jobs += [(clips[e], "compress", "mp4") for e in ("mkv", "ts")]
    list(pool.map(exact, jobs))
    print("PASS exact cuts from", *SOURCES)
    list(pool.map(fast, [(clips[e], t) for e in ("mp4", "mkv", "mov", "flv", "ts") for t in ("mp4", "mkv", "ts")]))
    print("PASS fast cuts")

    clip = clips["mp4"]
    # Everything after one point, everything before one point, and a cut with a target size.
    assert abs(length(yontu("convert", clip, "--start", "15")) - 5) < .15
    assert abs(length(yontu("convert", clip, "--end", "3")) - 3) < .15
    small = yontu("compress", clip, "--start", "5", "--end", "15", "--target-mb", "1", "--strict-max")
    assert small.stat().st_size <= 1_000_000 and abs(length(small) - 10) < .15
    for options in (["--start", "20"], ["--start", "9", "--end", "9"], ["--start", "30"]):
        assert "Invalid clip range" in yontu("convert", clip, *options, code=2)
    yontu("convert", clip, "--start", "soon", code=2)
    assert "re-encoding" in yontu("convert", clip, "--start", "5", "--copy-only", code=3)
    # Cutting nothing is not a change.
    assert "Already" in yontu("convert", clip, "--start", "0", "--end", "99", code=2)
    print("PASS open ends, target size and invalid ranges")

    # Subtitles and chapters follow the cut, also when they cross its edges.
    (d / "a.srt").write_text("1\n00:00:01,000 --> 00:00:02,000\nbefore\n\n2\n00:00:07,000 --> 00:00:08,000\ninside\n\n"
                             "3\n00:00:09,500 --> 00:00:19,000\nlong\n", encoding="utf8")
    (d / "c.txt").write_text(";FFMETADATA1\n" + "".join(
        f"[CHAPTER]\nTIMEBASE=1/1\nSTART={a}\nEND={b}\ntitle={t}\n"
        for a, b, t in ((0, 4, "one"), (4, 8, "two"), (8, 12, "three"), (12, 20, "four"))), encoding="utf8")
    ffmpeg("-f", "lavfi", "-i", "color=red:s=64x64", "-frames:v", "1", d / "cover.jpg")
    film = d / "film.mkv"
    ffmpeg("-i", clip, "-i", d / "a.srt", "-i", d / "c.txt", "-f", "lavfi", "-i", "sine=600:d=20", "-map", "0:v",
           "-map", "0:a", "-map", "3:a", "-map", "1", "-map_chapters", "2", "-c:v", "copy", "-c:a", "copy",
           "-c:a:1", "aac", "-c:s", "srt", "-metadata:s:a:1", "language=eng",
           "-attach", d / "cover.jpg", "-metadata:s:t:0", "mimetype=image/jpeg", film)
    for target in ("mp4", "mkv", "mov", "webm"):
        out = yontu("convert", film, "--format", target, "--start", "6.5", "--end", "10.5",
                    *([] if target == "mp4" else ["--allow-loss"]))
        info = probe(out)
        assert [c["tags"]["title"] for c in info["chapters"]] == ["two", "three"], (target, info["chapters"])
        assert abs(float(info["chapters"][0]["end_time"]) - 1.5) < .05, (target, info["chapters"])
        text = subprocess.check_output([ff, "-v", "error", "-i", out, "-map", "0:s:0", "-f", "srt", "-"]).decode()
        assert "before" not in text and "inside" in text and "long" in text, (target, text)
        # 7 to 8 seconds, and 9.5 to 19 seconds, which ends with the clip.
        actual, wanted = lines(out), [(.5, 1.5), (3, 4)]
        assert len(actual) == 2 and all(abs(x - y) < .09 for a, w in zip(actual, wanted) for x, y in zip(a, w)), \
            (target, actual)
        assert ("mjpeg" in codecs(out)) == (target == "mp4") and abs(length(out) - 4) < .2, (target, length(out))
    print("PASS subtitles, chapters and cover art in cuts")

    # Muting copies the picture and is not reported as a loss.
    def packets(path, stream):
        return subprocess.check_output([ff, "-v", "error", "-i", path, "-map", stream, "-c", "copy", "-f", "md5", "-"])
    silent = {t: yontu("convert", clip, "--format", t, "--mute", "--out-dir", d / "mute") for t in ("mp4", "mkv", "avi")}
    assert {t: codecs(p) for t, p in silent.items()} == {"mp4": ["h264"], "mkv": ["h264"], "avi": ["mpeg4"]}
    assert packets(silent["mp4"], "0:v") == packets(clip, "0:v")
    assert "Already" in yontu("convert", silent["mp4"], "--mute", code=2)
    out = yontu("convert", film, "--mute")
    assert "aac" not in codecs(out) and codecs(out)[:2] == ["h264", "mov_text"], codecs(out)
    assert codecs(yontu("compress", clip, "--mute", "--target-mb", "1")) == ["h264"]
    print("PASS mute")

    # A bright top-left corner moves clockwise.
    corner = d / "corner.mp4"
    ffmpeg("-f", "lavfi", "-i", "color=black:s=640x360:r=25:d=1,drawbox=w=160:h=120:color=white:t=fill",
           "-c:v", "libx264", "-pix_fmt", "yuv420p", corner)
    for turn, size, spot in (("90", (360, 640), (330, 10)), ("180", (640, 360), (620, 340)),
                             ("270", (360, 640), (10, 620))):
        for command in (["convert"], ["compress"], ["compress", "--max-height", "320"]):
            out = yontu(command[0], corner, "--rotate", turn, *command[1:])
            stream = probe(out)["streams"][0]
            actual = stream["width"], stream["height"]
            scale = 320 / size[1] if len(command) > 1 else 1
            assert abs(actual[0] - size[0] * scale) <= 2 and actual[1] == round(size[1] * scale), (turn, actual)
            if scale == 1:
                assert pixel(out, *spot) > 200 and pixel(out, size[0] - spot[0] - 8, spot[1]) < 60, turn
    print("PASS rotate")

    # Sound only: a matching codec is copied, anything else is encoded.
    out = yontu("convert", clip, "--format", "m4a")
    assert out.suffix == ".m4a" and codecs(out) == ["aac"] and packets(out, "0:a:0") == packets(clip, "0:a:0")
    out = yontu("convert", clips["avi"], "--format", "mp3")
    assert codecs(out) == ["mp3"] and packets(out, "0:a:0") == packets(clips["avi"], "0:a:0")
    for target in ("mp3", "m4a"):
        message = yontu("convert", film, "--format", target, code=3)
        assert "Audio: ENG AAC" in message and "Subtitles" not in message, message
        out = yontu("convert", film, "--format", target, "--allow-loss", "--start", "6.5", "--end", "10.5")
        info = probe(out)
        names = [s["codec_name"] for s in info["streams"] if s["codec_type"] == "audio"]
        assert names == ["aac" if target == "m4a" else "mp3"] and abs(length(out) - 4) < .15, (target, length(out))
        assert [c["tags"]["title"] for c in info["chapters"]] == ["two", "three"], (target, info["chapters"])
    assert abs(length(yontu("convert", clips["ts"], "--format", "mp3", "--start", "6.5", "--end", "10.5")) - 4) < .15
    assert "no sound" in yontu("convert", corner, "--format", "mp3", code=3)
    assert "muted" in yontu("convert", clip, "--format", "mp3", "--mute", code=2)
    yontu("compress", clip, "--format", "mp3", code=2)
    print("PASS sound files")

    # HDR cannot be re-encoded, but a fast cut keeps every pixel.
    hdr = d / "hdr.mkv"
    ffmpeg("-f", "lavfi", "-i", "testsrc2=s=320x180:r=25:d=6", "-c:v", "libx265", "-pix_fmt", "yuv420p10le",
           "-x265-params", "log-level=none:keyint=50:min-keyint=50:scenecut=0:open-gop=0:"
           "transfer=smpte2084:colorprim=bt2020", hdr)
    assert "fast cut" in yontu("convert", hdr, "--format", "mkv", "--start", "3", code=3)
    out = yontu("convert", hdr, "--format", "mkv", "--start", "3", "--fast-cut")
    assert codecs(out) == ["hevc"] and abs(length(out) - 4) < .2, length(out)
    for path in filter(Path.is_file, (d / "YONTU").iterdir()):
        subprocess.run([ff, "-v", "error", "-xerror", "-i", path, "-f", "null", "-"], check=True)
    print("PASS HDR and full decode")
