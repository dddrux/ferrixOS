#!/usr/bin/env python3
"""Testes de integracao no QEMU: (1) autoteste de boot com varias quantidades de RAM, (2) teclado (IRQ1 + layout) pelo monitor do QEMU."""
import os, re, socket, subprocess, sys, time
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
IMG_TEST, IMG = f"{ROOT}/out/ferrix-test.img", f"{ROOT}/out/ferrix.img"
bad = 0
def ok(c, m):
    global bad
    print(("  ok    " if c else "  FALHOU ") + m)
    bad += 0 if c else 1
def qemu(img, mem, extra=()):
    return ["qemu-system-i386", "-drive", f"file={img},format=raw", "-serial", "stdio", "-display", "none", "-m", str(mem), "-no-reboot", *extra]

# 1) boot automatico: o kernel de teste sai com codigo 33 (0x10<<1|1) se tudo passou
for mem in (16, 128, 1024, 3800):
    r = subprocess.run(qemu(IMG_TEST, mem, ["-device", "isa-debug-exit,iobase=0xf4,iosize=0x04"]), capture_output=True, text=True, timeout=60)
    out = r.stdout
    ok(r.returncode == 33 and bool(re.search(r"selftest +(\d+)/\1\b", out) and "FALHOU" not in out and "hello: VGA" in out and "ext   hello       ok" in out), f"boot com {mem} MiB de RAM (codigo {r.returncode})")
    if r.returncode != 33: print(out[-600:])
    if mem == 3800: ok("ram 3071 MiB" in out, "E820 com buraco de PCI: usa so 1 MiB..3 GiB e ignora a RAM acima de 4 GiB")

# 2) teclado: sendkey pelo monitor; ABNT2 e o padrao do kernel
sock = f"/tmp/ferrix-mon-{os.getpid()}.sock"
p = subprocess.Popen(qemu(IMG, 64, ["-monitor", f"unix:{sock},server,nowait"]), stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
os.set_blocking(p.stdout.fileno(), False)
buf = b""
def pump(t):
    global buf
    end = time.time() + t
    while time.time() < end:
        try: d = p.stdout.read(4096)
        except BlockingIOError: d = None
        if d: buf += d
        else: time.sleep(0.05)
try:
    pump(4); ok(b"[v] video" in buf, "kernel normal chega ao menu do live boot")
    for _ in range(50):
        if os.path.exists(sock): break
        time.sleep(0.1)
    m = socket.socket(socket.AF_UNIX); m.connect(sock); time.sleep(0.3); m.recv(4096)
    def key(k, wait=1.5):
        global buf
        mark = len(buf); m.send(f"sendkey {k}\n".encode()); pump(wait); return buf[mark:].decode(errors="replace")
    t = key("i"); ok("instalar: nao implementado" in t, "menu: instalar marcado como nao implementado")
    t = key("s", 2.5); ok("som:" in t and "bip de 440 Hz" in t, "teste de som cai no alto-falante do PC sem codec HDA")
    t = key("v", 1.0); t += key("x", 1.0); t = key("m"); ok("00:00.0 8086:1237" in t, "teste de video volta ao menu; lista PCI funciona")
finally:
    p.kill(); p.wait()
    if os.path.exists(sock): os.unlink(sock)
print("qemu: %s" % ("ok" if not bad else f"{bad} falha(s)")); sys.exit(1 if bad else 0)
