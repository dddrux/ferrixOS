# Ferrix - build, imagem, testes. Precisa: rustc/cargo (1.75+ com RUSTC_BOOTSTRAP=1 ou nightly) + rust-src, binutils, qemu (testes).
export RUSTC_BOOTSTRAP = 1
TARGET  = targets/i686-ferrix.json
BUILDSTD = -Zbuild-std=core,alloc,compiler_builtins -Zbuild-std-features=compiler-builtins-mem
# cargos novos exigem -Zjson-target-spec para targets .json; os antigos nao conhecem a flag
BUILDSTD += $(shell RUSTC_BOOTSTRAP=1 cargo -Z help 2>/dev/null | grep -q json-target-spec && echo -Zjson-target-spec)
OUT     = out
# P65: se o projeto mudou de pasta (copiado/movido junto com o target/), o cache do build ficaria apontando para o caminho antigo
# ("cannot open linker script file ..."): limpa so o cache do alvo i686 (o do host fica). Uma vez por mudanca de pasta.
_STALE := $(shell [ "$$(cat target/.ferrix-root 2>/dev/null)" = "$(CURDIR)" ] || { rm -rf target/i686-ferrix; mkdir -p target; echo "$(CURDIR)" > target/.ferrix-root; echo limpo; })
$(if $(_STALE),$(info [ferrix] pasta do projeto mudou: cache do alvo i686 recriado (1x)))
# fim maximo (fisico) do kernel + reserva de modulos: o boot le em modo real a partir de 0x10000. Fonte unica: repassado ao mkimage (FERRIX_KLIMIT). Maximo aceito: 0x9F000.
KLIMIT ?= 0x9F000
REL     = target/i686-ferrix/release

all: $(OUT)/ferrix.img

# userland (rx: servidor grafico + WM + painel + terminal + relogio): gcc -m32 freestanding. O mkimage grava userland/rx.elf no pacote de dados da imagem (fora do kernel, P02)
userland:
	gcc -m32 -static -nostdlib -ffreestanding -fno-pic -no-pie -fno-stack-protector -Wl,-z,noseparate-code -mgeneral-regs-only -O2 -fno-inline-functions -fno-unroll-loops -fno-align-functions -fno-align-loops -fno-align-jumps -fno-align-labels -w -o userland/rx.elf userland/rx.c
	strip -s -R .comment -R .note.gnu.build-id -R .eh_frame -R .note.gnu.property userland/rx.elf

# rx.elf e sempre recompilado: um binario velho deixava o menu Iniciar sem as opcoes novas
$(OUT)/ferrix.img: FORCE userland $(OUT)/rdesk
	@mkdir -p $(OUT)
	cargo build -q --release -p ferrix-boot --target $(TARGET) $(BUILDSTD)
	cargo build -q --release -p ferrix-kernel --target $(TARGET) $(BUILDSTD) $(KFEATURES)
	objcopy -O binary $(REL)/ferrix-boot $(OUT)/boot.bin
	objcopy -O binary $(REL)/ferrix-kernel $(OUT)/kernel.bin
	@end=$$(nm $(REL)/ferrix-kernel | awk '$$3=="__modpack"{print $$1}'); used=$$((0x$$end + 0x8000)); lim=$$(($(KLIMIT))); [ $$used -le $$lim ] || { echo "erro: kernel + reserva de modulos = $$used bytes passa de $$lim ($(KLIMIT); limite do modo real, ver KLIMIT no Makefile e tools/mkimage)"; exit 1; }; echo "kernel: $$used de $$lim bytes ($$(( (lim - used) / 1024 )) KiB livres)"
	rm -f $(OUT)/*.ko
	@for d in modules/*/; do n=$$(basename $$d); p=mod-$$n; \
	  cargo build -q --release -p $$p --target $(TARGET) $(BUILDSTD) || exit 1; \
	  ld -m elf_i386 -r -u ferrix_module_init -o $(OUT)/$$n.ko $(REL)/lib$$(echo $$p | tr - _).a || exit 1; done
	FERRIX_KLIMIT=$(KLIMIT) cargo run -q -p mkimage -- $(OUT)/boot.bin $(OUT)/kernel.bin $@ @rx=userland/rx.elf $(if $(wildcard $(OUT)/rdesk),@rdesk=$(OUT)/rdesk) $(foreach f,$(wildcard firmware/b43/*13.fw firmware/rtlwifi/*.bin),@$(notdir $f)=$f) $$(ls $(OUT)/*.ko 2>/dev/null)

# imagem de teste: o kernel sai do QEMU sozinho (isa-debug-exit) com codigo 33 = ok
# janela do QEMU: a resolucao do guest segue o tamanho da janela (EDID, 800x600..1280x720). zoom-to-fit=on e o que deixa ENCOLHER a janela
# (com =off o gtk trava o tamanho minimo no da tela do guest); como o guest acompanha a janela, fica 1:1 sem borrao
QDISP ?= gtk,zoom-to-fit=on
# KVM se houver (muito mais rapido), senao TCG; `make run QACC=` desliga
QACC ?= -accel kvm -accel tcg
QRAM ?= 128
# VGA do QEMU: edid=on faz o QEMU avisar o tamanho da janela ao guest (xres/yres = tamanho inicial); teste.sh passa 1280x720
QVGA ?= VGA,edid=on,vgamem_mb=64
QEXTRA ?=
# vmport=on: mouse absoluto (vmmouse): o ponteiro do hospedeiro e o do Ferrix andam juntos, sem Ctrl+Alt+G
QMACH ?= -machine vmport=on
test-image: KFEATURES = --features qemu-exit
test-image: $(OUT)/ferrix.img

test:
	@sh tests/run.sh

run: all gba-bin xrandr f3d gl
	truncate -s $$((96 + $$(du -sm rons | cut -f1)))M $(OUT)/ferrix.img
	python3 tools/esticar-home.py $(OUT)/ferrix.img
	python3 tools/home.py $(OUT)/ferrix.img semear tools/semente
	python3 tools/home.py $(OUT)/ferrix.img semear rons
	python3 tools/home.py $(OUT)/ferrix.img colocar $(OUT)/gba
	python3 tools/home.py $(OUT)/ferrix.img colocar $(OUT)/xrandr
	python3 tools/home.py $(OUT)/ferrix.img colocar $(OUT)/f3ddemo
	python3 tools/home.py $(OUT)/ferrix.img colocar $(OUT)/gldemo
	qemu-system-i386 -drive file=$(OUT)/ferrix.img,format=raw -display $(QDISP) -serial stdio -m $(QRAM) -device $(QVGA) $(QMACH) $(QEXTRA) $(QACC)

# build + commit + push (o Actions gera a release)
publicar: all
	tools/publicar.sh --sem-build

clean:
	cargo clean; rm -rf $(OUT)

FORCE:
pkg-tinygl:
	$(MAKE) -C pkg/tinygl test

# xrandr (Rust): testa a logica no PC e gera out/xrandr
xrandr:
	@mkdir -p $(OUT)
	cargo test -q -p libferrix
	cargo rustc -q --release -p xrandr --target $(TARGET) $(BUILDSTD)
	cp $(REL)/xrandr $(OUT)/xrandr

# pacote gba: testa o nucleo no PC e gera out/pkg/gba.fpk
gba-bin:
	@mkdir -p $(OUT)
	sh pkg/mgba/build.sh $(OUT)/gba

pkg-gba: gba-bin
	cargo test -q -p gba
	cp $(OUT)/gba pkg/gba/rootfs/usr/bin/gba
	python3 tools/mkfpk.py pkg/gba $(OUT)/pkg/gba.fpk

# f3d (P14): libf3d.a (Rust, kcore::f3d::r2) + demos em C -> out/f3ddemo
f3d:
	@mkdir -p $(OUT)
	cargo rustc -q --release -p f3d --target $(TARGET) $(BUILDSTD)
	gcc -m32 -O2 -std=gnu99 -ffreestanding -fno-pic -fno-stack-protector -fno-builtin -mno-sse -mno-mmx -w -nostdinc -idirafter $$(gcc -m32 -print-file-name=include) -Ipkg/f3d/include -c -o $(OUT)/f3ddemo.o pkg/f3d/f3ddemo.c
	ld -m elf_i386 -static -nostdlib -e _start -o $(OUT)/f3ddemo $(OUT)/f3ddemo.o $(REL)/libf3d.a

# OpenGL 1.1 (TinyGL + fxgl + GLU): out/pkg/libgl/{lib/libGL.a,include/GL,libc} e out/gldemo (patch 68)
gl:
	$(MAKE) -C pkg/libgl OUT=$(CURDIR)/$(OUT)/pkg/libgl ROOT=$(CURDIR) all
	cp $(OUT)/pkg/libgl/bin/gldemo $(OUT)/gldemo

# rdesk (Rust): desktop novo (parte 1); gera out/rdesk
$(OUT)/rdesk: FORCE
	@mkdir -p $(OUT)
	cargo rustc -q --release -p rdesk --target $(TARGET) $(BUILDSTD)
	cp $(REL)/rdesk $(OUT)/rdesk

# `make rdesk` = testes do libferrix + binario; a imagem (make/all) ja depende de $(OUT)/rdesk
rdesk:
	@mkdir -p $(OUT)
	cargo test -q -p libferrix
	$(MAKE) $(OUT)/rdesk

.PHONY: rdesk gl f3d xrandr gba-bin pkg-tinygl pkg-gba userland all test test-image run clean FORCE
