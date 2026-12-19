#!/usr/bin/env python3
"""userland/login.dat (cru, ~75 KB) -> userland/login.z (PackBits, ~20 KB): e o .z que o kernel embute (pkg/lightdm/src/dm.rs).
Formato: u32 LE = tamanho cru; depois ctl: 0..127 = copia ctl+1 bytes literais; 128..255 = repete o proximo byte (ctl-126) vezes (2..129).
Sem perdas (confere ao gerar). Uso: python3 tools/zlogin.py   (tools/mklogin.py ja chama no fim)"""
import os, struct

def pack(b):
    o, i, n = bytearray(), 0, len(b)
    while i < n:
        j = i
        while j + 1 < n and b[j + 1] == b[i] and j - i < 128: j += 1
        run = j - i + 1
        if run >= 2: o += bytes([126 + run, b[i]]); i += run; continue
        k = i
        while k < n and k - i < 128 and not (k + 1 < n and b[k + 1] == b[k]): k += 1
        o += bytes([k - i - 1]) + b[i:k]; i = k
    return struct.pack("<I", n) + bytes(o)

def unpack(z):
    n, = struct.unpack("<I", z[:4]); o, i = bytearray(), 4
    while i < len(z):
        c = z[i]; i += 1
        if c < 128: o += z[i:i + c + 1]; i += c + 1
        else: o += bytes([z[i]]) * (c - 126); i += 1
    assert len(o) == n
    return bytes(o)

def main():
    base = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "userland")
    raw = open(os.path.join(base, "login.dat"), "rb").read(); z = pack(raw)
    assert unpack(z) == raw, "round-trip falhou"
    open(os.path.join(base, "login.z"), "wb").write(z)
    print("userland/login.z:", len(raw), "->", len(z), "bytes")

if __name__ == "__main__": main()
