"""Unpack only the files from Glint's verified offline archives. Never run pip."""
from pathlib import Path, PurePosixPath
from zipfile import ZipFile
import shutil
import sys

target = Path(sys.argv[1])
lib = target / "lib"
lib.mkdir()
for archive_path in map(Path, sys.argv[2:]):
    if archive_path.suffix == ".traineddata":
        shutil.copyfile(archive_path, target / archive_path.name)
        continue
    model = archive_path.suffix == ".argosmodel"
    with ZipFile(archive_path) as archive:
        for member in archive.infolist():
            if member.is_dir():
                continue
            path = PurePosixPath(member.filename)
            if path.is_absolute() or ".." in path.parts or any(c in member.filename for c in ":\\"):
                raise ValueError("Unexpected archive path")
            if model:
                if path.parts[0] != archive_path.stem or len(path.parts) < 2:
                    continue
                if path.parts[1] not in ("model", "sentencepiece.model", "README.md", "metadata.json"):
                    continue
            if archive_path.name.startswith("msvc_runtime-") and path.suffix == ".dll":
                if len(path.parts) != 3 or path.parts[1] != "data":
                    continue
                path = PurePosixPath(path.name)
            dest = (target if model else lib) / path
            dest.parent.mkdir(parents=True, exist_ok=True)
            with archive.open(member) as source, dest.open("xb") as output:
                shutil.copyfileobj(source, output)
