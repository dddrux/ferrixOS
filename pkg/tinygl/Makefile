# Pacote tinygl (OpenGL 1.1 por software) para o Ferrix. Independente do kernel: gera uma biblioteca estatica + headers
# em out/pkg/tinygl/ e um demo. Programas externos usam: gcc $(TGL_CFLAGS) prog.c libtinygl.a (ver README.md).
ROOT  ?= ../..
OUT   ?= $(ROOT)/out/pkg/tinygl
GINC  := $(shell gcc -m32 -print-file-name=include)
CF    = -m32 -O2 -std=gnu99 -DNDEBUG -ffreestanding -fno-pic -fno-stack-protector -fno-builtin -mno-sse -mno-mmx -mfpmath=387 -w \
        -nostdinc -idirafter $(GINC) -I libc -Iinclude -Isrc
SRCS  = $(wildcard src/*.c)
OBJS  = $(patsubst src/%.c,$(OUT)/obj/%.o,$(SRCS)) $(OUT)/obj/fxrt.o

all: $(OUT)/lib/libtinygl.a $(OUT)/include/TGL/gl.h $(OUT)/bin/tglcube
$(OUT)/obj/%.o: src/%.c ; @mkdir -p $(@D); gcc $(CF) -c -o $@ $<
$(OUT)/obj/fxrt.o: fxrt.c ; @mkdir -p $(@D); gcc $(CF) -c -o $@ $<
$(OUT)/lib/libtinygl.a: $(OBJS) ; @mkdir -p $(@D); rm -f $@; ar rcs $@ $(OBJS)
$(OUT)/include/TGL/gl.h: include/TGL/gl.h ; @mkdir -p $(OUT)/include $(OUT)/libc; cp -r include/. $(OUT)/include/; cp libc/*.h $(OUT)/libc/; cp src/zgl.h src/zmath.h $(OUT)/include/ 2>/dev/null; true
$(OUT)/bin/tglcube: examples/tglcube.c $(OUT)/lib/libtinygl.a ; @mkdir -p $(@D)
	gcc $(CF) -c -o $(OUT)/obj/tglcube.o examples/tglcube.c
	ld -m elf_i386 -static -o $@ $(OUT)/obj/tglcube.o -L$(OUT)/lib -ltinygl $$(gcc -m32 -print-libgcc-file-name)
clean: ; rm -rf $(OUT)
.PHONY: all clean
test: all
	gcc $(CF) -c -o $(OUT)/obj/tglsmoke.o examples/tglsmoke.c
	ld -m elf_i386 -static -o $(OUT)/bin/tglsmoke $(OUT)/obj/tglsmoke.o -L$(OUT)/lib -ltinygl $$(gcc -m32 -print-libgcc-file-name)
	$(OUT)/bin/tglsmoke
.PHONY: test
