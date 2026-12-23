"""Teste de integracao. Requer make imagem-chrome, npm ci em tools/chrome e Chrome."""
import os, socket, subprocess, tempfile, time
from pathlib import Path

with tempfile.TemporaryDirectory() as tmp:
    monitor = tmp + "/monitor"
    out = Path(os.environ.get("FERRIX_SHOTS", tmp))
    log = out/"chrome.log"
    with log.open("w") as fp, subprocess.Popen(["node","tools/chrome/start.mjs"],
            env=dict(os.environ,FERRIX_MONITOR=monitor),stdout=fp,stderr=fp) as proc, socket.socket(socket.AF_UNIX) as s:
        def wait(pred,limit=20):
            until=time.monotonic()+limit
            while not pred():
                if time.monotonic()>until or proc.poll() is not None:
                    raise RuntimeError(log.read_text())
                time.sleep(.1)
        def cmd(c):
            s.sendall((c+"\n").encode())
        def keys(seq):
            for k in seq:
                cmd("sendkey "+{"." : "dot"}.get(k,k)+" 65")
                time.sleep(.15)
        def shot(name):
            cmd(f"screendump {out}/{name}.ppm")
            time.sleep(.6)
        try:
            wait(lambda:Path(monitor).exists())
            s.connect(monitor)
            time.sleep(9)
            for _ in range(2):
                keys([*"live","ret"])
                time.sleep(1)
            time.sleep(1)
            keys(["ctrl-alt-b"])
            time.sleep(.6)
            keys(["ctrl-g",*"demo.ferrix.invalid","ret"])
            wait(lambda:"quadro 1 demo.ferrix.invalid 32" in log.read_text())
            time.sleep(.6)
            shot("first")
            keys(["tab"])
            wait(lambda:"quadro 7 demo.ferrix.invalid 32" in log.read_text())
            time.sleep(.5)
            keys(["ret"])
            wait(lambda:"quadro 7 demo.ferrix.invalid 64" in log.read_text())
            time.sleep(.6)
            shot("second")
            # Compara so o painel do resultado no framebuffer, excluindo foco e relogio.
            def panel(name):
                data=(out/(name+".ppm")).read_bytes()
                assert data.startswith(b"P6\n1024 600\n255\n")
                pixels=data.split(b"\n",3)[3]
                return b"".join(pixels[(y*1024+470)*3:(y*1024+620)*3] for y in range(165,260))
            assert panel("first")!=panel("second")
            assert b"\x71\xf4\xd1" in panel("second") or b"\x71\xf4\xd1" in (out/"second.ppm").read_bytes()
            if os.getenv("FERRIX_ONLINE"):
                keys(["ctrl-g",*"example.com","ret"])
                wait(lambda:"quadro 1 example.com" in log.read_text())
                time.sleep(.6)
                shot("external")
            print(log.read_text())
        finally:
            if proc.poll() is None:
                try:
                    shot("last")
                    cmd("quit")
                except OSError:
                    proc.terminate()
