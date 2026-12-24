#!/usr/bin/env python3
"""Adds what Native Shell leaves out of a Linux package: an icon for each size, and how to find the app by a search.

    packaging/linux/complete.py .nsh/out/Current io.github.thekozugroup.Current

Launchers read the desktop entry and software centres the metainfo. Both get their texts from nsh.json.
"""

import json
import os
import pathlib
import shutil
import sys

SIZES = [16, 24, 32, 48, 64, 128, 256, 512]


def main() -> None:
    package, app_id = pathlib.Path(sys.argv[1]), sys.argv[2]
    root = pathlib.Path(__file__).resolve().parents[2]
    store = json.loads((root / "nsh.json").read_text(encoding="utf-8"))["store"]
    listing = store["locales"]["en-US"]

    # The drawings for each size, laid out like an icon theme. Without them, small icons are scaled down from 256 pixels.
    for size in SIZES:
        folder = package / f"icons/hicolor/{size}x{size}/apps"
        folder.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(root / f"assets/icon/hicolor/{size}x{size}.png", folder / f"{app_id}.png")
    shutil.copyfile(root / "assets/icon/hicolor/256x256.png", package / f"{app_id}.png")

    entry = package / f"{app_id}.desktop"
    lines = [line for line in entry.read_text(encoding="utf-8").splitlines() if not line.startswith(("Comment=", "Keywords="))]
    keywords = "".join(f"{word.strip()};" for word in listing["keywords"].split(","))
    lines += [f"Comment={listing['subtitle']}", f"Keywords={keywords}"]
    entry.write_text("\n".join(lines) + "\n", encoding="utf-8")

    metainfo = package / f"{app_id}.metainfo.xml"
    text = metainfo.read_text(encoding="utf-8")
    if 'type="bugtracker"' not in text:
        homepage = f'<url type="homepage">{store["linux"]["homepage"]}</url>'
        if homepage not in text:
            sys.exit(f"{metainfo} has a new form: it does not name the home page")
        issues = f'<url type="bugtracker">{store["linux"]["homepage"]}/issues</url>'
        text = text.replace(homepage, f"{homepage}\n  {issues}")

    # A software centre shows an entry without a picture last, or not at all. Each picture named in nsh.json has to
    # be in the package's entry and in the repository, where its address points. A release names the pictures of its own
    # tag, as those on main change with the app.
    tag = os.environ["GITHUB_REF_NAME"] if os.environ.get("GITHUB_REF_TYPE") == "tag" else "main"
    for address in store["linux"].get("screenshots", []):
        if address not in text:
            sys.exit(f"{metainfo} does not name the screenshot {address}")
        if not (root / "docs/screenshots" / address.rsplit("/", 1)[-1]).is_file():
            sys.exit(f"docs/screenshots has no file for {address}")
        text = text.replace(address, address.replace("/main/", f"/{tag}/"))
    metainfo.write_text(text, encoding="utf-8")


if __name__ == "__main__":
    main()
