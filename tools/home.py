#!/usr/bin/env python3
"""Le e grava o HOME do pendrive do Ferrix pelo PC (formato em kcore/src/homefs.rs). Rode com o pendrive fora de uso pelo Ferrix.
  sudo tools/home.py /dev/sdX listar
  sudo tools/home.py /dev/sdX colocar jogo.gba pasta ...   (vai para /home/live; substitui se ja existir)
  sudo tools/home.py /dev/sdX semear tools/semente         (copia para /home/live so o que ainda nao existe)
  sudo tools/home.py /dev/sdX extras extras/               (copia a pasta para /home/live/extras; nomes saneados: sem espaco/parenteses, ate 63 bytes)
  sudo tools/home.py /dev/sdX extrair destino/
HOME no formato antigo (tar): listar/extrair funcionam; para gravar, ligue o Ferrix uma vez (ele converte)."""
import os, re, struct, sys, zlib

KIND, MAGIC, OLD = 0xDA, b"FERRIXFS1\n\0\0", b"FERRIXHOME1\n"

def abrir(dev):
    f = open(dev, "r+b")
    mbr = f.read(512)
    for i in range(4):
        e = mbr[446 + 16 * i:462 + 16 * i]
        if len(e) == 16 and e[4] == KIND:
            lba, n = struct.unpack("<II", e[8:16])
            idx = min(max(n // 128, 4096), 65536) & ~7
            if n < 2 * idx + 2048:
                sys.exit("particao HOME pequena demais")
            return f, dict(base=lba * 512, n=n, idx=idx * 512, data=lba * 512 + 2 * idx * 512, dsec=n - 2 * idx)
    sys.exit("sem particao HOME: regrave o pendrive com a versao nova (gravar-usb.sh)")

def cab(f, g, i):
    f.seek(g["base"] + i * g["idx"]); h = f.read(512)
    if h[:12] != MAGIC:
        return None
    seq, n, soma = struct.unpack("<III", h[12:24])
    if n > g["idx"] - 512:
        return None
    f.seek(g["base"] + i * g["idx"] + 512); d = f.read(n)
    return (seq, i, d) if len(d) == n and zlib.adler32(d) == soma else None

def parse(d):
    r, p = {}, 0
    while p < len(d) and d[p]:
        kind, pl = d[p], d[p + 1]
        path = d[p + 2:p + 2 + pl].decode(); p += 2 + pl
        ln, ne = struct.unpack("<IH", d[p:p + 6]); p += 6
        ext = [struct.unpack("<II", d[p + 8 * k:p + 8 * k + 8]) for k in range(ne)]; p += 8 * ne
        r[path] = (kind, ln, ext)
    return r

def carregar(f, g):
    """(seq, proximo slot, {caminho: (tipo, tamanho, extents)}) ou legado."""
    ok = sorted([c for c in (cab(f, g, 0), cab(f, g, 1)) if c], reverse=True)
    if ok:
        return ok[0][0], 1 - ok[0][1], parse(ok[0][2])
    slot = (g["n"] // 2 & ~7) * 512
    for i in (0, 1):
        f.seek(g["base"] + i * slot)
        if f.read(12) == OLD:
            return None
    return 0, 0, {}

def ler(f, g, ent):
    kind, ln, ext = ent
    b = bytearray()
    for s, n in ext:
        f.seek(g["data"] + s * 512); b += f.read(n * 512)
    return bytes(b[:ln])

def legado(f, g):
    import io, tarfile
    slot = (g["n"] // 2 & ~7) * 512; best = None
    for i in (0, 1):
        f.seek(g["base"] + i * slot); h = f.read(512)
        if h[:12] == OLD:
            seq, n, soma = struct.unpack("<III", h[12:24]); d = f.read(n)
            if len(d) == n and zlib.adler32(d) == soma and (best is None or seq > best[0]):
                best = (seq, d)
    if not best:
        sys.exit("HOME antigo corrompido")
    with tarfile.open(fileobj=io.BytesIO(best[1])) as t:
        return {"/" + m.name.rstrip("/"): (m.isdir(), None if m.isdir() else t.extractfile(m).read()) for m in t}

class Livre:
    def __init__(self, total, usados):
        self.l, p = [], 0
        for s, n in sorted(usados):
            if s > p: self.l.append([p, s - p])
            p = max(p, s + n)
        if p < total: self.l.append([p, total - p])
    def alocar(self, n):
        if n == 0: return []
        for e in self.l:
            if e[1] >= n:
                r = (e[0], n); e[0] += n; e[1] -= n; self.l = [x for x in self.l if x[1]]; return [r]
        if sum(x[1] for x in self.l) < n: sys.exit("pendrive cheio")
        r = []
        while n:
            e = self.l[0]; k = min(n, e[1]); r.append((e[0], k)); e[0] += k; e[1] -= k; n -= k
            self.l = [x for x in self.l if x[1]]
        return r

def gravar(f, g, seq, slot, idx, novos):
    """novos: {caminho: bytes | None(pasta)}. Dados em espaco livre; indice no slot mais antigo; cabecalho por ultimo."""
    livre = Livre(g["dsec"], [e for v in idx.values() for e in v[2]])
    for p, dados in novos.items():
        if dados is None:
            idx[p] = (ord("5"), 0, []); continue
        ext = livre.alocar((len(dados) + 511) // 512); o = 0
        for s, n in ext:
            f.seek(g["data"] + s * 512); b = dados[o:o + n * 512]; f.write(b.ljust(n * 512, b"\0")); o += n * 512
        idx[p] = (ord("0"), len(dados), ext)
    d = bytearray()
    for p in sorted(idx):
        kind, ln, ext = idx[p]; pb = p.encode()
        d += bytes([kind, len(pb)]) + pb + struct.pack("<IH", ln, len(ext)) + b"".join(struct.pack("<II", s, n) for s, n in ext)
    d.append(0)
    d += b"\0" * (-len(d) % 512)
    if len(d) > g["idx"] - 512: sys.exit("indice grande demais")
    f.flush(); os.fsync(f.fileno())
    at = g["base"] + slot * g["idx"]
    f.seek(at + 512); f.write(d); f.flush(); os.fsync(f.fileno())
    f.seek(at); f.write((MAGIC + struct.pack("<III", seq + 1, len(d), zlib.adler32(d))).ljust(512, b"\0")); f.flush(); os.fsync(f.fileno())

def sanear(n):
    """Nome seguro para o Ferrix: o shell separa por espaco e o HOME aceita ate 63 bytes. Espaco/parenteses/colchetes viram '_'; a extensao e mantida."""
    b, e = os.path.splitext(n)
    b = re.sub(r"[^A-Za-z0-9._-]+", "_", b).strip("_") or "arquivo"
    e = re.sub(r"[^A-Za-z0-9.]+", "", e)[:12]
    return b[:63 - len(e)] + e

def juntar(novos, origem, destino, so_novos, idx):
    if len(destino.encode()) > 95 or len(os.path.basename(destino).encode()) > 63:
        sys.exit("nome longo demais: " + destino)
    if so_novos and destino in idx:
        return
    if os.path.isdir(origem):
        novos[destino] = None
        for n in sorted(os.listdir(origem)):
            juntar(novos, os.path.join(origem, n), destino + "/" + n, so_novos, idx)
    else:
        with open(origem, "rb") as a:
            novos[destino] = a.read()

def main():
    if len(sys.argv) < 3 or sys.argv[2] not in ("listar", "colocar", "semear", "extras", "extrair"):
        sys.exit(__doc__)
    dev, cmd, args = sys.argv[1], sys.argv[2], sys.argv[3:]
    f, g = abrir(dev)
    st = carregar(f, g)
    if st is None:
        if cmd in ("colocar", "semear"):
            sys.exit("HOME no formato antigo: ligue o Ferrix uma vez para converter e tente de novo")
        t = legado(f, g)
        itens = {k: (None if d else v) for k, (d, v) in t.items()}
        leitor = lambda v: v
    else:
        seq, slot, idx = st
        itens = {k: (None if v[0] == ord("5") else v) for k, v in idx.items()}
        leitor = lambda v: ler(f, g, v)
    if cmd == "listar":
        for n, v in sorted(itens.items()):
            print(n + ("/" if v is None else "  (%d bytes)" % (len(v) if isinstance(v, bytes) else v[1])))
    elif cmd in ("colocar", "semear", "extras") and args:
        novos = {}
        base = "/home/live/"
        if "/home" not in idx: novos["/home"] = None
        if "/home/live" not in idx: novos["/home/live"] = None
        if cmd == "extras":
            if not os.path.isdir(args[0]): sys.exit("pasta nao existe: " + args[0])
            dest = base + "extras"
            novos[dest] = None
            usados = set()
            for n in sorted(os.listdir(args[0])):
                nn = sanear(n)
                while nn in usados: nn = "_" + nn[:62]
                usados.add(nn)
                juntar(novos, os.path.join(args[0], n), dest + "/" + nn, False, idx)
                if nn != n: print("  %s -> %s" % (n, nn))
            args = []
        for a in args:
            if cmd == "semear" and os.path.isdir(a):
                for n in sorted(os.listdir(a)): juntar(novos, os.path.join(a, n), base + n, True, idx)
            else:
                juntar(novos, a, base + os.path.basename(os.path.abspath(a)), cmd == "semear", idx)
        novos = {k: v for k, v in novos.items() if not (v is None and k in idx)}
        if novos:
            gravar(f, g, seq, slot, idx, novos)
        print("ok" if novos else "nada a fazer")
    elif cmd == "extrair" and len(args) == 1:
        raiz = os.path.abspath(args[0])
        for n, v in sorted(itens.items()):
            p = os.path.abspath(os.path.join(raiz, n.lstrip("/")))
            if not p.startswith(raiz + os.sep): continue
            os.makedirs(p if v is None else os.path.dirname(p), exist_ok=True)
            if v is not None:
                with open(p, "wb") as s: s.write(leitor(v))
        print("ok")
    else:
        sys.exit(__doc__)

main()
