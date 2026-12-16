# 14 — F3D-3: integração (parcial)
**Data:** 2026-12-16 · **Plano:** P14 (parte feita; o que falta continua em PLANO.md)

## Problema
O F3D (P12/P13) só existia dentro do kcore: nenhum programa de userland podia usá-lo.
## Solução — como funciona
- `kcore::f3d::r2`: `Opts::load` (desenha por cima do destino), `Frame` (`add`/`finish`, usado por `render` e por quem já tem vértices em espaço de recorte), `render_tris`, `Texture::update` (troca texels e refaz mipmaps sem alocar; textura de vídeo), `Vertex` agora `#[repr(C)]`.
- `pkg/f3d` (Rust, staticlib, i686-ferrix): `libf3d.a` com API em C (`include/f3d.h`): texturas, `f3d_render` (cena por objetos), `f3d_begin/f3d_tri/f3d_end` (triângulos avulsos), matrizes e sin/cos. Heap do kcore sobre `brk` (12 MiB, pedidos na 1ª chamada).
- `pkg/f3d/f3ddemo.c`: `f3ddemo [-w] [-2] [-s N] cubo|corredor|gba ROM`. Sem `-w`: tela cheia em `/dev/fb0` (até 800x480), Esc sai e imprime fps. `-w`: janela do rx (240x160 em `/tmp/gba.fb`, mesmo protocolo do `gba`). `gba`: roda o emulador com `-w` e usa cada quadro como textura de uma tela 3D (teclas repassadas).
- rx: menu Iniciar > Demos 3D > Cubo / Corredor (janela). `make f3d` gera `out/f3ddemo`; `make run` e `install.sh` já o colocam no HOME.
## Arquivos
kcore/src/f3d/r2.rs · pkg/f3d/{Cargo.toml,src/lib.rs,include/f3d.h,f3ddemo.c} · Cargo.toml · Makefile · install.sh · pkg/openbox/src/{janelas,entrada,gerente}.c
## Como testar
- PC: `cargo test -q -p kcore` (96 + 1 teste novo).
- `make f3d` e `make run`; no console (Ctrl+Alt+F2): `f3ddemo -s 10 cubo`, `f3ddemo -s 10 corredor`; no rx: Demos 3D.
## Resultado
QEMU TCG, 800x480: cubo 13,5 fps, corredor 3,8 fps (só valida o funcionamento). **Aceite (>= 30 fps no 2133) NAO medido.**
## Pendente
- Backend do `pkg/tinygl` sobre o F3D (a API `f3d_begin/f3d_tri/f3d_end` já existe; falta o gancho em `gl_draw_triangle_fill` e a conversão de vértices/texturas).
- Módulo do kernel / `/dev/f3d`; modo jogo do `rx` (P09).
- Modo `gba` do demo: não validado, porque o `gba` do build atual dá page fault (eip=080d8640) até sozinho com `demo.gba`. Investigar à parte.
