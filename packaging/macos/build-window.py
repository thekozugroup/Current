#!/usr/bin/env python3
"""Rebuilds window.dsstore, which tells Finder how to show the disk image: the app on the left, Applications on the right.

    python3 -m pip install ds_store==1.3.4
    python3 packaging/macos/build-window.py

package.sh copies the file onto the image as `.DS_Store`. It is kept here, so that a release needs no package from PyPI.
"""

import pathlib

from ds_store import DSStore

WINDOW = "{{200, 200}, {540, 340}}"  # left and bottom, then width and height, in points
ICONS = {"Current.app": (150, 145), "Applications": (390, 145)}  # the centre of each icon

target = pathlib.Path(__file__).with_name("window.dsstore")
target.unlink(missing_ok=True)
with DSStore.open(str(target), "w+") as store:
    store["."]["vSrn"] = ("long", 1)
    store["."]["icvl"] = ("type", b"icnv")
    store["."]["bwsp"] = {
        "WindowBounds": WINDOW,
        "ContainerShowSidebar": False,
        "ShowSidebar": False,
        "ShowToolbar": False,
        "ShowTabView": False,
        "ShowStatusBar": False,
        "ShowPathbar": False,
        "PreviewPaneVisibility": False,
        "SidebarWidth": 180,
    }
    # No background, so that the window follows light and dark mode.
    store["."]["icvp"] = {
        "viewOptionsVersion": 1,
        "backgroundType": 0,
        "backgroundColorRed": 1.0,
        "backgroundColorGreen": 1.0,
        "backgroundColorBlue": 1.0,
        "gridOffsetX": 0.0,
        "gridOffsetY": 0.0,
        "gridSpacing": 100.0,
        "arrangeBy": "none",
        "showIconPreview": False,
        "showItemInfo": False,
        "labelOnBottom": True,
        "textSize": 13.0,
        "iconSize": 128.0,
        "scrollPositionX": 0.0,
        "scrollPositionY": 0.0,
    }
    for name, place in ICONS.items():
        store[name]["Iloc"] = place
