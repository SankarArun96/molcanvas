"""Write THIRD-PARTY-NOTICES.txt from installed license files. Run with the build venv's Python."""
import json
import subprocess
import sys
from importlib.metadata import distributions
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
NAMES = ("license", "licence", "copying", "notice", "unlicense")


def texts(files):
    return [f.read_text(errors="replace") for f in files if f.is_file() and f.name.lower().startswith(NAMES)]


out, missing = ["THIRD-PARTY NOTICES", (ROOT / "licenses/PyMOL-LICENSE.txt").read_text()], []


def add(title, license_name, found):
    out.extend(["=" * 70, f"{title} ({license_name})", *found])
    if not found:
        missing.append(title)


meta = json.loads(subprocess.check_output(["cargo", "metadata", "--format-version", "1"], cwd=ROOT))
for p in meta["packages"]:
    if p["source"]:
        add(f"{p['name']} {p['version']}", p["license"], texts(Path(p["manifest_path"]).parent.iterdir()))
for d in sorted(distributions(), key=lambda d: d.metadata["Name"].lower()):
    if d.metadata["Name"].lower() in ("pip", "setuptools", "wheel", "cmake", "pytest", "pluggy", "iniconfig"):
        continue
    name = d.metadata["License-Expression"] or (d.metadata["License"] or "see text").split("\n")[0]
    add(f"{d.metadata['Name']} {d.version}", name, texts(Path(d.locate_file(f)) for f in d.files or []))
(ROOT / "THIRD-PARTY-NOTICES.txt").write_text("\n".join(out), encoding="utf-8")
print(f"{len(missing)} components without a license file, add by hand: {', '.join(missing)}", file=sys.stderr)
