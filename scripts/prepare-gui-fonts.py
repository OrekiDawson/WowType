#!/usr/bin/env python3
"""Prepare original Xiaomi fonts for an application bundle, with an offline cache."""

import argparse
import hashlib
import os
from pathlib import Path
import shutil
import tempfile
from urllib.request import urlopen
from zipfile import ZipFile

SOURCE = "https://hyperos.mi.com/font-download/"
LICENSE_URL = (
    "MiSans%E5%AD%97%E4%BD%93%E7%9F%A5%E8%AF%86%E4%BA%A7%E6%9D%83"
    "%E8%AE%B8%E5%8F%AF%E5%8D%8F%E8%AE%AE.pdf"
)
LICENSE = "4a93a27cd2bd81b3b5ecfd0a853144a876fa26938a93a68443c67d74172fcb86"
FONTS = (
    ("MiSans.zip", "b6aa1fc827035922612df8edf36e5609bca1c5441e25cd57572204569b7b81d9",
     "MiSansVF.ttf", "MiSans-Variable.ttf",
     "0ddef90648998900175cfdca9a6f087a2544c182f130b0ad4f7e94a03a115e79"),
    ("MiSans_TC.zip", "417831f033601f1738fefb2ce9158586d0143385a9dd0c4cfa985bcc16c7443b",
     "MisansTC VF.ttf", "MiSans-TC-Variable.ttf",
     "4236ee573cdc4fd7ef631e9b884fc112c8c2125824e3a4f3b47dc6c496e7467f"),
    ("MiSans_L3.zip", "467fe0171ec9ea21d925aba9c032b1a775a3e756c458f075e7a2ee57568b0c79",
     "MiSans L3.ttf", "MiSans-L3.ttf",
     "710bc52d40d01d8846254a095780bec95e2f39382500939e4536e4a999bdd844"),
)


def matches(path, expected):
    if not path.is_file():
        return False
    digest = hashlib.sha256()
    with path.open("rb") as source:
        while chunk := source.read(1024 * 1024):
            digest.update(chunk)
    return digest.hexdigest() == expected


def cached(cache, filename, remote, expected, offline):
    path = cache / filename
    if matches(path, expected):
        return path
    if offline:
        raise ValueError(f"缓存缺少校验通过的文件 {filename}")
    with tempfile.TemporaryDirectory(dir=cache) as temporary:
        downloaded = Path(temporary) / filename
        with urlopen(SOURCE + remote, timeout=60) as request, downloaded.open("wb") as output:
            shutil.copyfileobj(request, output)
        if not matches(downloaded, expected):
            raise ValueError(f"{filename} 的官方文件校验失败")
        downloaded.replace(path)
    return path


def prepare(cache, output, offline):
    cache.mkdir(parents=True, exist_ok=True)
    output.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=output) as temporary:
        stage = Path(temporary)
        for archive, digest, member, target, expected in FONTS:
            with ZipFile(cached(cache, archive, archive, digest, offline)) as package:
                sources = [entry for entry in package.namelist()
                           if not entry.startswith("__MACOSX/") and entry.rsplit("/", 1)[-1] == member]
                if len(sources) != 1:
                    raise ValueError(f"{archive} 未包含唯一的 {member}")
                with package.open(sources[0]) as original, (stage / target).open("wb") as bundled:
                    shutil.copyfileobj(original, bundled)
            if not matches(stage / target, expected):
                raise ValueError(f"{target} 的原始字体校验失败")
        licence = cached(cache, "MiSans-LICENSE.pdf", LICENSE_URL, LICENSE, offline)
        shutil.copyfile(licence, stage / licence.name)
        for file in stage.iterdir():
            file.replace(output / file.name)


def verify(directory):
    for _, _, _, name, expected in FONTS:
        if not matches(directory / name, expected):
            raise ValueError(f"发行资源缺少校验通过的 {name}")
    if not matches(directory / "MiSans-LICENSE.pdf", LICENSE):
        raise ValueError("发行资源缺少校验通过的 MiSans 许可")



def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--offline", action="store_true", default=os.getenv("WOWTYPE_FONT_OFFLINE") == "1")
    parser.add_argument("--cache-dir", type=Path, default=Path(os.getenv(
        "WOWTYPE_FONT_CACHE", Path.home() / ".cache" / "wowtype" / "font-downloads")))
    parser.add_argument("--output", type=Path, default=Path(__file__).resolve().parents[1] / "assets/fonts/private")
    parser.add_argument("--verify-only", action="store_true")
    args = parser.parse_args()
    try:
        if args.verify_only:
            verify(args.output)
        else:
            prepare(args.cache_dir, args.output, args.offline)
    except (OSError, ValueError) as error:
        parser.exit(1, f"无法准备 MiSans 字体：{error}\n")


if __name__ == "__main__":
    main()
