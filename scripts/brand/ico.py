"""Pack PNG files into a .ico (PNG-compressed entries, supported since Windows Vista).

    python3 -I scripts/brand/ico.py out.ico 16.png 32.png 48.png
"""
import struct
import sys

out, *inputs = sys.argv[1:]
images = [open(path, "rb").read() for path in inputs]
header = struct.pack("<HHH", 0, 1, len(images))
offset = 6 + 16 * len(images)
entries = b""
for data in images:
    width, height = struct.unpack(">II", data[16:24])  # PNG IHDR
    entries += struct.pack("<BBBBHHII", width % 256, height % 256, 0, 0, 1, 32, len(data), offset)
    offset += len(data)
with open(out, "wb") as file:
    file.write(header + entries + b"".join(images))
