#!/usr/bin/env python3
"""Measures where macOS drew its window buttons, in a picture of Current's window.

    python3 packaging/macos/window-buttons.py <picture.png>...

The close button should start where the content of the sidebar does, and its centre should be on the line of the icons
in the top row of the sidebar. The buttons move when macOS changes their size, so this is checked in a picture of the
real window: `nsh test tests/screens.test.tsx --target macos --foreground` draws them. The result is a Markdown table.
The status is 1 if a button is more than half a point off.
"""

import argparse
import struct
import sys
import zlib

WINDOW = 1180  # nsh.json, window.defaultSize.width
TITLE_BAR = 44  # nsh.json, window.titleBar.height
CONTENT_INSET = 16  # src/shell/window.ts, CONTENT_INSET
TOLERANCE = 0.5


def read_png(path):
    """The picture as rows of (red, green, blue), for 8-bit PNG files without interlacing."""
    data = open(path, "rb").read()
    if data[:8] != b"\x89PNG\r\n\x1a\n":
        sys.exit(f"{path} is not a PNG file")
    at, packed = 8, b""
    while at < len(data):
        length, kind = struct.unpack(">I4s", data[at : at + 8])
        body = data[at + 8 : at + 8 + length]
        if kind == b"IHDR":
            width, height, depth, colour, _, _, interlaced = struct.unpack(">IIBBBBB", body)
        elif kind == b"IDAT":
            packed += body
        at += length + 12
    if depth != 8 or colour not in (2, 6) or interlaced:
        sys.exit(f"{path} is not an 8-bit RGB picture without interlacing")
    size = 4 if colour == 6 else 3
    raw, rows, previous = zlib.decompress(packed), [], bytearray(width * size)
    for y in range(height):
        start = y * (width * size + 1)
        kind, line = raw[start], bytearray(raw[start + 1 : start + 1 + width * size])
        for i in range(len(line)):
            left = line[i - size] if i >= size else 0
            up = previous[i]
            corner = previous[i - size] if i >= size else 0
            if kind == 1:
                line[i] = (line[i] + left) & 255
            elif kind == 2:
                line[i] = (line[i] + up) & 255
            elif kind == 3:
                line[i] = (line[i] + (left + up) // 2) & 255
            elif kind == 4:
                guess = left + up - corner
                near = min((left, up, corner), key=lambda value: abs(guess - value))
                line[i] = (line[i] + near) & 255
        rows.append([tuple(line[x * size : x * size + 3]) for x in range(width)])
        previous = line
    return rows


def extent(profile):
    """Where a shape starts and ends along a line, from how much of it is in each pixel."""
    peak = max(profile)
    inside = [i for i, value in enumerate(profile) if value > peak * 0.1]
    first, last = inside[0], inside[-1]
    return first + 1 - profile[first] / peak, last + profile[last] / peak


def shapes(rows, scale):
    """The shapes in the sidebar's part of the title bar, from left to right, as (left, right, top, bottom) in points."""
    top, bottom = 8 * scale, (TITLE_BAR - 8) * scale
    middle = TITLE_BAR // 2 * scale
    background = rows[middle][150 * scale]

    def ink(x, y):
        return max(abs(a - b) for a, b in zip(rows[y][x], background))

    columns = []
    for x in range(10 * scale, 236 * scale):
        columns.append(max(ink(x, y) for y in range(top, bottom)))
    found, start = [], None
    for i, value in enumerate(columns + [0]):
        if value > 24 and start is None:
            start = i
        elif value <= 24 and start is not None:
            a, b = 10 * scale + max(start - 1, 0), 10 * scale + min(i + 1, len(columns))
            start = None
            left, right = extent([max(ink(x, y) for y in range(top, bottom)) for x in range(a, b)])
            above, below = extent([max(ink(x, y) for x in range(a, b)) for y in range(top, bottom)])
            found.append(tuple(v / scale for v in (a + left, a + right, top + above, top + below)))
    return found


def main():
    options = argparse.ArgumentParser(description="Measures the macOS window buttons in a picture of the window.")
    options.add_argument("pictures", nargs="+")
    given = options.parse_args()

    print("| Picture | Close button: left edge | Size | Centre | Icons beside the buttons: centre |")
    print("| --- | --- | --- | --- | --- |")
    problems = []
    for path in given.pictures:
        rows = read_png(path)
        # Two pixels per point on a Retina display. A window that did not fit the screen is a little narrower.
        found = shapes(rows, max(1, round(len(rows[0]) / WINDOW)))
        if len(found) < 4:
            sys.exit(f"{path}: expected three buttons and an icon in the sidebar's title bar, found {len(found)} shapes")
        close, icons = found[0], found[3:]
        centre, *icon_centres = ((shape[2] + shape[3]) / 2 for shape in (close, *icons))
        name = path.replace("\\", "/").rsplit("/", 1)[-1]
        print(
            f"| {name} | {close[0]:.2f} | {close[1] - close[0]:.2f} × {close[3] - close[2]:.2f} | {centre:.2f} "
            f"| {', '.join(f'{line:.2f}' for line in icon_centres)} |"
        )
        if abs(close[0] - CONTENT_INSET) > TOLERANCE:
            problems.append(f"{name}: the close button starts at x = {close[0]:.2f}, not {CONTENT_INSET}")
        for line in icon_centres:
            if abs(centre - line) > TOLERANCE:
                problems.append(f"{name}: the close button's centre is at y = {centre:.2f}, an icon's at {line:.2f}")
    print()
    print(f"In points from the top left of the window. The targets are a left edge of {CONTENT_INSET} and one centre line.")
    for problem in problems:
        print(f"\n**{problem}**")
    if problems:
        print("\nChange `trafficLightOffset` in `src/shell/window.ts` and `controlsOffset` in `nsh.json`.")
        sys.exit(1)


if __name__ == "__main__":
    main()
