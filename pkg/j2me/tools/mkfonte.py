#!/usr/bin/env python3
"""Gera src/fonte.rs: bitmap 1 bpp (ASCII 32..126) de 3 tamanhos a partir de DejaVu Sans Mono (licenca Bitstream Vera/DejaVu, livre).
Uso: python3 pkg/j2me/tools/mkfonte.py > pkg/j2me/src/fonte.rs"""
from PIL import Image, ImageDraw, ImageFont
P='/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf'
out=['//! Gerado por tools/mkfonte.py (DejaVu Sans Mono, licenca livre). Cada fonte: (largura da celula, altura, linha de base, linhas de 16 bits; bit 15 = pixel mais a esquerda).','']
nomes=[('PEQUENA',9),('MEDIA',11),('GRANDE',15)]
for nome,px in nomes:
    f=ImageFont.truetype(P,px); asc,desc=f.getmetrics(); cw=round(f.getlength('M')); ch=asc+desc
    rows=[]
    for c in range(32,127):
        im=Image.new('1',(cw,ch),0); d=ImageDraw.Draw(im); d.fontmode='1'; d.text((0,0),chr(c),font=f,fill=1)
        for y in range(ch):
            v=0
            for x in range(cw): v|=(1 if im.getpixel((x,y)) else 0)<<(15-x)
            rows.append(v)
    out.append(f'pub const {nome}: Fonte = Fonte {{ w: {cw}, h: {ch}, base: {asc}, dados: &[')
    for i in range(0,len(rows),12): out.append('    '+', '.join(f'0x{v:04x}' for v in rows[i:i+12])+',')
    out.append(']};')
out.insert(1,'pub struct Fonte { pub w: i32, pub h: i32, pub base: i32, pub dados: &\'static [u16] }\nimpl Fonte { pub fn glifo(&self, c: u32) -> &[u16] { let i = if (32..127).contains(&c) { c - 32 } else { (b\'?\' - 32) as u32 } as usize; &self.dados[i * self.h as usize..(i + 1) * self.h as usize] } }')
print('\n'.join(out))
