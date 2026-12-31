#!/usr/bin/env python3
"""Draws the icon of the app into apps/window/icons. Needs a Mac for the .icns."""
import os, struct, subprocess, tempfile, zlib

OUT = os.path.join(os.path.dirname(__file__), "../apps/window/icons")
PADS = [(255, 92, 72), (255, 170, 50), (90, 210, 120), (70, 150, 255)]


def box(x, y, x0, y0, x1, y1, r):
    """How much of the point is in a box with round corners."""
    dx = max(x0 + r - x, x - (x1 - r), 0)
    dy = max(y0 + r - y, y - (y1 - r), 0)
    return min(max(r - (dx * dx + dy * dy) ** 0.5 + 0.5, 0), 1)


def picture(n):
    u = n / 1024
    shapes = [((92, 92, 932, 932, 190), (30, 31, 38)), ((190, 190, 834, 330, 28), (235, 238, 245))]
    for row in range(3):
        for col in range(4):
            x, y = 190 + col * 166, 380 + row * 156
            on = (row + col) % 3 == 0
            shapes.append(((x, y, x + 146, y + 130, 24), PADS[col] if on else (72, 75, 88)))
    out = bytearray()
    for y in range(n):
        out.append(0)
        for x in range(n):
            rgb, a = (0, 0, 0), 0.0
            for i, (b, color) in enumerate(shapes):
                m = box(x + 0.5, y + 0.5, *(v * u for v in b))
                if i == 0:
                    rgb, a = color, m
                elif m:
                    rgb = tuple(o * (1 - m) + c * m for o, c in zip(rgb, color))
            out += bytes([int(v) for v in rgb] + [int(a * 255)])
    part = lambda t, d: struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d))
    head = struct.pack(">IIBBBBB", n, n, 8, 6, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + part(b"IHDR", head) + part(b"IDAT", zlib.compress(bytes(out), 9)) + part(b"IEND", b"")


all_ = {n: picture(n) for n in (16, 32, 48, 64, 128, 256, 512, 1024)}
open(f"{OUT}/icon.png", "wb").write(all_[512])
sizes = (16, 32, 48, 256)
at, heads, body = 6 + 16 * len(sizes), b"", b""
for n in sizes:
    heads += struct.pack("<BBBBHHII", n % 256, n % 256, 0, 0, 1, 32, len(all_[n]), at + len(body))
    body += all_[n]
open(f"{OUT}/icon.ico", "wb").write(struct.pack("<HHH", 0, 1, len(sizes)) + heads + body)
with tempfile.TemporaryDirectory(suffix=".iconset") as t:
    for n in (16, 32, 128, 256, 512):
        open(f"{t}/icon_{n}x{n}.png", "wb").write(all_[n])
        open(f"{t}/icon_{n}x{n}@2x.png", "wb").write(all_[2 * n])
    subprocess.run(["iconutil", "-c", "icns", t, "-o", f"{OUT}/icon.icns"], check=True)
