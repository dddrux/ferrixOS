#!/usr/bin/env python3
"""MP1: impede que codigo de processador se espalhe fora de kernel/src/arch/.
tools/arqcheck.txt guarda a divida atual por arquivo; ela so pode diminuir. `--grava` atualiza o arquivo."""
import pathlib, re, sys
root = pathlib.Path(__file__).resolve().parent.parent
base = root / 'tools/arqcheck.txt'
pad = re.compile(r'\b(?:global_)?asm!\s*\(|core::arch::')
# portas de E/S: so nos modulos de hardware do PC (e nas pontes para drivers)
portas = re.compile(r'(?<![.\w])(?:out|in)[bwl]\(|arch::(?:out|in)[bwl]\b|arch::\{[^}]*\b(?:out|in)[bwl]\b')
PC = {'bochs', 'hal', 'input', 'kelf', 'keyboard', 'pci', 'pic', 'pit', 'power', 'rtc', 'serial', 'uhci', 'rtl8139'}
fora = []
atual = {}
for p in sorted((root / 'kernel/src').rglob('*.rs')):
    rel = p.relative_to(root).as_posix()
    if rel.startswith('kernel/src/arch/'): continue
    n = sum(len(pad.findall(l.split('//')[0])) for l in p.read_text(errors='replace').splitlines())
    if n: atual[rel] = n
    if p.stem not in PC and portas.search('\n'.join(l.split('//')[0] for l in p.read_text(errors='replace').splitlines())):
        fora.append(rel)
if fora: sys.exit('arqcheck: portas de E/S fora de arch/ e dos modulos do PC: ' + ', '.join(fora))
if '--grava' in sys.argv:
    base.write_text(''.join(f'{n} {f}\n' for f, n in atual.items())); sys.exit(0)
limite = {f: int(n) for n, f in (l.split() for l in base.read_text().splitlines())}
ruim = [f'{f}: {n} (limite {limite.get(f, 0)})' for f, n in atual.items() if n > limite.get(f, 0)]
if ruim: sys.exit('arqcheck: mova para kernel/src/arch/:\n  ' + '\n  '.join(ruim))
print(f'arqcheck ok: {sum(atual.values())} usos a migrar em {len(atual)} arquivos')
