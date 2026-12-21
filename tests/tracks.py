"""Extra audio, subtitles, chapters, cover art and attachments: keep, convert or ask."""
import json
import os
import subprocess
import tempfile
from pathlib import Path

base = Path(os.getenv("YONTU_BIN", "target/YONTU-dev")).resolve()
suffix = ".exe" if os.name == "nt" else ""
ff, fp = (base / "bin" / (n + suffix) for n in ("ffmpeg", "ffprobe"))
cli = base / ("yontu" + suffix)


def ffmpeg(*args):
    subprocess.run([ff, "-v", "error", "-y", *args], check=True)


def probe(path):
    data = json.loads(subprocess.check_output(
        [fp, "-v", "error", "-show_streams", "-show_chapters", "-show_format", "-of", "json", path]))
    # Chapter titles live in a text track in MP4 and MOV.
    streams = [s for s in data["streams"]
               if not (data["chapters"] and s["codec_type"] == "data" and s["codec_tag_string"] == "text")]
    return streams, data["chapters"], float(data["format"]["duration"])


def yontu(*args, code=0):
    done = subprocess.run([cli, "--lang", "en", *args], capture_output=True, text=True,
                          encoding="utf8", timeout=120)
    assert done.returncode == code, (args, done.returncode, done.stderr)
    return Path(done.stdout.strip()) if code == 0 else done.stderr


def kinds(path):
    return [s["codec_name"] for s in probe(path)[0]]


with tempfile.TemporaryDirectory() as tmp:
    d = Path(tmp)
    (d / "a.srt").write_text("1\n00:00:00,200 --> 00:00:01,000\nMerhaba dünya\n\n"
                             "2\n00:00:01,200 --> 00:00:02,500\nİkinci satır\n", encoding="utf8")
    (d / "c.txt").write_text(";FFMETADATA1\n[CHAPTER]\nTIMEBASE=1/1000\nSTART=0\nEND=1500\ntitle=Bir\n"
                             "[CHAPTER]\nTIMEBASE=1/1000\nSTART=1500\nEND=3000\ntitle=İki\n", encoding="utf8")
    (d / "font.ttf").write_bytes(b"\0\1\0\0" + bytes(2000))
    ffmpeg("-f", "lavfi", "-i", "color=red:s=64x64", "-frames:v", "1", d / "cover.jpg")
    # Matroska film: two stereo tracks, two subtitle formats and chapters.
    film = d / "film.mkv"
    ffmpeg("-f", "lavfi", "-i", "testsrc=s=320x180:r=25:d=3", "-f", "lavfi", "-i", "sine=d=3",
           "-f", "lavfi", "-i", "sine=600:d=3", "-i", d / "a.srt", "-i", d / "c.txt",
           "-map", "0", "-map", "1", "-map", "2", "-map", "3", "-map", "3", "-map_chapters", "4",
           "-c:v", "libx264", "-pix_fmt", "yuv420p", "-c:a:0", "aac", "-c:a:1", "libopus",
           "-c:s:0", "srt", "-c:s:1", "ass", "-metadata:s:a:0", "language=tur",
           "-metadata:s:a:1", "language=eng", "-metadata:s:s:0", "language=tur", film)

    expected = {
        "mp4": ["h264", "aac", "aac", "mov_text", "mov_text"],
        "m4v": ["h264", "aac", "aac", "mov_text", "mov_text"],
        "mov": ["h264", "aac", "aac", "mov_text", "mov_text"],
        "webm": ["vp9", "opus", "opus", "webvtt", "webvtt"],
    }
    for ext, codecs in expected.items():
        out = yontu("convert", film, "--format", ext)
        streams, chapters, _ = probe(out)
        assert [s["codec_name"] for s in streams] == codecs, (ext, streams)
        assert [c["tags"]["title"] for c in chapters] == ["Bir", "İki"], (ext, chapters)
        languages = [s.get("tags", {}).get("language") for s in streams]
        assert languages[1:4] == ["tur", "eng", "tur"], (ext, languages)
        text = subprocess.check_output([ff, "-v", "error", "-i", out, "-map", "0:s:0", "-f", "srt", "-"])
        assert "Merhaba dünya" in text.decode("utf8") and "İkinci satır" in text.decode("utf8")
    print("PASS audio, subtitles, languages and chapters in", *expected)

    # Compressing to Matroska keeps original subtitle formats.
    for options in ([], ["--target-mb", "1", "--strict-max"], ["--audio-kbps", "96", "--max-height", "120"]):
        out = yontu("compress", film, "--format", "mkv", *options)
        assert kinds(out) == ["h264", "aac", "aac", "subrip", "ass"], (options, kinds(out))
        assert out.stat().st_size < 1_000_000
    back = yontu("convert", film.parent / "YONTU" / "film.mp4", "--format", "mkv")
    assert kinds(back) == ["h264", "aac", "aac", "subrip", "subrip"]
    print("PASS compression profiles and MP4 to MKV")

    # Containers without room for the extras ask first, then drop exactly what they listed.
    for ext, codecs in {"avi": ["mpeg4", "mp3"], "flv": ["h264", "aac"], "ts": ["h264", "aac", "aac"]}.items():
        message = yontu("convert", film, "--format", ext, code=3)
        assert "Subtitles: TUR SRT, ASS" in message and "Chapters: 2" in message, message
        assert ("ENG OPUS" in message) == (ext != "ts") and "--allow-loss" in message
        assert not (film.parent / "YONTU" / f"film.{ext}").exists()
        out = yontu("convert", film, "--format", ext, "--allow-loss")
        assert kinds(out) == codecs, (ext, kinds(out))
    print("PASS refusal and --allow-loss")

    # Surround sound in an extra track, a font and a cover image.
    rich = d / "rich.mkv"
    ffmpeg("-i", film, "-f", "lavfi", "-i", "sine=300:d=6,pan=5.1|c0=c0|c1=c0|c2=c0|c3=c0|c4=c0|c5=c0",
           "-map", "0", "-map", "1", "-c", "copy", "-c:a:2", "ac3",
           "-attach", d / "font.ttf", "-metadata:s:t:0", "mimetype=application/x-truetype-font",
           "-attach", d / "cover.jpg", "-metadata:s:t:1", "mimetype=image/jpeg", rich)
    message = yontu("compress", rich, code=3)
    assert "Audio: AC3" in message and "Attachments: TTF" in message and "Cover" not in message, message
    # The dropped track outlasts the picture, so the output is shorter than the source.
    for options in ([], ["--target-mb", "1"]):
        out = yontu("compress", rich, "--allow-loss", *options)
        streams, chapters, duration = probe(out)
        assert [s["codec_name"] for s in streams] == ["h264", "aac", "aac", "mov_text", "mov_text", "mjpeg"]
        assert streams[-1]["disposition"]["attached_pic"] == 1 and len(chapters) == 2 and duration < 4
    message = yontu("compress", rich, "--format", "mkv", code=3)
    assert "Cover art: MJPEG" in message and "Attachments" not in message, message
    out = yontu("compress", rich, "--format", "mkv", "--allow-loss")
    assert kinds(out) == ["h264", "aac", "aac", "subrip", "ass", "ttf"], kinds(out)
    print("PASS cover art, attachments and surround tracks")

    # MP4 and MOV sources: cover art and a QuickTime timecode track.
    covered = yontu("convert", film.parent / "YONTU" / "rich.mp4", "--format", "m4v")
    assert kinds(covered)[-1] == "mjpeg"
    ffmpeg("-i", film, "-map", "0:v", "-map", "0:a:0", "-map_chapters", "-1", "-c", "copy",
           "-timecode", "01:00:00:00", d / "camera.mov")
    out = yontu("convert", d / "camera.mov")
    assert [s["codec_tag_string"] for s in probe(out)[0]] == ["avc1", "mp4a", "tmcd"]
    assert "Data tracks: ENG TMCD" in (m := yontu("convert", d / "camera.mov", "--format", "ts", code=3)) \
        or "Data tracks: TMCD" in m, m
    for path in filter(Path.is_file, (film.parent / "YONTU").rglob("*")):
        subprocess.run([ff, "-v", "error", "-xerror", "-i", path, "-map", "0:v:0", "-map", "0:a",
                        "-f", "null", "-"], check=True)
    print("PASS MP4 sources, timecode and full decode")
