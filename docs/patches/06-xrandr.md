# 06 — Modos de vídeo e xrandr
**Data:** 2026-12-16 · **Zip:** patch-06.zip (sobre o patch-05) · **Plano:** P06 (removido de PLANO.md)

## Problema
Sem como listar/trocar modo pelo terminal.
## Solução — como funciona
- Kernel: ioctl `FBIO_EDID` 0x46F3 (VBE 4F15), modo 1024x600 na lista (só aparece se a BIOS oferecer).
- `pkg/libferrix`: syscalls, ioctls de vídeo, parse de argumentos, EDID e escolha de modo.
- `pkg/xrandr`: `--query`, `--output LVDS-1`, `--mode`, `--auto`, `--rate 60`, `--rotate normal`. `*` atual, `+` nativo.
- rx: o terminal executa o xrandr (saída em /tmp/cmd.out); ao notar modo novo, remapeia e pede confirmação (15 s). Configurações > Tela usa os mesmos ioctls.
## Arquivos
pkg/libferrix, pkg/xrandr, Cargo.toml, Makefile, install.sh, kernel/src/{fb,fd}.rs, pkg/terminal/src/comandos.c, pkg/openbox/src/{wallpaper,entrada}.c
## Como testar
`make userland && make xrandr && make run`; no terminal: `xrandr`, `xrandr --mode 1024x600`, `xrandr --auto`.
## Testado de fato
Testes da libferrix; xrandr compilado para i686-linux (não para o alvo ferrix, falta rust-src); rx.c compila; kernel passa `cargo check`. Nada em QEMU/hardware.
## Riscos e limites
Taxa e rotação não mudam (limite do VBE). O nome LVDS-1 é fixo. EDID depende da BIOS.
## Como reverter
Restaurar os arquivos do patch-05 e apagar pkg/libferrix e pkg/xrandr.
