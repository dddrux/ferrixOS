#!/usr/bin/env python3
"""P64: gera patch-NN.zip (so arquivos alterados/novos vs. o zip-base) e ACUMULA em patch-acumulativo-00.zip.
Uso:  python3 tools/patch.py --base /caminho/a.zip NN "descricao curta" [--acum patch-acumulativo-00.zip] [--out DIR]
- base: o zip do projeto como o usuario enviou (antes das suas mudancas nesta conversa).
- acum: acumulativo ja existente (o usuario cola na conversa nova); se nao existir, comeca um.
O acumulativo guarda a ULTIMA versao de cada arquivo alterado desde o inicio da serie + docs/ACUMULATIVO.md (log) -> aplicar por cima do projeto original reproduz o estado atual.
Ignora target/ out/ .git/ e binarios gerados (*.elf *.bin *.img *.ko *.o)."""
import sys, os, zipfile, argparse, datetime, re
SKIP_DIR = ('target/', 'out/', '.git/'); SKIP_EXT = ('.elf', '.bin', '.img', '.ko', '.o')
LOG = 'docs/ACUMULATIVO.md'
def tree(root):
    for r, ds, fs in os.walk(root):
        for f in fs:
            p = os.path.relpath(os.path.join(r, f), root).replace(os.sep, '/')
            if p.startswith(SKIP_DIR) or p.endswith(SKIP_EXT) or p.startswith('patch-'): continue
            yield p
def main():
    ap = argparse.ArgumentParser(); ap.add_argument('num'); ap.add_argument('desc'); ap.add_argument('--base', required=True)
    ap.add_argument('--acum', default='patch-acumulativo-00.zip'); ap.add_argument('--out', default='.'); ap.add_argument('--root', default='.')
    a = ap.parse_args(); base = zipfile.ZipFile(a.base)
    nomes = [n for n in base.namelist() if not n.endswith('/')]
    tops = {n.split('/')[0] for n in nomes}; pre = (tops.copy().pop() + '/') if len(tops) == 1 and all('/' in n for n in nomes) else ''
    old = {n[len(pre):]: base.read(n) for n in nomes}
    changed = []
    for p in tree(a.root):
        d = open(os.path.join(a.root, p), 'rb').read()
        if old.get(p) != d: changed.append((p, d))
    changed.sort()
    if not changed: sys.exit('nada mudou em relacao ao base')
    os.makedirs(a.out, exist_ok=True); pz = os.path.join(a.out, f'patch-{a.num}.zip')
    with zipfile.ZipFile(pz, 'w', zipfile.ZIP_DEFLATED) as z:
        for p, d in changed: z.writestr(p, d)
    # acumula
    files, log = {}, ''
    if os.path.exists(a.acum):
        with zipfile.ZipFile(a.acum) as z:
            for n in z.namelist(): files[n] = z.read(n)
        log = files.pop(LOG, b'').decode()
    for p, d in changed: files[p] = d
    if not log: log = '# ACUMULATIVO 00 — log da serie de patches\n\nAplicar por cima do projeto original (a.zip): `unzip -o patch-acumulativo-00.zip`. Depois: `make userland && make -s 2>&1 | tail -20`.\nLeia `docs/SKILL.md` e `docs/PLANO-UNIVERSAL.md` antes de continuar.\n\n| patch | data | descricao | arquivos |\n|---|---|---|---|\n'
    row = f"| {a.num} | {datetime.date.today()} | {a.desc.replace('|', '/')} | {len(changed)} |\n"
    log = re.sub(rf'^\| {re.escape(a.num)} \|.*\n', '', log, flags=re.M) + row  # reexecutar o mesmo numero substitui a linha
    files[LOG] = log.encode()
    with zipfile.ZipFile(a.acum, 'w', zipfile.ZIP_DEFLATED) as z:
        for n in sorted(files): z.writestr(n, files[n])
    print(f'{pz}: {len(changed)} arquivo(s) | {a.acum}: {len(files)} arquivo(s)')
if __name__ == '__main__': main()
