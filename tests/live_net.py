"""Após make live-image, teste a FAT32 e dois clientes DHCP sem alterar o disco."""
from pathlib import Path
import struct
import os
import subprocess
import tempfile
import time

image = Path(os.environ.get('FERRIX_IMG', Path(__file__).resolve().parents[1] / 'out/ferrix-live.img'))
second = os.environ.get('FERRIX_SECOND', 'e1000')
assert second in ('e1000', 'rtl8139')
with image.open('rb') as disk:
    mbr = disk.read(512)
    assert mbr[510:] == b'\x55\xaa' and int.from_bytes(mbr[438:440], 'little') > 0
    assert mbr[494:510] == bytes(16), 'partição fantasma na quarta entrada'
    assert mbr[462] == 128 and mbr[466] == 12
    start, size = struct.unpack_from('<II', mbr, 470)
    assert (start + size) * 512 == image.stat().st_size
    disk.seek(start * 512)
    assert disk.read(512)[71:82] == b'FERRIX     '


def ack(path, address):
    if not path.exists():
        return False
    with path.open('rb') as f:
        header = f.read(24)
        order = '<' if header[:4] == bytes.fromhex('d4c3b2a1') else '>'
        while len(record := f.read(16)) == 16:
            frame = f.read(struct.unpack_from(order + 'I', record, 8)[0])
            if frame[12:14] != b'\x08\x00' or len(frame) < 285:
                continue
            udp = 14 + (frame[14] & 15) * 4
            if frame[23] != 17 or frame[udp:udp+4] != b'\x00C\x00D':
                continue
            bootp = frame[udp+8:]
            if bootp[16:20] == address and b'\x35\x01\x05' in bootp[240:]:
                return True
    return False


with tempfile.TemporaryDirectory() as folder:
    root = Path(folder)
    cmd = ['qemu-system-i386', '-drive', f'file={image},format=raw,snapshot=on',
           '-m', '128', '-display', 'none', '-serial', f'file:{root}/boot']
    for i, model in [(2, "e1000"), (3, second)]:
        cmd += ['-netdev', f'user,id=n{i},net=10.0.{i}.0/24', '-device', f'{model},netdev=n{i}',
                '-object', f'filter-dump,id=f{i},netdev=n{i},file={root}/{i}.pcap']
    with subprocess.Popen(cmd) as vm:
        try:
            for _ in range(240):
                if vm.poll() is not None:
                    raise RuntimeError('QEMU saiu antes de obter DHCP')
                if all(ack(root / f'{i}.pcap', bytes([10, 0, i, 15])) for i in (2, 3)):
                    break
                time.sleep(.25)
            else:
                raise RuntimeError('sem ACK nas duas interfaces em 60 s')
        finally:
            vm.terminate()
    log = (root / 'boot').read_text(errors='replace')
    assert 'particao unica FAT32' in log and log.count('Loaded misc module e1000.') + log.count('Loaded misc module rtl8139.') == 2
    print('OK: MBR, FAT32 e DHCP em e1000 e', second)
