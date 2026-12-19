# libGL do Ferrix = TinyGL (OpenGL 1.1 por software) + fxgl (contexto/tela/teclado) + GLU mínimo. Gera out/pkg/libgl/{lib/libGL.a,include/GL,libc,bin/gldemo}.
ROOT ?= ../..
OUT  ?= $(ROOT)/out/pkg/libgl
TGL  := $(ROOT)/out/pkg/tinygl
GINC := $(shell gcc -m32 -print-file-name=include)
CF    = -m32 -O2 -std=gnu99 -DNDEBUG -ffreestanding -fno-pic -fno-stack-protector -fno-builtin -mno-sse -mno-mmx -mfpmath=387 -w -nostdinc -idirafter $(GINC) -I../tinygl/libc -I../tinygl/include -Iinclude
all: $(OUT)/lib/libGL.a $(OUT)/bin/gldemo
$(TGL)/lib/libtinygl.a: ; $(MAKE) -C ../tinygl OUT=$(TGL) all
$(OUT)/lib/libGL.a: $(TGL)/lib/libtinygl.a fxgl.c glu.c include/GL/*.h
	@mkdir -p $(OUT)/lib $(OUT)/obj $(OUT)/include $(OUT)/libc
	gcc $(CF) -c -o $(OUT)/obj/fxgl.o fxgl.c; gcc $(CF) -c -o $(OUT)/obj/glu.o glu.c
	rm -f $@; cp $(TGL)/lib/libtinygl.a $@; ar rs $@ $(OUT)/obj/fxgl.o $(OUT)/obj/glu.o
	cp -r include/. $(OUT)/include/; cp -r ../tinygl/include/. $(OUT)/include/; cp ../tinygl/libc/*.h $(OUT)/libc/
$(OUT)/bin/gldemo: demo/gldemo.c $(OUT)/lib/libGL.a
	@mkdir -p $(@D); gcc $(CF) -c -o $(OUT)/obj/gldemo.o demo/gldemo.c
	ld -m elf_i386 -static -o $@ $(OUT)/obj/gldemo.o -L$(OUT)/lib -lGL $$(gcc -m32 -print-libgcc-file-name)
# teste no PC (o ELF i386 usa só syscalls Linux): renderiza fora da tela e confere pixels
test: all
	gcc $(CF) -c -o $(OUT)/obj/glsmoke.o demo/glsmoke.c
	ld -m elf_i386 -static -o $(OUT)/bin/glsmoke $(OUT)/obj/glsmoke.o -L$(OUT)/lib -lGL $$(gcc -m32 -print-libgcc-file-name)
	$(OUT)/bin/glsmoke
clean: ; rm -rf $(OUT)
.PHONY: all test clean
