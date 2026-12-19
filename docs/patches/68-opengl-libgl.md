# 68 — OpenGL (libGL) no Ferrix
**Data:** 2026-12-19 · **Plano:** PLANO-UNIVERSAL (3D)

## Problema
O TinyGL existia só como pacote avulso (`pkg/tinygl`, `tglcube` com o código de tela copiado dentro). Faltavam: API de contexto para programas, GLU, headers no caminho padrão `GL/gl.h`, `libGL.a` única e integração ao build/imagem.
## Solução — como funciona
- `pkg/libgl` gera `out/pkg/libgl/lib/libGL.a` = TinyGL (OpenGL 1.1 por software) + `fxgl.o` + `glu.o`. Headers: `GL/gl.h` (inclui `TGL/gl.h`), `GL/glu.h`, `GL/fxgl.h`.
- **fxgl** (o "GLX/EGL" do Ferrix): `fxglOpen(w,h,flags)` abre `/dev/fb0` (ioctl 0x4600/0x4602 + mmap, 32 bpp), cria o ZBuffer do TinyGL e liga depth test; `fxglSwapBuffers` copia o quadro (o TinyGL com RENDER_BITS=32 já entrega 0x00RRGGBB) ampliando por fator inteiro k = min(W/w, H/h), centralizado, uma linha por vez em RAM e depois cópia sequencial ao fb (write-combining); `FXGL_OFFSCREEN` não toca no fb (testes; ou para levar `fxglFrame()` a uma janela do rx); `FXGL_KEYS` + `fxglKeys` leem `/dev/input/event0` (estado por código Linux); `fxglTime` (clock_gettime64, syscall 403) e `fxglSleepMs` (nanosleep).
- **GLU**: `gluPerspective`, `gluLookAt`, `gluOrtho2D` (o TinyGL não tem `glOrtho`).
- Uso: `gcc -m32 -ffreestanding -mno-sse -mfpmath=387 -nostdinc ... -Iout/pkg/libgl/libc -Iout/pkg/libgl/include prog.c` e `ld -m elf_i386 -static prog.o -Lout/pkg/libgl/lib -lGL $(gcc -m32 -print-libgcc-file-name)` (o `_start`, malloc e printf vêm do `fxrt.o` dentro da lib).
- Correção: `tglcube` trocava R e B (o buffer já é XRGB); removida a troca.
## Arquivos
| Arquivo | O que mudou |
|---|---|
| pkg/libgl/{fxgl.c,glu.c,include/GL/*,demo/gldemo.c,demo/glsmoke.c,Makefile} | novo |
| pkg/tinygl/examples/tglcube.c | cores corretas |
| Makefile, install.sh | alvo `gl`; `gldemo` no HOME (`make run`/install) |
## Como testar
- PC: `make -C pkg/libgl test` (render offscreen: confere pixels vermelho/azul, GLU e relógio) — passa.
- Ferrix: `make gl` e `make run`; no console (Ctrl+Alt+F2): `gldemo` (ESC sai e imprime fps), `gldemo 427 240`.
## Limites
- OpenGL **1.1 fixed-function** por software (sem shaders/GL 2.x): o backend GL do Rustcraft (GL 2.1) NAO roda nisso; ele segue no soft. Sem `glOrtho` nativo, sem mouse no fxgl.
- O kernel não salva a FPU entre tarefas: rode um programa x87 por vez. fps no HP 2133 NAO medido.
