"""Abre o navegador nativo e verifica a sequência HTTP sem internet ou noVNC."""
import http.server
import os
from pathlib import Path
import subprocess
import tempfile
import threading
import time

image = Path(os.environ.get("FERRIX_IMG", "out/ferrix-live.img")).resolve()
requests = []


class Site(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        requests.append(self.path)
        data = (b"<h1>Ferrix Web</h1><p>Teste de rede dentro do Ferrix.</p>"
                b"<a href='docs/page?q=1&amp;b=2'>Segunda pagina</a>"
                if self.path == "/" else b"<h1>Segunda pagina</h1><p>Navegacao concluida.</p>")
        self.send_response(200)
        self.send_header("Content-type", "text/html")
        self.send_header("Content-length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)


with http.server.HTTPServer(("127.0.0.1", 0), Site) as site, tempfile.TemporaryDirectory() as tmp:
    threading.Thread(target=site.serve_forever, daemon=True).start()
    cmd = ["qemu-system-i386", "-m", "128", "-drive", f"format=raw,snapshot=on,file={image}",
           "-nic", "user,model=e1000", "-device", "VGA,edid=on,xres=1024,yres=600",
           "-monitor", "stdio", "-display", "none", "-serial", f"file:{tmp}/boot"]
    with subprocess.Popen(cmd, stdin=subprocess.PIPE, stdout=subprocess.DEVNULL, text=True) as vm:
        def monitor(line):
            print(line, file=vm.stdin, flush=True)

        def type_keys(keys):
            for key in keys:
                monitor("sendkey " + {".": "dot", ":": "shift-semicolon"}.get(key, key) + " 70")
                time.sleep(.17)

        try:
            time.sleep(10)
            for _ in range(2):
                type_keys([*"live", "ret"])
                time.sleep(1)
            time.sleep(2)
            type_keys(["ctrl-alt-b"])
            time.sleep(1)
            type_keys(f"10.0.2.2:{site.server_port}")
            second = "/docs/page?q=1&b=2"
            for i, (key, path) in enumerate([("ret", "/"), ("1", second), ("left", "/"),
                                             ("right", second), ("f5", second)]):
                type_keys([key])
                for _ in range(80):
                    if len(requests) > i:
                        break
                    time.sleep(.1)
                if len(requests) <= i and "FERRIX_SHOTS" in os.environ:
                    monitor(f"screendump {os.environ['FERRIX_SHOTS']}/failure.ppm")
                    time.sleep(.4)
                assert requests[i:] == [path], (key, requests)
                time.sleep(.7)
                if "FERRIX_SHOTS" in os.environ:
                    monitor(f"screendump {os.environ['FERRIX_SHOTS']}/{i}.ppm")
                    time.sleep(.3)
            print("OK Ferrix Web, link relativo, voltar, avancar e F5")
        finally:
            vm.terminate()
            site.shutdown()
