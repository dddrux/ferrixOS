#!/usr/bin/env python3
"""Sobe a imagem no QEMU (sem janela), digita comandos pelo monitor e salva PNGs para o README.
Uso: tools/screenshots.py out/ferrix.img docs/img     (precisa: qemu-system-i386, Pillow)"""
import os, shutil, socket, subprocess, sys, tempfile, time
from PIL import Image

KEYS = {' ': 'spc', '\n': 'ret', '-': 'minus', '.': 'dot', '/': 'slash', '_': 'shift-minus'}
BOOT_WAIT = float(os.environ.get('FX_BOOT_WAIT', '8'))

class Mon:
    def __init__(s, path):
        s.k = socket.socket(socket.AF_UNIX)
        for _ in range(100):
            try: s.k.connect(path); break
            except OSError: time.sleep(0.1)
        else: raise SystemExit('monitor do QEMU nao abriu')
        s.k.settimeout(0.5); s.read()
    def read(s):
        try: return s.k.recv(65536)
        except OSError: return b''
    def cmd(s, c): s.k.sendall(c.encode() + b'\n'); time.sleep(0.15); s.read()
    def typ(s, txt, gap=0.12):
        for ch in txt:
            s.cmd('sendkey ' + KEYS.get(ch, ch)); time.sleep(gap)
    def shot(s, ppm): s.cmd('screendump ' + ppm); time.sleep(0.5)

def main(img, out):
    os.makedirs(out, exist_ok=True)
    tmp = tempfile.mkdtemp(); work = os.path.join(tmp, 'f.img'); shutil.copy(img, work)
    sock = os.path.join(tmp, 'mon.sock')
    q = subprocess.Popen(['qemu-system-i386', '-drive', f'file={work},format=raw', '-m', '128', '-display', 'none',
                          '-monitor', f'unix:{sock},server,nowait', '-serial', 'null'])
    try:
        m = Mon(sock); time.sleep(BOOT_WAIT)
        def snap(name):
            p = os.path.join(tmp, name + '.ppm'); m.shot(p)
            Image.open(p).convert('RGB').save(os.path.join(out, name + '.png')); print('ok', name)
        snap('login')
        m.typ('root\n'); time.sleep(1); m.typ('ferrix\n'); time.sleep(3)
        m.typ('neofetch\n'); time.sleep(2); snap('neofetch')
        m.typ('startx\n'); time.sleep(10); snap('desktop')
    finally:
        q.terminate()
        try: q.wait(5)
        except Exception: q.kill()
        shutil.rmtree(tmp, ignore_errors=True)

if __name__ == '__main__':
    if len(sys.argv) != 3: raise SystemExit(__doc__)
    main(sys.argv[1], sys.argv[2])
