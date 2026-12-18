"""Run headless egui workflow tests against the staged FFmpeg tools."""
from pathlib import Path
import json
import os
import shutil
import subprocess
import tempfile

stage = Path("target/YONTU-dev").resolve()
suffix = ".exe" if os.name == "nt" else ""
build = subprocess.check_output(["cargo", "test", "--workspace", "--locked", "--no-run",
                                 "--message-format=json"], text=True)
events = [json.loads(line) for line in build.splitlines()]
binary = next(Path(e["executable"]) for e in events if e.get("executable") and
              e["target"]["name"] == "yontu-desktop" and e["profile"]["test"])
with tempfile.TemporaryDirectory(prefix="Yontu desktop ") as tmp:
    root = Path(tmp)
    shutil.copy2(binary, root)
    shutil.copytree(stage / "bin", root / "bin")
    source = root / "input"
    source.mkdir()
    subprocess.run([root / "bin" / ("ffmpeg" + suffix), "-v", "error", "-f", "lavfi",
                    "-i", "testsrc2=s=320x180:d=1", "-c:v", "libx264", source / "a.mkv"], check=True)
    shutil.copy2(source / "a.mkv", source / "b.mkv")
    (source / "broken.mp4").write_bytes(b"not a video")
    subprocess.run([root / binary.name, "--ignored", "--exact", "integration::desktop_workflow"],
                   check=True, env=dict(os.environ, YONTU_TEST_DIR=tmp), timeout=180)
    settings = (root / "config/settings.json").read_text(encoding="utf8")
    assert "a.mkv" not in settings and "broken.mp4" not in settings
    prefs = json.loads(settings)
    prefs.update(language="en", compress=False, profile="Balanced")
    (root / "config/settings.json").write_text(json.dumps(prefs), encoding="utf8")
    english = root / "english"
    shutil.copytree(source, english / "input")
    subprocess.run([root / binary.name, "--ignored", "--exact", "integration::desktop_workflow"],
                   check=True, env=dict(os.environ, YONTU_TEST_DIR=str(english), YONTU_TEST_LANG="en"), timeout=180)
    assert json.loads((root / "config/settings.json").read_text(encoding="utf8"))["language"] == "en"
    print("PASS desktop workflow in Turkish and English")
