#!/usr/bin/env python3
"""PNG (tema BeOS R5) -> userland/icons.bin + icons32.bin + icons.h.
Uso: python3 tools/mkicons.py <pasta do tema, ex.: BeOS-r5-Icons-main> [--16 so as de 16px]  (precisa de: pip install pillow)
icons.bin  : 16px, por icone paleta de 32 cores ARGB (u32 LE) + 16*16 indices (384 bytes cada).
icons32.bin: 32px (icones da area de trabalho), paleta de 64 cores + 32*32 indices (1280 bytes cada)."""
import sys, os, glob, struct
from PIL import Image
ICONS = [  # (ID, nome-do-png-no-tema)
 ("TERM","utilities-terminal"),("FILES","folder"),("NOTES","accessories-text-editor"),("CALC","accessories-calculator"),
 ("CLOCK","x-office-calendar"),("KBD","input-keyboard"),("ABOUT","help-about"),("EXIT","system-log-out"),
 ("POWER","system-shutdown"),("FILE","text-x-generic"),("HOME","user-home"),("DESK","user-desktop"),
 ("UP","go-up"),("BACK","go-previous"),("NEWDIR","folder-new"),("DEL","edit-delete"),
 ("ACC","applications-accessories"),("SYS","applications-system"),("UTIL","applications-utilities"),
 ("EXE","application-x-executable"),("TASKS","preferences-system-windows"),("STOP","process-stop"),("SAVE","document-save"),("OPEN","document-open"),
 ("NET","network-wireless"),("NETOFF","network-offline"),("NETBUSY","network-transmit-receive"),
 ("INST","system-software-install"),("GAME","input-gaming"),
 ("DISK","drive-harddisk"),("NEXT","go-next"),("REBOOT","system-reboot"),("SCREEN","video-display"),("TRASH","user-trash"),
 ("VOLH","audio-volume-high"),("VOLM","audio-volume-medium"),("VOLL","audio-volume-low"),("VOLX","audio-volume-muted"),("DOWN","go-down"),
]
BIG = [("HOME","user-home"),("TERM","utilities-terminal"),("NOTES","accessories-text-editor"),
 ("INST","system-software-install"),("TRASH","user-trash")]  # area de trabalho, 32px (usar sempre IC32_*, nunca IC_*)
root = sys.argv[1]
out = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "userland")
# BeOS R5 nao tem todos os nomes do Adwaita: usa substitutos; sem o tamanho pedido, reduz de um maior
ALIAS = {"applications-accessories": "accessories-character-map", "applications-system": "preferences-system",
 "preferences-system-windows": "utilities-system-monitor", "network-wireless": "network-wireless-encrypted",
 "avatar-default": "system-users"}
def load(name, px):
    for n in (name, ALIAS.get(name)):
        if not n: continue
        for sz in (px, 22, 32, 48, 64, 128, 256):
            if sz < px: continue
            hits = glob.glob(f"{root}/{sz}x{sz}/*/{n}.png")
            if hits:
                im = Image.open(hits[0]).convert("RGBA")
                return im if im.size == (px, px) else im.resize((px, px), Image.LANCZOS)
    sys.exit(f"icone nao achado: {name} ({px}px)")
def pack(im, ncol):
    cols = sorted(set(im.getdata()))
    if len(cols) > ncol:
        im = im.quantize(colors=ncol - 1, method=Image.FASTOCTREE, dither=Image.Dither.NONE).convert("RGBA")
        cols = sorted(set(im.getdata()))
    cols = sorted(cols, key=lambda c: c[3])  # transparentes primeiro (indice 0)
    idx = {c: i for i, c in enumerate(cols)}
    pal = [(c[3] << 24) | (c[0] << 16) | (c[1] << 8) | c[2] for c in cols] + [0] * (ncol - len(cols))
    return struct.pack(f"<{ncol}I", *pal) + bytes(idx[c] for c in im.getdata())
blob = b"".join(pack(load(n, 16), 32) for _, n in ICONS)
big = b"".join(pack(load(n, 32), 64) for _, n in BIG)
hdr = ["// gerado por tools/mkicons.py (tema BeOS R5). Nao edite.", "#define ICON_PX 16"]
hdr += [f"#define IC_{i} {n}" for n, (i, _) in enumerate(ICONS)] + [f"#define IC_N {len(ICONS)}"]
hdr += [f"#define IC32_{i} {n}" for n, (i, _) in enumerate(BIG)]
open(f"{out}/icons.bin", "wb").write(blob); open(f"{out}/icons32.bin", "wb").write(big)
open(f"{out}/icons.h", "w").write("\n".join(hdr) + "\n")
# tela de login (dm.rs, no kernel): so o necessario, o kernel tem limite de tamanho
open(f"{out}/dm_icons.bin", "wb").write(pack(load("avatar-default", 32), 64)
    + b"".join(pack(load(n, 16), 32) for n in ("avatar-default", "dialog-password", "go-next")))
print(len(ICONS), "icones 16px,", len(blob), "bytes;", len(BIG), "icones 32px,", len(big), "bytes")
