#!/usr/bin/env python3
"""Cria a particao ROMS (FAT16, 128 MiB, tipo 0x06) no fim do pendrive, encolhendo o HOME (0xDA). So mexe na tabela de particoes.
  sudo tools/criar-roms.py /dev/sdX      (o gravar-usb.sh ja chama isto e formata com mkfs.vfat)
Imprime "LBA SETORES" da nova particao (ou nada, se ja existir). Rode depois de esticar-home.py."""
import os, struct, sys

HOME, ROMS, SECT = 0xDA, 0x06, 128 * 2048   # 0x06 (FAT16): o 0x0E ja e o do log do sistema

def main():
    with open(sys.argv[1], "r+b") as f:
        f.seek(0); mbr = bytearray(f.read(512))
        if mbr[510:512] != b"\x55\xaa": sys.exit("sem tabela de particoes")
        e = [mbr[446 + 16 * i:462 + 16 * i] for i in range(4)]
        if any(x[4] == ROMS for x in e): print("ROMS ja existe", file=sys.stderr); return
        h = next((i for i in range(4) if e[i][4] == HOME), None)
        free = next((i for i in range(4) if e[i][4] == 0), None)
        if h is None or free is None: sys.exit("precisa de uma particao HOME e de uma entrada livre na tabela")
        lba, n = struct.unpack("<II", e[h][8:16])
        roms = (lba + n - SECT) // 2048 * 2048           # alinha em 1 MiB; HOME termina onde ROMS comeca
        if roms - lba < 2 * 65536: sys.exit("pendrive pequeno: HOME precisa de 64 MiB + 128 MiB de ROMS")
        mbr[446 + 16 * h + 12:446 + 16 * h + 16] = struct.pack("<I", roms - lba)
        mbr[446 + 16 * free:462 + 16 * free] = struct.pack("<B3sB3sII", 0, b"\xfe\xff\xff", ROMS, b"\xfe\xff\xff", roms, SECT)
        f.seek(0); f.write(mbr); f.flush(); os.fsync(f.fileno())
        print(roms, SECT)

main()
