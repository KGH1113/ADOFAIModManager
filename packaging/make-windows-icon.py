#!/usr/bin/env python3
"""Build resources/AppIcon.ico from resources/AppIconMaster.png.

Run on macOS (it uses `sips` to resize): python3 packaging/make-windows-icon.py

Each size up to 128 px is stored as a 32-bit BGRA bitmap and 256 px as PNG,
the layout Windows Explorer, the taskbar, NSIS and LoadImageW all read in
full color. System.Drawing's Icon.Save, which this replaces, always wrote a
16-color image.
"""

import os
import struct
import subprocess
import sys
import tempfile
import zlib

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
MASTER = os.path.join(ROOT, "resources", "AppIconMaster.png")
OUTPUT = os.path.join(ROOT, "resources", "AppIcon.ico")
SIZES = [16, 20, 24, 32, 40, 48, 64, 96, 128, 256]


def resize(size, directory):
    path = os.path.join(directory, f"{size}.png")
    subprocess.run(
        ["sips", "-s", "format", "png", "-z", str(size), str(size), MASTER, "--out", path],
        check=True,
        stdout=subprocess.DEVNULL,
    )
    with open(path, "rb") as file:
        return file.read()


def chunks(data):
    position = 8
    while position < len(data):
        (length,) = struct.unpack(">I", data[position : position + 4])
        kind = data[position + 4 : position + 8]
        yield kind, data[position + 8 : position + 8 + length]
        position += 12 + length


def decode_rgba(data):
    """Decode an 8-bit, non-interlaced RGB or RGBA PNG into RGBA rows."""
    if data[:8] != b"\x89PNG\r\n\x1a\n":
        raise ValueError("not a PNG")
    compressed = b""
    for kind, body in chunks(data):
        if kind == b"IHDR":
            width, height, depth, color, _, _, interlace = struct.unpack(">IIBBBBB", body)
        elif kind == b"IDAT":
            compressed += body
    if depth != 8 or color not in (2, 6) or interlace:
        raise ValueError(f"unsupported PNG layout depth={depth} color={color} interlace={interlace}")
    channels = 4 if color == 6 else 3
    stride = width * channels
    raw = zlib.decompress(compressed)
    rows, previous, position = [], bytearray(stride), 0
    for _ in range(height):
        kind = raw[position]
        line = bytearray(raw[position + 1 : position + 1 + stride])
        position += 1 + stride
        for i in range(stride):
            left = line[i - channels] if i >= channels else 0
            up = previous[i]
            corner = previous[i - channels] if i >= channels else 0
            if kind == 1:
                line[i] = (line[i] + left) & 0xFF
            elif kind == 2:
                line[i] = (line[i] + up) & 0xFF
            elif kind == 3:
                line[i] = (line[i] + ((left + up) >> 1)) & 0xFF
            elif kind == 4:
                p = left + up - corner
                pa, pb, pc = abs(p - left), abs(p - up), abs(p - corner)
                predictor = left if pa <= pb and pa <= pc else up if pb <= pc else corner
                line[i] = (line[i] + predictor) & 0xFF
        rows.append(bytes(line) if channels == 4 else bytes(
            b for j in range(0, stride, 3) for b in (*line[j : j + 3], 255)
        ))
        previous = line
    return width, height, rows


def bitmap_entry(png):
    width, height, rows = decode_rgba(png)
    header = struct.pack("<IiiHHIIiiII", 40, width, height * 2, 1, 32, 0, 0, 0, 0, 0, 0)
    pixels = bytearray()
    for row in reversed(rows):
        for i in range(0, len(row), 4):
            r, g, b, a = row[i : i + 4]
            pixels += bytes((b, g, r, a))
    mask_stride = ((width + 31) // 32) * 4
    mask = bytes(mask_stride * height)
    return header + bytes(pixels) + mask


def main():
    with tempfile.TemporaryDirectory() as directory:
        images = []
        for size in SIZES:
            png = resize(size, directory)
            images.append((size, png if size >= 256 else bitmap_entry(png)))
    offset = 6 + 16 * len(images)
    directory_bytes, payload = b"", b""
    for size, body in images:
        edge = 0 if size >= 256 else size
        directory_bytes += struct.pack("<BBBBHHII", edge, edge, 0, 0, 1, 32, len(body), offset + len(payload))
        payload += body
    with open(OUTPUT, "wb") as file:
        file.write(struct.pack("<HHH", 0, 1, len(images)) + directory_bytes + payload)
    print(f"{OUTPUT}: {len(images)} images, {os.path.getsize(OUTPUT)} bytes")


if __name__ == "__main__":
    sys.exit(main())
