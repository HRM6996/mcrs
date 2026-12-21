import gzip
import struct
import sys


def read(buf, pos, tag):
    if tag == 1:
        return struct.unpack_from(">b", buf, pos)[0], pos + 1
    if tag == 2:
        return struct.unpack_from(">h", buf, pos)[0], pos + 2
    if tag == 3:
        return struct.unpack_from(">i", buf, pos)[0], pos + 4
    if tag == 4:
        return struct.unpack_from(">q", buf, pos)[0], pos + 8
    if tag == 5:
        return struct.unpack_from(">f", buf, pos)[0], pos + 4
    if tag == 6:
        return struct.unpack_from(">d", buf, pos)[0], pos + 8
    if tag == 8:
        n = struct.unpack_from(">H", buf, pos)[0]
        return buf[pos + 2:pos + 2 + n].decode(), pos + 2 + n
    if tag == 9:
        inner, n = buf[pos], struct.unpack_from(">i", buf, pos + 1)[0]
        pos += 5
        out = []
        for _ in range(n):
            v, pos = read(buf, pos, inner)
            out.append(v)
        return out, pos
    if tag == 10:
        out = {}
        while buf[pos] != 0:
            t = buf[pos]
            name, pos = read(buf, pos + 1, 8)
            out[name], pos = read(buf, pos, t)
        return out, pos + 1
    if tag in (7, 11, 12):
        size = {7: 1, 11: 4, 12: 8}[tag]
        n = struct.unpack_from(">i", buf, pos)[0]
        return None, pos + 4 + n * size
    raise ValueError(tag)


buf = gzip.open(sys.argv[1]).read()
_, pos = read(buf, 1, 8)
root, _ = read(buf, pos, 10)
print(root)
