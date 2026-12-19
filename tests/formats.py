"""Exercise every directed container pair using small local video fixtures."""
import concurrent.futures
import os
from pathlib import Path
import subprocess
import tempfile

base = Path(os.getenv("YONTU_BIN", "target/YONTU-dev")).resolve()
suffix = ".exe" if os.name == "nt" else ""
ff = base / "bin" / ("ffmpeg" + suffix)
cli = base / ("yontu" + suffix)
extensions = "mp4 mkv mov avi webm wmv flv mpeg mpg m4v ts mts m2ts 3gp".split()

def run(*args):
    return subprocess.run(args, capture_output=True, check=True, timeout=60).stdout

def convert(pair):
    source, ext = pair
    directory = source.parent / source.suffix[1:] / ext
    try:
        run(cli, "convert", source, "--format", ext, "--out-dir", directory)
        output = directory / ("klip." + ext)
        run(ff, "-v", "error", "-xerror", "-i", output, "-map", "0:v", "-map", "0:a", "-f", "null", "-")
    except subprocess.CalledProcessError as e:
        print(source.suffix, ext, e.stderr.decode(errors="replace")[-450:], flush=True)
        return False
    return True

with tempfile.TemporaryDirectory() as d:
    root = Path(d)
    seed = root / "klip.mkv"
    run(ff, "-v", "error", "-f", "lavfi", "-i", "testsrc2=s=320x180:d=1:r=25",
        "-f", "lavfi", "-i", "sine=d=1:r=48000", "-c:v", "libx264", "-c:a", "aac", seed)
    inputs = []
    for ext in extensions:
        try:
            run(cli, "compress", seed, "--format", ext)
            path = root / "YONTU" / ("klip." + ext)
            run(ff, "-v", "error", "-xerror", "-i", path, "-f", "null", "-")
            inputs.append(path)
        except subprocess.CalledProcessError as e:
            print("fixture", ext, e.stderr.decode(errors="replace")[-450:], flush=True)
    print("fixtures", len(inputs), flush=True)
    pairs = [(s, e) for s in inputs for e in extensions if s.suffix != "." + e]
    with concurrent.futures.ThreadPoolExecutor(max_workers=4) as pool:
        passed = sum(pool.map(convert, pairs))
    expected = len(extensions) * (len(extensions) - 1)
    print("passed", passed, "/", expected)
    assert passed == expected
