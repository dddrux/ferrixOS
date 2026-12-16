#!/usr/bin/env python3
# Gera userland/wall.jpg (foto HD embutida no rx). Uso: python3 tools/mkwall.py foto.png [qualidade]
import sys
from PIL import Image, ImageOps
im = ImageOps.fit(Image.open(sys.argv[1]).convert("RGB"), (1280, 720), Image.LANCZOS)
im.save("userland/wall.jpg", "JPEG", quality=int(sys.argv[2]) if len(sys.argv) > 2 else 80, optimize=True, subsampling=2)
