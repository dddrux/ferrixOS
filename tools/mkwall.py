#!/usr/bin/env python3
# Gera o fundo unico (lago): userland/wall.jpg (1280x720, embutida no rx) e userland/lago.565 (320x180 RGB565, vai no pacote
# de dados da imagem e e usada pelo login do kernel). Uso: python3 tools/mkwall.py [foto.png|jpg] [qualidade]
# Sem argumento, refaz o lago.565 a partir do userland/wall.jpg atual.
import sys
from PIL import Image, ImageOps
if len(sys.argv) > 1:
    im = ImageOps.fit(Image.open(sys.argv[1]).convert("RGB"), (1280, 720), Image.LANCZOS)
    im.save("userland/wall.jpg", "JPEG", quality=int(sys.argv[2]) if len(sys.argv) > 2 else 80, optimize=True, subsampling=2)
im = Image.open("userland/wall.jpg").convert("RGB")
sm = ImageOps.fit(im, (320, 180), Image.LANCZOS)
open("userland/lago.565", "wb").write(b"".join(((r >> 3) << 11 | (g >> 2) << 5 | (b >> 3)).to_bytes(2, "little") for r, g, b in sm.getdata()))
print("userland/lago.565:", 320 * 180 * 2, "bytes")
