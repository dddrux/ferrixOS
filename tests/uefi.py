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
            until(b'PS/2 + COM1\nferrix> ')
            log = b''
            vm.stdin.write(b'elf64\r')
            vm.stdin.flush()
            until(b'ferrix> ')
            assert (b'ELF64 Rust: 168 primos ate 1000' if args.bits=='64' else b'ELF64 requer UEFI X64') in log, log[-400:]
            print(log.decode(errors="replace"))
            commands = set()
            for case in Path(__file__).with_name('rescue.tsv').read_text().splitlines():
                cmd, _, expected = case.partition('\t')
                log = b''
                vm.stdin.write(cmd.encode()+b'\r')
                vm.stdin.flush()
                until(b'ferrix> ')
                result = log.partition(b'\n')[2]
                assert b'erro:' not in result and expected.encode() in result, (cmd, result)
                commands.add(cmd.split()[0])
            print(f'EFI {args.bits}: {len(commands)} comandos distintos, mem e lshw OK')
        finally:
            vm.terminate()
