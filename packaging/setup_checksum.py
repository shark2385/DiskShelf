"""Populate NSIS's optional PE checksum on a freshly built unsigned x64 setup."""
from pathlib import Path
from struct import iter_unpack, pack_into, unpack_from
import sys


def set_checksum(path: Path):
    data = bytearray(path.read_bytes())
    pe = unpack_from("<I", data, 0x3C)[0]
    optional = pe + 24
    if data[pe:pe + 4] != b"PE\0\0" or unpack_from("<H", data, optional)[0] != 0x20B:
        raise ValueError("Expected PE32+")
    # The fifth data directory in PE32+ is the certificate table.
    if any(unpack_from("<II", data, optional + 112 + 4 * 8)):
        raise ValueError("Signed input is not supported")
    field = optional + 64
    if field + 4 > 512:
        raise ValueError("Checksum must be outside the NSIS archive CRC range")
    pack_into("<I", data, field, 0)
    value = sum(n for (n,) in iter_unpack("<H", data + bytes(len(data) & 1)))
    while value > 0xFFFF:
        value = (value & 0xFFFF) + (value >> 16)
    pack_into("<I", data, field, value + len(data))
    path.write_bytes(data)
    print(path.name, "PE checksum", hex(value + len(data)))


if __name__ == "__main__":
    set_checksum(Path(sys.argv[1]))
