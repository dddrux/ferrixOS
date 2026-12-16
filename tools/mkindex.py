#!/usr/bin/env python3
"""Gera INDEX e INDEX.sha256 de um repositorio local de .fpk (formato lido por kcore::pkgmgr).
Uso: tools/mkindex.py DIR   (DIR com os *.fpk; no Ferrix: pkg repo DIR)"""
import hashlib, os, sys, tarfile

def info(path):
    with tarfile.open(path) as t:
        for m in t:
            if m.name.lstrip("./") == "FPKINFO":
                return dict(l.split(":", 1) for l in t.extractfile(m).read().decode().splitlines() if ":" in l)
    sys.exit(path + ": sem FPKINFO")

def main(d):
    blocks = []
    for f in sorted(os.listdir(d)):
        if not f.endswith(".fpk"): continue
        b = open(os.path.join(d, f), "rb").read()
        i = {k.strip(): v.strip() for k, v in info(os.path.join(d, f)).items()}
        blocks.append("name: %s\nversion: %s\ndesc: %s\ndepends: %s\nfile: %s\nsize: %d\nsha256: %s\n" % (
            i["name"], i["version"], i.get("desc", "").replace("\n", " "), i.get("depends", ""), f, len(b), hashlib.sha256(b).hexdigest()))
    idx = "\n".join(blocks).encode()
    open(os.path.join(d, "INDEX"), "wb").write(idx)
    open(os.path.join(d, "INDEX.sha256"), "w").write(hashlib.sha256(idx).hexdigest() + "  INDEX\n")
    print(d, len(blocks), "pacotes; sha256", hashlib.sha256(idx).hexdigest())

if __name__ == "__main__":
    if len(sys.argv) != 2: sys.exit(__doc__)
    main(sys.argv[1])
