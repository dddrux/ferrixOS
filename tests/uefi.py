"""Após make uefi, valide o shell nas duas arquiteturas com OVMF."""
import argparse
import subprocess
import tempfile
from pathlib import Path

p = argparse.ArgumentParser()
p.add_argument('bits', choices=['32','64'])
p.add_argument('code', type=Path)
p.add_argument('vars', type=Path)
args = p.parse_args()
with tempfile.TemporaryDirectory() as tmp:
    nvram = Path(tmp) / 'vars.fd'
    nvram.write_bytes(args.vars.read_bytes())
    cmd = ['qemu-system-x86_64', '-machine', 'q35', '-m', '256', '-no-reboot',
           '-drive', f'if=pflash,format=raw,readonly=on,file={args.code}',
           '-drive', f'if=pflash,format=raw,file={nvram}',
           '-drive', 'format=raw,file=fat:out/uefi,snapshot=on',
           '-display','none','-monitor','none','-serial','stdio']
    with subprocess.Popen(cmd, stdin=subprocess.PIPE, stdout=subprocess.PIPE) as vm:
        import select
        import time
        log = b''
        def until(marker):
            global log
            limit = time.monotonic()+30
            while marker not in log:
                if time.monotonic()>limit or vm.poll() is not None:
                    raise RuntimeError(log[-600:])
                if select.select([vm.stdout], [], [], .5)[0]:
                    log += vm.stdout.read1(4096)
        try:
            until(b'ferrix> ')
            assert f'UEFI {args.bits} bits'.encode() in log
            vm.stdin.write(b'mem\rlshw\r')
            vm.stdin.flush()
            until(b'PS/2 + COM1')
            assert b'RAM livre:' in log and b'GOP ' in log
            print(log[log.index(b'FerrixOS'):].decode(errors='replace'))
        finally:
            vm.terminate()
