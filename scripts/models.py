"""Install the two pinned Argos packs for Glint's CPU-only translator."""
import hashlib
import shutil
import sys
from pathlib import Path
from urllib.request import urlopen
from zipfile import ZipFile
from tempfile import TemporaryDirectory

sha = {
    "en_zh": "433e7c4f034d87fbe2353161e05f18646d7999452f801a4e1f0378522b9850ab",
    "zh_en": "62e7af5a3a48b530e47b7b3e5c78c2de79073ecd815750d2bf3ab35b4a67da2d",
}
if len(sys.argv) != 2:
    sys.exit("Usage: python scripts/models.py DESTINATION")
destination = Path(sys.argv[1])
destination.mkdir(parents=True, exist_ok=True)
with TemporaryDirectory() as staging:
    for pair, digest in sha.items():
        name = f"translate-{pair}-1_9"
        file = Path(staging) / name
        print("Downloading", name, flush=True)
        with urlopen(f"https://argos-net.com/v1/{name}.argosmodel", timeout=90) as src, file.open("wb") as dst:
            shutil.copyfileobj(src, dst)
        if hashlib.sha256(file.read_bytes()).hexdigest() != digest:
            sys.exit(f"Checksum mismatch for {name}")
        with ZipFile(file) as archive:
            for member in archive.namelist():
                if member.startswith(f"{name}/model/") or member in {
                    f"{name}/sentencepiece.model", f"{name}/README.md", f"{name}/metadata.json"
                }:
                    archive.extract(member, destination)
