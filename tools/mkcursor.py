#!/usr/bin/env python3
"""Gera userland/cursor.dat (seta padrao do tema capitaine-cursors): [w,h,hx,hy] + RGBA w*h.
Uso: python3 tools/mkcursor.py /caminho/capitaine-cursors [dark|light]  (precisa de cairosvg e Pillow)"""
import sys, io, os, cairosvg
from PIL import Image
src = sys.argv[1]; var = sys.argv[2] if len(sys.argv) > 2 else "dark"
png = cairosvg.svg2png(url=f"{src}/src/svg/{var}/default.svg", output_width=24, output_height=24)
im = Image.open(io.BytesIO(png)).convert("RGBA")
hx, hy = [int(v) for v in open(f"{src}/src/config/static/default.spec").read().split()[:2]]  # ponto ativo no PNG de 24 px
x0, y0, x1, y1 = im.getbbox(); im = im.crop((x0, y0, x1, y1))
out = os.path.join(os.path.dirname(__file__), "..", "userland", "cursor.dat")
open(out, "wb").write(bytes([im.width, im.height, hx - x0, hy - y0]) + im.tobytes()); print(out, im.size, (hx - x0, hy - y0))
