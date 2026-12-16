#!/usr/bin/env python3
"""Empacota pkg/<nome> em .fpk (tar ustar): ./FPKINFO primeiro, depois a arvore de pkg/<nome>/rootfs.
Uso: tools/mkfpk.py pkg/gba out/pkg/gba.fpk"""
import os, sys, tarfile

def main(src, dst):
    root = os.path.join(src, "rootfs")
    os.makedirs(os.path.dirname(dst) or ".", exist_ok=True)
    def norm(ti):
        ti.uid = ti.gid = 0; ti.uname = ti.gname = ""; ti.mtime = 0
        ti.mode = 0o755 if ti.isdir() or ti.mode & 0o111 else 0o644
        return ti
    with tarfile.open(dst, "w", format=tarfile.USTAR_FORMAT) as t:
        t.add(os.path.join(src, "FPKINFO"), "./FPKINFO", filter=norm)
        for d, ds, fs in os.walk(root):
            ds.sort()
            for f in sorted(fs):
                if f == ".keep": continue
                p = os.path.join(d, f)
                t.add(p, "./" + os.path.relpath(p, root), filter=norm)
    print(dst, os.path.getsize(dst), "bytes")

if __name__ == "__main__":
    if len(sys.argv) != 3: sys.exit(__doc__)
    main(*sys.argv[1:])
