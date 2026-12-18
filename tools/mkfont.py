#!/usr/bin/env python3
# Rasteriza fontes TTF/OTF livres em atlas de alfa 8 bits (ASCII 32..126, celula de 16 linhas) para o rx.
# Uso: python3 tools/mkfont.py UI.ttf TAM_UI MONO.ttf TAM_MONO     (sem argumentos: usa os padroes abaixo)
#  userland/fonte-ui.bin   : 95 bytes de avanco (largura de cada glifo) + para cada glifo avanco*16 bytes de alfa (linha a linha)
#  userland/fonte-mono.bin : 95 glifos de 8x16 bytes de alfa (terminal e grades de caracteres)
# Padrao UI: Source Serif 4 Caption 13 px (tools/fontes/, licenca OFL ao lado). Para trocar, passe outro .ttf/.otf.
import sys, os
from PIL import Image, ImageDraw, ImageFont
UI = ("tools/fontes/SourceSerif4Caption-Regular.otf", 13)   # Source Serif 4 Caption (OFL), desenhada p/ corpo pequeno
MONO = ("/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf", 13)
a = sys.argv[1:]
ui = (a[0], int(a[1])) if len(a) >= 2 else UI
mono = (a[2], int(a[3])) if len(a) >= 4 else MONO
BASE = 12     # linha da linha de base dentro da celula de 16 (descendentes cabem em 13..15)
def glyph(font, ch, w):
    im = Image.new("L", (w, 16), 0)
    ImageDraw.Draw(im).text((0, BASE), ch, fill=255, font=font, anchor="ls")
    return bytes(min(255, int(255 * (p / 255) ** 0.8)) for p in im.getdata())   # leve reforco para fundo escuro
f = ImageFont.truetype(ui[0], ui[1])
adv = [max(1, round(f.getlength(chr(c)))) for c in range(32, 127)]
adv[0] = max(adv[0], 4)
open("userland/fonte-ui.bin", "wb").write(bytes(adv) + b"".join(glyph(f, chr(c), adv[c - 32]) for c in range(32, 127)))
m = ImageFont.truetype(mono[0], mono[1])
open("userland/fonte-mono.bin", "wb").write(b"".join(glyph(m, chr(c), 8) for c in range(32, 127)))
print("ui:", os.path.getsize("userland/fonte-ui.bin"), "bytes, mono:", os.path.getsize("userland/fonte-mono.bin"), "bytes")
