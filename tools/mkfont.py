#!/usr/bin/env python3
# Rasteriza fontes TTF/OTF livres em atlas de subpixel LCD (estilo ClearType) para o rx. Precisa: pip install freetype-py
# Uso: python3 tools/mkfont.py UI.ttf TAM_UI MONO.ttf TAM_MONO     (sem argumentos: usa os padroes abaixo)
#  userland/fonte-ui.bin   : 95 bytes de avanco (largura de cada glifo) + para cada glifo avanco*16*3 bytes (linha a linha, por pixel: cobertura R,G,B)
#  userland/fonte-mono.bin : 95 glifos de 8x16 pixels x 3 bytes (R,G,B) (terminal e grades de caracteres)
# Cada canal e a cobertura do subpixel correspondente (ordem RGB). O rx mistura canal a canal (gal em userland/rx.c); `lcd=0` no rx usa a media dos 3 (cinza).
# Hinting: so vertical (FT_LOAD_TARGET_LIGHT), horizontal fica por conta do subpixel. Filtro: FreeType "Harmony" (sem patente, franjas de cor suaves).
# Padrao UI: Source Serif 4 Caption 13 px (tools/fontes/, licenca OFL ao lado). Para trocar, passe outro .ttf/.otf.
import sys, os
import freetype as ft
UI = ("tools/fontes/SourceSerif4Caption-Regular.otf", 13)
MONO = ("/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf", 13)
a = sys.argv[1:]
ui = (a[0], int(a[1])) if len(a) >= 2 else UI
mono = (a[2], int(a[3])) if len(a) >= 4 else MONO
BASE = 12      # linha da linha de base dentro da celula de 16 (descendentes cabem em 13..15)
GAMMA = 0.8    # leve reforco para fundo escuro (mesmo valor do atlas cinza antigo)
LUT = [min(255, int(255 * (p / 255) ** GAMMA)) for p in range(256)]
def face(p, px):
    f = ft.Face(p); f.set_pixel_sizes(0, px); return f
def advance(f, c):
    f.load_char(c, ft.FT_LOAD_TARGET_LIGHT | ft.FT_LOAD_NO_BITMAP)
    return max(1, round(f.glyph.advance.x / 64))
def glyph(f, c, w):
    out = bytearray(w * 16 * 3)
    f.load_char(c, ft.FT_LOAD_TARGET_LIGHT | ft.FT_LOAD_NO_BITMAP)
    f.glyph.render(ft.FT_RENDER_MODE_LCD)
    bm, L, T = f.glyph.bitmap, f.glyph.bitmap_left, f.glyph.bitmap_top
    if bm.width == 0 or bm.rows == 0: return bytes(out)
    px = bm.width // 3
    for r in range(bm.rows):
        y = BASE - T + r
        if not 0 <= y < 16: continue
        for i in range(px):
            x = L + i
            if not 0 <= x < w: continue     # fora da celula: cortado (a celula e o avanco; o filtro invade no maximo 1 px)
            o = (y * w + x) * 3
            for k in range(3): out[o + k] = LUT[bm.buffer[r * bm.pitch + i * 3 + k]]
    return bytes(out)
f = face(*ui)
adv = [advance(f, chr(c)) for c in range(32, 127)]
adv[0] = max(adv[0], 4)
open("userland/fonte-ui.bin", "wb").write(bytes(adv) + b"".join(glyph(f, chr(c), adv[c - 32]) for c in range(32, 127)))
m = face(*mono)
open("userland/fonte-mono.bin", "wb").write(b"".join(glyph(m, chr(c), 8) for c in range(32, 127)))
print("ui:", os.path.getsize("userland/fonte-ui.bin"), "bytes, mono:", os.path.getsize("userland/fonte-mono.bin"), "bytes")
