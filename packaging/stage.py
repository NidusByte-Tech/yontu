"""Stage a native build. Unix tools must come from a trusted build."""
import hashlib
import os
from pathlib import Path
import shutil
import subprocess
import sys
import urllib.request
import zipfile

root = Path(__file__).resolve().parents[1]
os.chdir(root)
win = sys.platform == "win32"
suffix = ".exe" if win else ""
release = os.getenv("YONTU_RELEASE") == "1"
dest = Path("target/YONTU-release" if release else "target/YONTU-dev")
tools = dest / "bin"
tools.mkdir(parents=True, exist_ok=True)
names = ["ffmpeg" + suffix, "ffprobe" + suffix]

def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()

if release or len(sys.argv) > 1 and (Path(sys.argv[1]) / "media.json").exists():
    from media.verify import verify
    source = Path(sys.argv[1] if len(sys.argv)>1 else "target/native-tools").resolve()
    verify(source)
    for name in names:
        shutil.copy2(source / name, tools / name)
    shutil.copy2(source / "LICENSE", dest / "LICENSE")
elif win:
    archive = Path("target/tools.zip")
    if not archive.exists():
        urllib.request.urlretrieve("https://www.gyan.dev/ffmpeg/builds/packages/ffmpeg-9.1-essentials_build.zip", archive)
    if digest(archive) != "b9bbbb3acece000cbeec994f856649354e52c773807841e78908374b24d658fd":
        sys.exit("Unexpected FFmpeg archive")
    with zipfile.ZipFile(archive) as z:
        for item in ["bin/" + n for n in names] + ["LICENSE"]:
            if (dest / item).exists():
                with z.open("ffmpeg-9.1-essentials_build/" + item) as src:
                    if hashlib.file_digest(src, "sha256").hexdigest() == digest(dest / item):
                        continue
            with z.open("ffmpeg-9.1-essentials_build/" + item) as src, (dest / item).open("wb") as out:
                shutil.copyfileobj(src, out)
else:
    for name in names:
        path = Path(sys.argv[1]) / name
        key = "YONTU_" + name.upper() + "_SHA256"
        if digest(path) != os.environ[key].lower():
            sys.exit("Unexpected tool " + name)
        shutil.copy2(path, tools / name)
    license_file = Path(sys.argv[1]) / "LICENSE"
    if license_file.is_file():
        shutil.copy2(license_file, dest / "LICENSE")

subprocess.run(["cargo", "build", "--locked", "--workspace", *(["--release"] if release else [])], check=True)
for name in ("yontu", "yontu-desktop"):
    shutil.copy2(Path("target") / ("release" if release else "debug") / (name + suffix), dest)
icon = "yontu." + ("ico" if win else "icns" if sys.platform == "darwin" else "svg")
if (Path("assets/brand") / icon).exists():
    shutil.copy2(Path("assets/brand") / icon, dest)
shutil.copy2("README.md", dest)
with (dest / "SHA256SUMS").open("w") as sums:
    for path in sorted(dest.rglob("*")):
        if path.is_file() and path.name != "SHA256SUMS":
            print(digest(path), path.relative_to(dest).as_posix(), sep="  ", file=sums)
