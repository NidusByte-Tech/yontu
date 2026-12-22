"""Run headless egui workflow tests against the staged FFmpeg tools."""
from pathlib import Path
import json
import os
import shutil
import subprocess
import sys
import tempfile
import time


class DesktopDirectory(tempfile.TemporaryDirectory):
    def cleanup(self):
        # Windows can briefly retain the image lock after the test process exits.
        for delay in (0.05, 0.1, 0.25, 0.5, 1, 2):
            try:
                return super().cleanup()
            except PermissionError as error:
                if getattr(error, "winerror", None) not in (5, 32):
                    raise
                time.sleep(delay)
        super().cleanup()


stage = Path(os.getenv("YONTU_BIN", "target/YONTU-dev")).resolve()
suffix = ".exe" if os.name == "nt" else ""
build = subprocess.check_output(["cargo", "test", "--workspace", "--locked", "--no-run",
                                 "--message-format=json"], text=True)
events = [json.loads(line) for line in build.splitlines()]
binary = next(Path(e["executable"]) for e in events if e.get("executable") and
              e["target"]["name"] == "yontu-desktop" and e["profile"]["test"])
with DesktopDirectory(prefix="Yontu desktop ") as tmp:
    root = Path(tmp)
    shutil.copy2(binary, root)
    shutil.copytree(stage / "bin", root / "bin")
    source = root / "input"
    source.mkdir()
    subprocess.run([root / "bin" / ("ffmpeg" + suffix), "-v", "error", "-f", "lavfi",
                    "-i", "testsrc2=s=320x180:d=1", "-c:v", "libx264", source / "a.mkv"], check=True)
    shutil.copy2(source / "a.mkv", source / "b.mkv")
    (source / "broken.mp4").write_bytes(b"not a video")
    # Settings belong to the user account, so point the account folders at this directory.
    user = root / "user"
    env = dict(os.environ, APPDATA=str(user), HOME=str(user), XDG_CONFIG_HOME=str(user / ".config"))
    saved = user / {"win32": "Yontu", "darwin": "Library/Application Support/Yontu"}.get(
        sys.platform, ".config/yontu") / "settings.json"
    subprocess.run([root / binary.name, "--ignored", "--exact", "integration::desktop_workflow"],
                   check=True, env=dict(env, YONTU_TEST_DIR=tmp), timeout=180)
    settings = saved.read_text(encoding="utf8")
    assert "a.mkv" not in settings and "broken.mp4" not in settings
    prefs = json.loads(settings)
    prefs.update(language="en", compress=False, profile="Balanced")
    saved.write_text(json.dumps(prefs), encoding="utf8")
    english = root / "english"
    shutil.copytree(source, english / "input")
    subprocess.run([root / binary.name, "--ignored", "--exact", "integration::desktop_workflow"],
                   check=True, env=dict(env, YONTU_TEST_DIR=str(english), YONTU_TEST_LANG="en"), timeout=180)
    assert json.loads(saved.read_text(encoding="utf8"))["language"] == "en"
    assert not (root / "config").exists()
    print("PASS desktop workflow in Turkish and English")
