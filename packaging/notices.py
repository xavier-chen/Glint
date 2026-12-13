"""Collect third-party notices for the runtime crates of one or more targets."""
import os
import subprocess
import sys
from pathlib import Path

registry = Path(os.environ.get("CARGO_HOME", Path.home() / ".cargo")) / "registry" / "src"
packages = {}
for target in sys.argv[1:]:
    tree = subprocess.check_output([
        "cargo", "tree", "--locked", "--offline", "--prefix", "none", "--edges", "normal",
        "--target", target, "--format", "{p} {l}",
    ], encoding="utf-8")
    for line in tree.splitlines():
        name, version, *license_info = line.removesuffix(" (*)").split(maxsplit=2)
        if name != "glint":
            packages[name, version[1:]] = " ".join(license_info)

if not packages:
    sys.exit("No runtime dependencies found")
contents = {}
print("Glint | Third-party notices\n")
for (name, version), license_info in sorted(packages.items()):
    package = f"{name}-{version}"
    folder = next(registry.glob(f"*/{package}"))
    print(f"{package}  {license_info}  https://crates.io/crates/{name}/{version}")
    for base in (folder, folder / "LICENSES", folder / "licenses"):
        if not base.is_dir():
            continue
        for path in sorted(base.iterdir()):
            if path.is_file() and (base != folder or path.name.lower().startswith(
                    ("license", "licence", "copying", "notice", "copyright", "unlicense"))):
                body = path.read_text(encoding="utf-8", errors="replace").strip()
                if body:
                    contents.setdefault(body, set()).add(package)

for body, names in contents.items():
    print("\n" + "-" * 70)
    print(", ".join(sorted(names)), "\n")
    print(body)
