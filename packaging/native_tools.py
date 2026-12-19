"""Use the matching media artifact from this build, never a third-party binary."""
from pathlib import Path
import subprocess
import sys

from media.verify import verify

root = Path("target/native-tools").resolve()
if sys.argv[1:] == ["--tools-only"]:
    verify(root)
else:
    subprocess.run([sys.executable, "packaging/stage.py", str(root)], check=True)
