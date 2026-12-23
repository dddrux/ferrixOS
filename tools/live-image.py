"""Atualiza o boot de uma imagem QEMU do Ferrix sem recriar a partição do usuário."""
import fcntl
from pathlib import Path
import os
import subprocess
import sys
import tempfile

out = Path(sys.argv[1])
live = out / 'ferrix-live.img'
boot = (out / 'ferrix.img').read_bytes()
offset = 8192 * 512
if len(boot) != offset or boot[510:512] != b'\x55\xaa' or boot[466] != 12:
    sys.exit('Imagem de boot inválida')
if live.is_symlink() or (live.exists() and not live.is_file()):
    sys.exit('Destino deve ser um arquivo regular')
with tempfile.TemporaryDirectory(dir=out) as folder, (out / '.live.lock').open('a') as lock:
    fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
    image = Path(folder) / 'live.img'
    old = None
    if live.exists():
        old = live.open('r+b')
        fcntl.lockf(old, fcntl.LOCK_EX | fcntl.LOCK_NB)
        old.seek(offset)
        sector = old.read(512)
        if sector[71:82] != b'FERRIX     ' or sector[82:87] != b'FAT32' or sector[510:] != b'\x55\xaa':
            sys.exit('FAT32 não reconhecida. A imagem original foi preservada.')
        # O lock POSIX da imagem continua no processo pai durante a cópia.
        subprocess.run([str((out / 'sparse-copy').resolve()), str(live), str(image)], check=True)
    with image.open('r+b' if old else 'wb') as dest:
        dest.write(boot)
        if not old:
            dest.truncate(512 << 20)
    subprocess.run([sys.executable, 'tools/pendrive-fat32.py', str(image), '--extras', 'extras', *sys.argv[2:]], check=True)
    with image.open("rb") as complete:
        os.fsync(complete.fileno())
    image.replace(live)
    if old:
        old.close()
