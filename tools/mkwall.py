#!/usr/bin/env python3
# Gera o fundo unico (lago): userland/wall.jpg (1280x720, embutida no rx; o login do kernel usa essa mesma copia).
# Uso: python3 tools/mkwall.py [foto.png|jpg] [qualidade]
# Sem argumento, so confere o userland/wall.jpg atual.
import sys
from PIL import Image, ImageOps
if len(sys.argv) > 1:
    im = ImageOps.fit(Image.open(sys.argv[1]).convert("RGB"), (1280, 720), Image.LANCZOS)
    im.save("userland/wall.jpg", "JPEG", quality=int(sys.argv[2]) if len(sys.argv) > 2 else 80, optimize=True, subsampling=2)
im = Image.open("userland/wall.jpg").convert("RGB")
print("userland/wall.jpg:", im.size)
