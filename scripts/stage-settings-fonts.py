#!/usr/bin/env python3
"""Stage verified GUI fonts for the bundled settings WebView."""

from pathlib import Path
import shutil
import subprocess
import sys

root = Path(__file__).resolve().parents[1]
target = root / "settings-ui/public/fonts"
subprocess.run(
    [sys.executable, root / "scripts/prepare-gui-fonts.py", "--output", target / "private"],
    check=True,
)
for name in (
    "NotoSansCJK-Variable.ttc", "OFL-NotoSansCJK.txt",
    "JetBrainsMono-Variable.ttf", "OFL-JetBrainsMono.txt",
    "material-symbols-rounded.woff2", "LICENSE-MaterialSymbols.txt",
):
    shutil.copyfile(root / "assets/fonts" / name, target / name)
