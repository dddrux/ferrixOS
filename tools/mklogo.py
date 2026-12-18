#!/usr/bin/env python3
# Gera userland/logo.bin: nome "Ferrix" do logo (ferrixos_logo_azul.svg, sem o hexagono F nem o "OS") como alfa 8 bits.
# Formato: w u16 LE, h u16 LE, w*h bytes de alfa. Cor (#1D6FEB) e aplicada pelo rx (config.c: logo_draw).
# Uso: python3 tools/mklogo.py [fonte.ttf]   (padrao: Liberation Sans Bold, equivalente metrico da Helvetica do SVG)
import sys
from PIL import Image, ImageDraw, ImageFont
F = sys.argv[1] if len(sys.argv) > 1 else "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf"
S, SZ = 4, 56
ft = ImageFont.truetype(F, SZ * S)
im = Image.new("L", (SZ * S * 5, SZ * S * 2), 0); d = ImageDraw.Draw(im); x = 0
for ch in "Ferrix":
    d.text((x + 10, SZ * S), ch, fill=255, font=ft, anchor="ls"); x += ft.getlength(ch) - SZ / 52 * S   # letter-spacing -1 do SVG
im = im.crop(im.getbbox()); w, h = round(im.width / S), round(im.height / S)
o = Image.new("L", (w + 2, h + 2), 0); o.paste(im.resize((w, h), Image.LANCZOS), (1, 1))
px = bytes(min(255, int(255 * (p / 255) ** 0.8)) for p in o.tobytes())
open("userland/logo.bin", "wb").write(o.width.to_bytes(2, "little") + o.height.to_bytes(2, "little") + px)
print("logo:", o.width, "x", o.height, len(px) + 4, "bytes")
