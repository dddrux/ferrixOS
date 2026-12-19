#!/usr/bin/env python3
"""Acrescenta/substitui UM icone proprio (tools/<arq>.png) em userland/oxygen.dat sem precisar do repositorio oxygen-icons.
Uso: tools/addicone.py GBA gba.png 48 32   (o id e a posicao de IDENT em ICONS de mkoxygen.py; ids antigos nao mudam)"""
import sys, os, struct
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import mkoxygen as m
def main(ident, arq, tams):
    base = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
    nid = [i for i, x in enumerate(m.ICONS) if x[0] == ident][0]
    p = f"{base}/userland/oxygen.dat"; d = open(p, "rb").read(); assert d[:4] == b"OXY1"
    n = struct.unpack_from("<H", d, 4)[0]; ents = []
    for k in range(n):
        i, s, nc, off = struct.unpack_from("<BBHI", d, 6 + 8 * k); c = nc or 256
        if i != nid: ents.append((i, s, d[off:off + c * 4 + s * s]))
    for s in tams: ents.append((nid, s, m.pack(m.load(None, "@" + arq, s), 256)[0]))
    ents.sort(key=lambda e: (e[0], -e[1])); off = 6 + 8 * len(ents)
    out = bytearray(b"OXY1" + struct.pack("<H", len(ents)))
    for i, s, b in ents: out += struct.pack("<BBHI", i, s, 0, off); off += len(b)
    for i, s, b in ents: out += b
    open(p, "wb").write(out); print(len(ents), "imagens,", len(out), "bytes")
main(sys.argv[1], sys.argv[2], [int(x) for x in sys.argv[3:]])
