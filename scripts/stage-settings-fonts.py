#!/usr/bin/env python3
"""Stage verified GUI fonts for the bundled settings WebView."""

from pathlib import Path
import shutil
import subprocess
import sys

try:
    from fontTools.ttLib import TTCollection
except ModuleNotFoundError:
    sys.exit(
        "需要字体构建依赖：python -m pip install --require-hashes --only-binary=:all: "
        "-r tools/requirements-gui-fonts.txt"
    )

root = Path(__file__).resolve().parents[1]
assets = root / "assets/fonts"
target = root / "settings-ui/public/fonts"
subprocess.run(
    [sys.executable, root / "scripts/prepare-gui-fonts.py", "--output", target / "private"],
    check=True,
)
for name in (
    "OFL-NotoSansCJK.txt",
    "JetBrainsMono-Variable.ttf", "OFL-JetBrainsMono.txt",
    "material-symbols-rounded.woff2", "LICENSE-MaterialSymbols.txt",
):
    shutil.copyfile(assets / name, target / name)

# WebKitGTK can load the collection but uses its first face even for URLs
# carrying a PostScript name. Publish complete regional fonts for WebViews.
collection = TTCollection(assets / "NotoSansCJK-Variable.ttc", lazy=True, recalcTimestamp=False)
try:
    faces = {font["name"].getDebugName(1): font for font in collection.fonts}
    for region in ("SC", "TC", "JP", "KR"):
        font = faces[f"Noto Sans CJK {region}"]
        font.flavor = "woff"
        filename = f"NotoSansCJK-{region}-Variable"
        font.save(target / f"{filename}.woff", reorderTables=False)
        (target / f"{filename}.otf").unlink(missing_ok=True)
finally:
    collection.close()
(target / "NotoSansCJK-Variable.ttc").unlink(missing_ok=True)
