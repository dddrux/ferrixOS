#!/usr/bin/env python3
"""Tema Oxygen (https://github.com/KDE/oxygen-icons, LGPL-3.0) -> userland/oxygen.dat + userland/dm_icons.dat (+ pkg/libferrix/src/oxygen_ids.rs).
Uso: python3 tools/mkoxygen.py <pasta do oxygen-icons> [--previa arq.png]     (precisa de: pip install pillow)
Substitui o antigo tools/mkicons.py (tema BeOS). Para trocar/adicionar icone: edite ICONS abaixo e rode de novo.

oxygen.dat (lido por pkg/libferrix/src/icones.rs):
  "OXY1" | n:u16 LE | n x { id:u8, lado:u8, ncor:u16 LE (0 = 256), desl:u32 LE }   (desl = deslocamento do blob desde o inicio do arquivo)
  blob = paleta (ncor x u32 LE ARGB, indice 0 = transparente) + lado*lado indices u8.
dm_icons.dat (tela de login, compilada no kernel; layout fixo lido por pkg/lightdm/src/dm.rs):
  avatar 32px (paleta 64) + usuario, senha e entrar 16px (paleta 32)."""
import sys, os, struct
from PIL import Image
# (ID em Rust, nome Oxygen, tamanhos)
ICONS = [
 ("TERMINAL", "utilities-terminal", (48, 32)), ("PASTA", "folder", (48, 32, 16)), ("NOTAS", "accessories-text-editor", (48, 32)),
 ("CALC", "accessories-calculator", (48, 32)), ("AJUSTES", "preferences-system", (48, 32)), ("APP", "application-x-executable", (48, 32)),
 ("FOTOS", "image-x-generic", (48, 32)), ("LIXEIRA", "user-trash", (48, 32)), ("LIXEIRA_CHEIA", "user-trash-full", (48, 32)),
 ("WIFI_ON", "network-wireless", (22,)), ("WIFI_BUSCA", "network-connect", (22,)), ("WIFI_OFF", "network-disconnect", (22,)),
 ("VOL_ALTO", "audio-volume-high", (22,)), ("VOL_MEDIO", "audio-volume-medium", (22,)), ("VOL_BAIXO", "audio-volume-low", (22,)), ("VOL_MUDO", "audio-volume-muted", (22,)),
 ("INICIAR", "@iniciar-ferrix.png", (32,)),
 ("ARQUIVO", "application-x-zerosize", (48, 32, 16)), ("SUBIR", "go-up", (16,)),
 ("GBA", "@gba.png", (128, 48, 32)),
 ("ABRIR", "@oxy/document-open.png", (22,)), ("ANTERIOR", "@oxy/go-previous.png", (22,)), ("PROXIMA", "@oxy/go-next.png", (22,)),
 ("ZOOM_MAIS", "@oxy/zoom-in.png", (22,)), ("ZOOM_MENOS", "@oxy/zoom-out.png", (22,)), ("AJUSTAR", "@oxy/zoom-fit-best.png", (22,)), ("J2ME", "@j2me.png", (128, 48, 32)),  # barra do Fotos (Oxygen 22 px, tools/oxy)
]
DM = [("user-identity", 32, 64), ("user-identity", 16, 32), ("dialog-password", 16, 32), ("go-next", 16, 32)]
DIRS = ("apps", "places", "categories", "devices", "mimetypes", "actions", "status", "emblems")
def load(root, name, px):
    if name.startswith("@"):  # icone proprio do Ferrix (tools/<arq>), reduzido para px
        return Image.open(os.path.join(os.path.dirname(os.path.abspath(__file__)), name[1:])).convert("RGBA").resize((px, px), Image.LANCZOS)
    for d in DIRS:
        p = f"{root}/{px}x{px}/{d}/{name}.png"
        if os.path.exists(p): return Image.open(p).convert("RGBA")
    sys.exit(f"icone nao achado no Oxygen: {name} ({px}px)")
def pack(im, ncol):
    """paleta ARGB (indice 0 = transparente) + indices. Quantiza com alfa se passar de ncol cores."""
    px = list(im.get_flattened_data()); cols = set(px)
    if len(cols) > ncol - 1:
        q = im.quantize(colors=ncol - 1, method=Image.Quantize.FASTOCTREE, dither=Image.Dither.NONE).convert("RGBA")
        px = list(q.get_flattened_data())
    px = [(0, 0, 0, 0) if p[3] < 8 else p for p in px]
    cols = sorted(set(px) - {(0, 0, 0, 0)}); idx = {(0, 0, 0, 0): 0}; idx.update({c: i + 1 for i, c in enumerate(cols)})
    assert len(idx) <= ncol, (len(idx), ncol)
    pal = [0] + [(c[3] << 24) | (c[0] << 16) | (c[1] << 8) | c[2] for c in cols]; pal += [0] * (ncol - len(pal))
    return struct.pack(f"<{ncol}I", *pal) + bytes(idx[p] for p in px), pal, [idx[p] for p in px]
def main():
    a = [x for x in sys.argv[1:] if not x.startswith("--")]; root = a[0]
    previa = sys.argv[sys.argv.index("--previa") + 1] if "--previa" in sys.argv else None
    base = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
    ents, blobs, rs, view = [], [], ["// gerado por tools/mkoxygen.py. Nao edite.", "// id de cada icone em userland/oxygen.dat (ver icones.rs)"], []
    for n, (ident, name, sizes) in enumerate(ICONS):
        rs.append(f"pub const {ident}: u8 = {n};")
        for s in sizes:
            blob, pal, ix = pack(load(root, name, s), 256); blobs.append(blob); ents.append((n, s, 0)); view.append((ident, s, pal, ix))
    head = 6 + 8 * len(ents); out = bytearray(b"OXY1" + struct.pack("<H", len(ents))); off = head
    for (i, s, nc), b in zip(ents, blobs): out += struct.pack("<BBHI", i, s, nc, off); off += len(b)
    for b in blobs: out += b
    open(f"{base}/userland/oxygen.dat", "wb").write(out)
    open(f"{base}/pkg/libferrix/src/oxygen_ids.rs", "w").write("\n".join(rs) + f"\npub const N_ICONES: u8 = {len(ICONS)};\n")
    dm = b"".join(pack(load(root, n, s), c)[0] for n, s, c in DM); open(f"{base}/userland/dm_icons.dat", "wb").write(dm)
    print(len(ICONS), "icones,", len(ents), "imagens,", len(out), "bytes (oxygen.dat);", len(dm), "bytes (dm_icons.dat)")
    if previa:  # folha de contato sobre fundo escuro, ampliada 2x
        W, bg = 1000, (28, 37, 48); sheet = Image.new("RGB", (W, 700), bg); x = y = 4; lh = 0
        for ident, s, pal, ix in view:
            im = Image.new("RGBA", (s, s)); im.putdata([((p >> 16) & 255, (p >> 8) & 255, p & 255, p >> 24) for p in (pal[i] for i in ix)])
            im = im.resize((s * 2, s * 2), Image.NEAREST)
            if x + s * 2 > W: x = 4; y += lh + 4; lh = 0
            sheet.paste(im, (x, y), im); x += s * 2 + 4; lh = max(lh, s * 2)
        sheet.crop((0, 0, W, y + lh + 4)).save(previa)
if __name__ == "__main__": main()
