# Ferrix - build, imagem, testes. Precisa: rustc/cargo (1.75+ com RUSTC_BOOTSTRAP=1 ou nightly) + rust-src, binutils, qemu (testes).
export RUSTC_BOOTSTRAP = 1
TARGET  = targets/i686-ferrix.json
BUILDSTD = -Zbuild-std=core,alloc,compiler_builtins -Zbuild-std-features=compiler-builtins-mem
# cargos novos exigem -Zjson-target-spec para targets .json; os antigos nao conhecem a flag
BUILDSTD += $(shell RUSTC_BOOTSTRAP=1 cargo -Z help 2>/dev/null | grep -q json-target-spec && echo -Zjson-target-spec)
OUT     = out
REL     = target/i686-ferrix/release

all: $(OUT)/ferrix.img

# userland (rx: servidor grafico + WM + painel + terminal + relogio): gcc -m32 freestanding, copia para o kernel
userland:
	gcc -m32 -static -nostdlib -ffreestanding -fno-pic -no-pie -fno-stack-protector -mgeneral-regs-only -Os -w -o userland/rx.elf userland/rx.c
	strip -s -R .comment -R .note.gnu.build-id -R .eh_frame -R .note.gnu.property userland/rx.elf
	cp userland/rx.elf kernel/src/rx.elf

$(OUT)/ferrix.img: FORCE
	@mkdir -p $(OUT)
	cargo build -q --release -p ferrix-boot --target $(TARGET) $(BUILDSTD)
	cargo build -q --release -p ferrix-kernel --target $(TARGET) $(BUILDSTD) $(KFEATURES)
	objcopy -O binary $(REL)/ferrix-boot $(OUT)/boot.bin
	objcopy -O binary $(REL)/ferrix-kernel $(OUT)/kernel.bin
	@end=$$(nm $(REL)/ferrix-kernel | awk '$$3=="__modpack"{print $$1}'); [ $$((0x$$end + 0x8000)) -le $$((0x9E000)) ] || { echo "erro: imagem do kernel + reserva de modulos passa de 0x9E000 (EBDA/video)"; exit 1; }
	rm -f $(OUT)/*.ko
	@for d in modules/*/; do n=$$(basename $$d); p=mod-$$n; \
	  cargo build -q --release -p $$p --target $(TARGET) $(BUILDSTD) || exit 1; \
	  ld -m elf_i386 -r -u ferrix_module_init -o $(OUT)/$$n.ko $(REL)/lib$$(echo $$p | tr - _).a || exit 1; done
	cargo run -q -p mkimage -- $(OUT)/boot.bin $(OUT)/kernel.bin $@ $$(ls $(OUT)/*.ko 2>/dev/null)

# imagem de teste: o kernel sai do QEMU sozinho (isa-debug-exit) com codigo 33 = ok
test-image: KFEATURES = --features qemu-exit
test-image: $(OUT)/ferrix.img

test:
	@sh tests/run.sh

run: all
	truncate -s 96M $(OUT)/ferrix.img
	python3 tools/esticar-home.py $(OUT)/ferrix.img
	python3 tools/home.py $(OUT)/ferrix.img semear tools/semente
	qemu-system-i386 -drive file=$(OUT)/ferrix.img,format=raw -display sdl -serial stdio -m 128

clean:
	cargo clean; rm -rf $(OUT)

FORCE:
pkg-tinygl:
	$(MAKE) -C pkg/tinygl test

# pacote gba: testa o nucleo no PC e gera out/pkg/gba.fpk
pkg-gba:
	cargo test -q -p gba
	python3 tools/mkfpk.py pkg/gba $(OUT)/pkg/gba.fpk

.PHONY: pkg-tinygl pkg-gba userland all test test-image run clean FORCE
