#!/usr/bin/env python3
"""P64: cria um instalador .epe (formato em kcore/src/epe.rs).
Uso: tools/mkepe.py NOME VERSAO PASTA_OU_BINARIO [-o saida.epe] [--exec bin/app]
- PASTA: todos os arquivos viram entradas (caminhos relativos); --exec diz qual e o binario principal (padrao: unico arquivo executavel ou o que tem o nome do app).
- BINARIO (arquivo unico): vira bin/NOME e o exec."""
import sys, os, struct, hashlib, argparse
def build(name, ver, files, exec_):
    body = b''.join(struct.pack('<HHI', len(p), m, len(d)) + p.encode() + d for p, m, d in files)
    h = bytearray(128); h[0:4] = b'EPE1'; struct.pack_into('<HHII', h, 4, 1, 1 if exec_ else 0, len(files), len(body))
    h[16:48] = hashlib.sha256(body).digest()
    for o, s, n in ((48, name, 24), (72, ver, 16), (88, exec_ or '', 32)):
        b = s.encode()[:n - 1]; h[o:o + len(b)] = b
    return bytes(h) + body
def main():
    ap = argparse.ArgumentParser(); ap.add_argument('nome'); ap.add_argument('versao'); ap.add_argument('origem'); ap.add_argument('-o'); ap.add_argument('--exec')
    a = ap.parse_args(); files = []
    if os.path.isdir(a.origem):
        for r, _, fs in os.walk(a.origem):
            for f in sorted(fs):
                full = os.path.join(r, f); rel = os.path.relpath(full, a.origem).replace(os.sep, '/')
                files.append((rel, 0o755 if os.access(full, os.X_OK) else 0o644, open(full, 'rb').read()))
        files.sort()
        ex = a.exec or next((p for p, m, _ in files if p.split('/')[-1] == a.nome), None) or next((p for p, m, _ in files if m & 0o111), None)
    else:
        files = [('bin/' + a.nome, 0o755, open(a.origem, 'rb').read())]; ex = 'bin/' + a.nome
    if not files: sys.exit('nada para empacotar')
    out = a.o or a.nome + '.epe'; data = build(a.nome, a.versao, files, ex)
    open(out, 'wb').write(data); print(f'{out}: {len(files)} arquivo(s), {len(data)} bytes, exec={ex}')
if __name__ == '__main__': main()
