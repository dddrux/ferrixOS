#!/usr/bin/env python3
"""Transforma a particao HOME do pendrive (ou imagem) em uma FAT32 "FERRIX" com /home/live e /root.
  sudo tools/pendrive-fat32.py /dev/sdX [arquivos ou pastas para /home/live ...]
APAGA o que houver na particao. Precisa de mkfs.vfat (dosfstools) e mcopy (mtools).
O kernel atual ainda NAO le este formato (patch 2)."""
import os, shutil, struct, subprocess, sys

def main():
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    dev, itens = sys.argv[1], sys.argv[2:]
    for p in ("mkfs.vfat", "mcopy", "mmd"):
        shutil.which(p) or sys.exit("falta " + p + " (instale dosfstools e mtools)")
    with open(dev, "r+b") as f:
        total = f.seek(0, os.SEEK_END) // 512
        if os.environ.get("FERRIX_DISCO_MIB"):
            total = min(total, int(os.environ["FERRIX_DISCO_MIB"]) * 2048)
        f.seek(0)
        mbr = bytearray(f.read(512))
        ent = [446 + 16 * i for i in range(4)]
        o = next((o for o in ent if mbr[o + 4] in (0xDA, 0x0C)), None)
        if mbr[510:512] != b"\x55\xaa" or o is None:
            sys.exit("imagem sem a particao do Ferrix (grave out/ferrix.img antes)")
        lba = struct.unpack("<I", mbr[o + 8:o + 12])[0]
        n = min(total - lba, 0xFFFFFFFF - lba) & ~2047
        if n < 128 * 2048:
            sys.exit("pequeno demais para FAT32 (minimo 128 MiB livres)")
        for e in ent:
            mbr[e:e + 16] = bytes(16)
        mbr[o:o + 16] = struct.pack("<B3sB3sII", 0x80, b"\xfe\xff\xff", 0x0C, b"\xfe\xff\xff", lba, n)
        f.seek(0); f.write(mbr); f.flush(); os.fsync(f.fileno())
    subprocess.run(["mkfs.vfat", "-I", "-F", "32", "-n", "FERRIX", "--offset", str(lba), dev, str(n // 2)], check=True, stdout=subprocess.DEVNULL)
    alvo = ["-i", "%s@@%d" % (dev, lba * 512)]
    env = dict(os.environ, MTOOLS_SKIP_CHECK="1")
    subprocess.run(["mmd", *alvo, "::/home", "::/home/live", "::/root"], check=True, env=env)
    for x in itens:
        subprocess.run(["mcopy", "-s", "-n", *alvo, x.rstrip("/"), "::/home/live/"], check=True, env=env)
    print("FERRIX (FAT32): %d MiB a partir do setor %d" % (n // 2048, lba))

main()
