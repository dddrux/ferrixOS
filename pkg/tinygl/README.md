# tinygl (pacote Ferrix)
TinyGL (OpenGL 1.1 por software, Fabrice Bellard / TinyGL Evolved, licenca em LICENSE.tinygl) como pacote **independente**: nao entra no kernel nem no rx. Um programa que precisa de OpenGL linka com a biblioteca.

Build: `make pkg-tinygl` (ou `make -C pkg/tinygl test`). Gera em `out/pkg/tinygl/`: `lib/libtinygl.a`, `include/` (TGL/gl.h, zbuffer.h), `libc/` (headers minimos), `bin/tglcube` (demo em /dev/fb0), `bin/tglsmoke` (teste).

Usar num programa (i386, freestanding, sem libc do host):
    P=out/pkg/tinygl
    gcc -m32 -O2 -ffreestanding -fno-pic -fno-stack-protector -mno-sse -mfpmath=387 -nostdinc -idirafter $(gcc -m32 -print-file-name=include) \
        -I$P/libc -I$P/include -c prog.c -o prog.o
    ld -m elf_i386 -static -o prog prog.o -L$P/lib -ltinygl $(gcc -m32 -print-libgcc-file-name)
O pacote traz `_start` (chama fninit + main), malloc (brk), mem*/str*, printf (inclui %f) e matematica x87; malloc junta blocos vizinhos. Se o programa tiver o proprio `_start`, linke sem fxrt.o (ar d libtinygl.a fxrt.o).
Fluxo: glInit(ZB_open(w,h,ZB_MODE_RGBA,0)) -> desenha -> ZB_copyFrameBuffer(zb, buf, linesize) -> copia buf (ABGR) para o framebuffer/janela.
Limites: o kernel nao salva o estado da FPU entre tarefas (rode um programa x87 por vez); `%g`/`%e` saem como `%f`; o pacote nao entra na imagem (folga do kernel ~12 KB), e preciso carrega-lo a parte.
