"""Assemble matching application, Cargo and media sources for a native package."""
import tomllib
from pathlib import Path
import shutil
import subprocess
import tarfile
import tempfile

from media.verify import sha, verify


def distribute(name, assets, stage, notices):
    tools = Path("target/native-tools").resolve()
    meta = verify(tools)
    for path in (stage / "bin").iterdir():
        if sha(path) != meta["sha256"][path.name]:
            raise ValueError(f"Media changed after staging: {path}")
    for rel in meta["sha256"]:
        if rel.startswith("licenses/") or rel in ("LICENSE", "configuration.txt"):
            dest = assets / "media" / rel
            dest.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(tools / rel, dest)
    shutil.copyfile(tools / "media.json", assets / "media/media.json")
    for item in ("LICENSE", "LICENSING.md"):
        shutil.copyfile(item, assets / item)
    archive = Path("target") / (name.replace("YONTU-", "Sources-", 1) + ".tar.gz")
    notices.append(f"Corresponding source alongside this package: {archive.name}")
    with tempfile.TemporaryDirectory(dir="target") as tmp:
        root = Path(tmp).resolve()
        tracked = subprocess.check_output(["git", "ls-files", "-z"]).decode().split("\0")
        for item in tracked:
            if not item or item.startswith("assets/brand/") or item.endswith(".pdf"):
                continue
            dest = root / item
            dest.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(item, dest)
        subprocess.check_output(["cargo", "vendor", "--locked", "--quiet", str(root / "vendor")], text=True)
        (root / ".cargo").mkdir(exist_ok=True)
        (root / ".cargo/config.toml").write_text(
            '[source.crates-io]\nreplace-with = "vendored-sources"\n[source.vendored-sources]\ndirectory = "vendor"\n')
        subprocess.run(["cargo", "metadata", "--locked", "--offline", "--format-version", "1"],
                       cwd=root, check=True, stdout=subprocess.DEVNULL)
        for path in sorted(Path("packaging/licenses").glob("*.txt")):
            notices.extend([path.name, path.read_text(encoding="utf8")])
        for crate in sorted((root / "vendor").iterdir()):
            notices.append(crate.name)
            pkg = tomllib.loads((crate / "Cargo.toml").read_text(encoding="utf8"))["package"]
            notices.append(" | ".join([pkg.get("license", ""), *pkg.get("authors", [])]))
            for path in sorted(crate.rglob("*")):
                if not path.is_file():
                    continue
                if (path.name.upper().startswith(("LICENSE", "LICENCE", "COPYING", "NOTICE", "COPYRIGHT", "UNLICENSE", "AUTHORS", "PATENTS"))
                        or (crate.name.startswith("epaint_default_fonts") and path.suffix == ".txt")):
                    notices.extend([path.relative_to(root).as_posix(), path.read_text(encoding="utf8", errors="replace")])
        with tarfile.open(archive, "w:gz", compresslevel=2) as tar:
            tar.add(root, "source")
            tar.add(tools / "media-source.tar.gz", "source/media-source.tar.gz")
    Path(str(archive)+".sha256").write_text(f"{sha(archive)}  {archive.name}\n")
