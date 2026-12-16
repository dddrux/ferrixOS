#!/usr/bin/env python3
"""Estica a particao HOME (tipo 0xDA) ate o fim do dispositivo/imagem, para o /home usar o pendrive inteiro.
  sudo tools/esticar-home.py /dev/sdX      (o gravar-usb.sh ja chama isto)
  tools/esticar-home.py out/ferrix.img     (o make run ja chama isto)
So mexe na tabela de particoes (setor 0); os dados do HOME nao sao tocados. O Ferrix divide a particao em 2 slots A/B."""
import os, struct, sys

KIND, MAX = 0xDA, 0xFFFFFFFF

def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    with open(sys.argv[1], "r+b") as f:
        total = f.seek(0, os.SEEK_END) // 512
        if os.environ.get("FERRIX_DISCO_MIB"): total = min(total, int(os.environ["FERRIX_DISCO_MIB"]) * 2048)  # pendrive com capacidade falsa: limite o uso ao tamanho real
        f.seek(0)
        mbr = bytearray(f.read(512))
        if mbr[510:512] != b"\x55\xaa":
            sys.exit("sem tabela de particoes (regrave com a imagem nova)")
        for i in range(4):
            o = 446 + 16 * i
            if mbr[o + 4] == KIND:
                lba = struct.unpack("<I", mbr[o + 8:o + 12])[0]
                fim = min([struct.unpack("<I", mbr[446 + 16 * j + 8:446 + 16 * j + 12])[0] for j in range(4) if mbr[446 + 16 * j + 4] and struct.unpack("<I", mbr[446 + 16 * j + 8:446 + 16 * j + 12])[0] > lba] + [total])
                n = min(fim - lba, MAX - lba) & ~7
                if n < 2 * 65536:
                    sys.exit("dispositivo pequeno demais para o HOME (minimo 64 MiB depois do sistema)")
                mbr[o + 12:o + 16] = struct.pack("<I", n)
                f.seek(0); f.write(mbr); f.flush(); os.fsync(f.fileno())
                print("HOME: %d MiB (2 slots de %d MiB)" % (n // 2048, n // 4096))
                return
        sys.exit("sem particao HOME na tabela")

main()
