#!/usr/bin/env python3
"""Prepara a particao unica FAT32 "FERRIX" do pendrive (ou imagem), depois de gravada out/ferrix.img.
  sudo tools/pendrive-fat32.py /dev/sdX [--restaurar PASTA] [--extras PASTA] arquivos-para-/home/live ...
Se a particao ja e FERRIX, NAO formata: saves e arquivos do usuario ficam. Precisa de dosfstools e mtools."""
import os, shutil, struct, subprocess, sys, tempfile

def main():
    a = sys.argv[1:]
    if not a: sys.exit(__doc__)
    dev = a.pop(0); opt = {"--restaurar": None, "--extras": None}; itens = []
    while a:
        x = a.pop(0)
        if x in opt: opt[x] = a.pop(0)
        else: itens.append(x)
    for p in ("mkfs.vfat", "mcopy", "mmd", "mdir"):
        shutil.which(p) or sys.exit("falta %s (sudo apt install dosfstools mtools)" % p)
    with open(dev, "r+b") as f:
        total = f.seek(0, os.SEEK_END) // 512
        if os.environ.get("FERRIX_DISCO_MIB"): total = min(total, int(os.environ["FERRIX_DISCO_MIB"]) * 2048)
        f.seek(0); mbr = bytearray(f.read(512))
        o = next((446 + 16 * i for i in range(4) if mbr[446 + 16 * i + 4] == 0x0C), None)
        if mbr[510:512] != b"\x55\xaa" or o is None: sys.exit("grave out/ferrix.img antes")
        lba = struct.unpack("<I", mbr[o + 8:o + 12])[0]
        n = min(total - lba, 0xFFFFFFFF - lba) & ~2047
        if n < 128 * 2048: sys.exit("pequeno demais para FAT32 (minimo 128 MiB)")
        # o 4o registro da tabela guarda o tamanho do kernel (bytes 508..510): nao pode ser zerado
        mbr[o:o + 16] = struct.pack("<B3sB3sII", 0x80, b"\xfe\xff\xff", 0x0C, b"\xfe\xff\xff", lba, n)
        f.seek(0); f.write(mbr)
        f.seek(lba * 512); bs = f.read(512)
        novo = not (bs[510:512] == b"\x55\xaa" and bs[71:82] == b"FERRIX     " and bs[82:87] == b"FAT32")
        f.flush(); os.fsync(f.fileno())
    if novo:
        subprocess.run(["mkfs.vfat", "-I", "-F", "32", "-n", "FERRIX", "-h", str(lba), "--offset", str(lba), dev, str(n // 2)], check=True, stdout=subprocess.DEVNULL)
    alvo = ["-i", "%s@@%d" % (dev, lba * 512)]
    env = dict(os.environ, MTOOLS_SKIP_CHECK="1")
    def tem(p): return subprocess.run(["mdir", *alvo, p], env=env, capture_output=True).returncode == 0
    def copiar(src, dst, sobrescrever):
        r = subprocess.run(["mcopy", "-s", "-D", "o" if sobrescrever else "s", *alvo, src, dst], env=env, capture_output=True, text=True)
        if r.returncode and sobrescrever: sys.exit("falha ao copiar %s: %s" % (src, r.stderr.strip()))
    if not tem("::/LOG.TXT"):   # primeiro arquivo do volume novo = contiguo (o kernel exige)
        with tempfile.NamedTemporaryFile() as t:
            t.truncate(8 << 20); copiar(t.name, "::/LOG.TXT", True)
    for d in ("::/home", "::/home/live", "::/home/live/extras", "::/root"):
        if not tem(d): subprocess.run(["mmd", *alvo, d], check=True, env=env)
    r = opt["--restaurar"]
    for sub in ("home/live", "root"):
        d = os.path.join(r, sub) if r else ""
        for x in sorted(os.listdir(d)) if os.path.isdir(d) else []:
            copiar(os.path.join(d, x), "::/%s/" % sub, True)
    for x in itens:   # programas sao atualizados; papeis de parede e afins nao sobrescrevem os seus
        copiar(x, "::/home/live/", os.path.basename(os.path.dirname(x)) != "semente")
    e = opt["--extras"]
    for x in sorted(os.listdir(e)) if e and os.path.isdir(e) else []:
        copiar(os.path.join(e, x), "::/home/live/extras/", False)
    print("  particao FERRIX: %d MiB, %s" % (n // 2048, "formatada" if novo else "atualizada (arquivos preservados)"))

main()
