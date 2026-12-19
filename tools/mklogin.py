#!/usr/bin/env python3
"""Gera userland/login.dat: mascaras alfa suavizadas (supersampling 4x) da tela de login.
Blocos em ordem, cada um [w,h] + w*h bytes alfa: 0 anel 96, 1 miolo 96, 2 silhueta 96, 3 disco 32, 4 aro 32, 5 seta 32, 6 botao power 40x26, 7 glifo power 40x26, 8 sombra 112, 9 brilho 96, 10 "Ferrix", 11..20 digitos 0-9, 21 ":" (fonte Inter, OFL)."""
import os
from PIL import Image, ImageDraw, ImageFont, ImageFilter
S = 4
def mk(w, h, f):
    im = Image.new("L", (w * S, h * S), 0); d = ImageDraw.Draw(im); f(d, w * S, h * S)
    return im.resize((w, h), Image.LANCZOS)
def rr(d, b, r, fill): d.rounded_rectangle(b, radius=r, fill=fill)
def ring(d, W, H):
    rr(d, (2*S, 2*S, W-2*S-1, H-2*S-1), 20*S, 255); rr(d, (5*S, 5*S, W-5*S-1, H-5*S-1), 17*S, 0)
def miolo(d, W, H):
    rr(d, (5*S, 5*S, W-5*S-1, H-5*S-1), 17*S, 255)
def pessoa(w, h):
    big = Image.new("L", (w*S, h*S), 0); d = ImageDraw.Draw(big)
    d.ellipse((34*S, 18*S, 62*S, 46*S), fill=255)            # cabeca
    d.ellipse((20*S, 50*S, 76*S, 110*S), fill=255)           # ombros
    clip = Image.new("L", (w*S, h*S), 0); rr(ImageDraw.Draw(clip), (5*S, 5*S, w*S-5*S-1, h*S-5*S-1), 17*S, 255)
    m = Image.new("L", (w*S, h*S), 0); m.paste(big, (0, 0), clip)
    return m.resize((w, h), Image.LANCZOS)
def disco(d, W, H): d.ellipse((1*S, 1*S, W-1*S-1, H-1*S-1), fill=255)
def aro(d, W, H): d.ellipse((1*S, 1*S, W-1*S-1, H-1*S-1), fill=255); d.ellipse((3*S, 3*S, W-3*S-1, H-3*S-1), fill=0)
def seta(d, W, H):
    d.line((9*S, 16*S, 21*S, 16*S), fill=255, width=3*S); d.polygon([(17*S, 9*S), (24*S, 16*S), (17*S, 23*S), (20*S, 23*S), (27*S, 16*S), (20*S, 9*S)][:3] + [(17*S, 23*S)], fill=255)
def pbtn(d, W, H): rr(d, (1*S, 1*S, W-1*S-1, H-1*S-1), 5*S, 255)
def pglifo(d, W, H):
    cx, cy = W // 2, H // 2 + 1*S
    d.arc((cx-6*S, cy-6*S, cx+6*S, cy+6*S), 310, 590, fill=255, width=2*S)
    d.line((cx, cy-9*S, cx, cy-1*S), fill=255, width=2*S)
FD = "/usr/share/fonts/opentype/inter/"
def sombra():
    m = Image.new("L", (112, 112), 0); rr(ImageDraw.Draw(m), (8, 12, 103, 107), 20, 150)
    m = m.filter(ImageFilter.GaussianBlur(5)); cut = Image.new('L', (112, 112), 0); rr(ImageDraw.Draw(cut), (10, 14, 101, 105), 19, 255)  # sem sombra por dentro do vidro
    m.paste(0, (0, 0), cut); return m
def brilho():
    g = Image.new("L", (96, 96), 0); px = g.load()
    for y in range(96):
        for x in range(96): px[x, y] = max(0, int(110 * (1 - y / 46) * (1 - x / 150)))
    mk_ = mk(96, 96, miolo); return Image.composite(g, Image.new("L", (96, 96), 0), mk_)
def texto(t, fonte, tam, h=None):
    f = ImageFont.truetype(FD + fonte, tam); l, tp, r, b = f.getbbox(t); w = r - l + 2
    im = Image.new("L", (w, h or (b - tp + 2)), 0); ImageDraw.Draw(im).text((1 - l, 1 - tp if h is None else 0), t, font=f, fill=255); return im
def glifo(c):
    f = ImageFont.truetype(FD + "Inter-Light.otf", 58); w = int(f.getlength(c)) + 2; h = 50
    im = Image.new("L", (w, h), 0); ImageDraw.Draw(im).text((1, 0 - f.getbbox("0")[1] + 4), c, font=f, fill=255); return im
blocos = [mk(96, 96, ring), mk(96, 96, miolo), pessoa(96, 96), mk(32, 32, disco), mk(32, 32, aro), mk(32, 32, seta), mk(40, 26, pbtn), mk(40, 26, pglifo), sombra(), brilho(), texto('Ferrix', 'Inter-Medium.otf', 30)] + [glifo(c) for c in '0123456789:']
out = b"".join(bytes([b.width, b.height]) + b.tobytes() for b in blocos)
p = os.path.join(os.path.dirname(__file__), "..", "userland", "login.dat"); open(p, "wb").write(out); print(p, len(out))
import subprocess, sys; subprocess.check_call([sys.executable, os.path.join(os.path.dirname(os.path.abspath(__file__)), "zlogin.py")])  # login.z = o que o kernel embute
