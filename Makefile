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
# ALTO=1: kernel acima de 1 MiB (boot com INT 15h/87h + kernel-alto.ld): tira o teto de ~636 KiB (vira ~1,6 MiB, ate o pacote de dados). Padrao 0 = caminho antigo, ja testado.
ALTO ?= 0
KF = $(if $(filter 1,$(ALTO)),alto) $(if $(filter 1,$(RTL8139)),rtl8139) $(if $(filter 1,$(CHROME)),chrome)
KFLAG = $(if $(strip $(KF)),--features "$(strip $(KF))")
BFLAG = $(if $(filter 1,$(ALTO)),--features alto)
KBASE = $(if $(filter 1,$(ALTO)),0x100000,0x10000)
KMAX = $(if $(filter 1,$(ALTO)),$$((3327 * 512)),$$(($(KLIMIT) - 0x10000)))
REL     = target/i686-ferrix/release

all: $(OUT)/ferrix.img

$(OUT)/ferrix.img: FORCE $(OUT)/rdesk
	@mkdir -p $(OUT)
	cargo build -q --release -p ferrix-boot --target $(TARGET) $(BUILDSTD) $(BFLAG)
	cargo build -q --release -p ferrix-kernel --target $(TARGET) $(BUILDSTD) $(KFLAG)
	objcopy -O binary $(REL)/ferrix-boot $(OUT)/boot.bin
	objcopy -O binary $(REL)/ferrix-kernel $(OUT)/kernel.bin
	@end=$$(nm $(REL)/ferrix-kernel | awk '$$3=="__modpack"{print $$1}'); used=$$((0x$$end + 0x8000 - $(KBASE))); lim=$(KMAX); [ $$used -le $$lim ] || { echo "erro: kernel + reserva de modulos = $$used bytes passa de $$lim (ALTO=$(ALTO); ver KLIMIT/ALTO no Makefile e tools/mkimage)"; exit 1; }; echo "kernel: $$used de $$lim bytes ($$(( (lim - used) / 1024 )) KiB livres)"
	rm -f $(OUT)/*.ko
	@for d in modules/*/; do n=$$(basename $$d); p=mod-$$n; \
	  cargo build -q --release -p $$p --target $(TARGET) $(BUILDSTD) || exit 1; \
	  ld -m elf_i386 -r -u ferrix_module_init -o $(OUT)/$$n.ko $(REL)/lib$$(echo $$p | tr - _).a || exit 1; done
	FERRIX_ALTO=$(ALTO) FERRIX_KLIMIT=$(KLIMIT) cargo run -q -p mkimage -- $(OUT)/boot.bin $(OUT)/kernel.bin $@ $(if $(wildcard $(OUT)/rdesk),@rdesk=$(OUT)/rdesk) $(if $(wildcard userland/wall.jpg),@wall.jpg=userland/wall.jpg) $(foreach f,$(wildcard firmware/b43/*13.fw firmware/rtlwifi/*.bin),@$(notdir $f)=$f) $$(ls $(OUT)/*.ko 2>/dev/null)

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
# som: HDA emulado (intel-hda + hda-duplex) no 1o backend de audio que o QEMU tiver; `make run QSOM=` desliga
QSOM ?= $(shell b=; for x in pipewire pa alsa sdl oss; do qemu-system-i386 -audiodev help 2>&1 | grep -qw $$x && { b=$$x; break; }; done; [ -n "$$b" ] && echo "-audiodev $$b,id=snd0 -device intel-hda -device hda-duplex,audiodev=snd0")
# vmport=on: mouse absoluto (vmmouse): o ponteiro do hospedeiro e o do Ferrix andam juntos, sem Ctrl+Alt+G
QMACH ?= -machine vmport=on
test-image: KF += qemu-exit
test-image: $(OUT)/ferrix.img

test:
	@python3 tools/arqcheck.py
	@sh tests/run.sh

.PHONY: live-image
$(OUT)/sparse-copy: tools/sparse-copy.rs
	@mkdir -p $(OUT)
	rustc --edition=2021 -O $< -o $@

live-image: $(OUT)/sparse-copy all gba-bin j2me-bin xrandr neofetch cmds pkg-instalador
	python3 tools/live-image.py $(OUT) $(OUT)/instalador $(OUT)/pkg $(OUT)/gba $(OUT)/j2me $(OUT)/xrandr $(OUT)/neofetch $(wildcard $(foreach c,$(CMDS),$(OUT)/$c) extras/*.epe tools/semente/*)

run: live-image
	GIO_USE_VFS=local qemu-system-i386 -drive file=$(OUT)/ferrix-live.img,format=raw -display $(QDISP) -serial stdio -m $(QRAM) -device $(QVGA) $(QMACH) $(QSOM) $(QEXTRA) $(QACC)

# build + commit + push (o Actions gera a release)
publicar: all
	tools/publicar.sh --sem-build

clean:
	cargo clean; rm -rf $(OUT)

FORCE:
# xrandr (Rust): testa a logica no PC e gera out/xrandr
xrandr:
	@mkdir -p $(OUT)
	cargo test -q -p libferrix
	cargo rustc -q --release -p xrandr --target $(TARGET) $(BUILDSTD)
	cp $(REL)/xrandr $(OUT)/xrandr

# patch 5: programas de terminal em pkgs separados (um crate + um .fpk por programa). `make neofetch` -> out/neofetch e out/pkg/neofetch.fpk
neofetch:
	@mkdir -p $(OUT)
	cargo rustc -q --release -p neofetch --target $(TARGET) $(BUILDSTD)
	cp $(REL)/neofetch $(OUT)/neofetch
	cp $(OUT)/neofetch pkg/neofetch/rootfs/usr/bin/neofetch
	python3 tools/mkfpk.py pkg/neofetch $(OUT)/pkg/neofetch.fpk

# patch 5 (cont.): demais comandos de terminal, um pkg cada -> out/<cmd> e out/pkg/<cmd>.fpk
CMDS := uptime free lscpu whoami hostname id version lsmod lspci uname
cmds:
	@mkdir -p $(OUT)
	@for c in $(CMDS); do cargo rustc -q --release -p $$c --target $(TARGET) $(BUILDSTD) || exit 1; cp $(REL)/$$c $(OUT)/$$c; cp $(OUT)/$$c pkg/$$c/rootfs/usr/bin/$$c; python3 tools/mkfpk.py pkg/$$c $(OUT)/pkg/$$c.fpk; done

# patch 6: instalador como pkg separado (binario `instalador` do crate rdesk) -> out/pkg/instalador.fpk
pkg-instalador:
	@mkdir -p $(OUT)
	cargo rustc -q --release -p rdesk --bin instalador --target $(TARGET) $(BUILDSTD)
	cp $(REL)/instalador $(OUT)/instalador
	cp $(OUT)/instalador pkg/instalador/rootfs/usr/bin/instalador
	python3 tools/mkfpk.py pkg/instalador $(OUT)/pkg/instalador.fpk

# pacote gba (Rust: nucleo pkg/gba + frontend pkg/gba/frontend): testa o nucleo no PC e gera out/gba
gba-bin:
	@mkdir -p $(OUT)
	cargo rustc -q --release -p gba-fe --target $(TARGET) $(BUILDSTD)
	cp $(REL)/gba $(OUT)/gba

# pacote j2me (Rust: nucleo+host pkg/j2me + frontend pkg/j2me/frontend): testa no PC e gera out/j2me
j2me-bin:
	@mkdir -p $(OUT)
	cargo rustc -q --release -p j2me-fe --target $(TARGET) $(BUILDSTD)
	cp $(REL)/j2me $(OUT)/j2me

pkg-j2me: j2me-bin
	cargo test -q -p j2me
	cp $(OUT)/j2me pkg/j2me/rootfs/usr/bin/j2me
	python3 tools/mkfpk.py pkg/j2me $(OUT)/pkg/j2me.fpk

pkg-gba: gba-bin
	cargo test -q -p gba
	cp $(OUT)/gba pkg/gba/rootfs/usr/bin/gba
	python3 tools/mkfpk.py pkg/gba $(OUT)/pkg/gba.fpk

# rdesk (Rust): desktop novo (parte 1); gera out/rdesk
$(OUT)/rdesk: FORCE
	@mkdir -p $(OUT)
	cargo rustc -q --release -p rdesk --target $(TARGET) $(BUILDSTD) $(if $(filter 1,$(CHROME)),--features chrome)
	cp $(REL)/rdesk $(OUT)/rdesk

# `make rdesk` = testes do libferrix + binario; a imagem (make/all) ja depende de $(OUT)/rdesk
rdesk:
	@mkdir -p $(OUT)
	cargo test -q -p libferrix
	$(MAKE) $(OUT)/rdesk

# o que mais pesa no kernel (depois de make)
tamanho:
	@sh tools/tamanho.sh

.PHONY: tamanho rdesk xrandr neofetch cmds pkg-instalador gba-bin pkg-gba j2me-bin pkg-j2me all test test-image run clean FORCE

.PHONY: j2me-test
j2me-test:
	cargo test -q -p j2me

.PHONY: uefi browser
uefi:
	cargo build --locked --release --manifest-path boot-uefi/Cargo.toml --target i686-unknown-uefi --target x86_64-unknown-uefi
	mkdir -p $(OUT)/uefi/EFI/BOOT
	cp boot-uefi/FERRIX.TXT $(OUT)/uefi/
	cp boot-uefi/target/i686-unknown-uefi/release/ferrix-uefi.efi $(OUT)/uefi/EFI/BOOT/BOOTIA32.EFI
	cp boot-uefi/target/x86_64-unknown-uefi/release/ferrix-uefi.efi $(OUT)/uefi/EFI/BOOT/BOOTX64.EFI

browser:
	@test -f $(OUT)/ferrix-live.img || $(MAKE) live-image
	npm ci --prefix tools/browser --ignore-scripts --no-audit --no-fund
	node tools/browser/server.mjs $(OUT)/ferrix-live.img

# Navegador dentro do rdesk. Sessao isolada para nao disputar a imagem em uso.
.PHONY: navegador
navegador: imagem-navegador
	GIO_USE_VFS=local qemu-system-i386 -m $(QRAM) -device VGA,edid=on,xres=1024,yres=600 -drive file=out/navegador/ferrix-live.img,format=raw,snapshot=on -nic user,model=e1000 -display $(QDISP) $(QACC)

.PHONY: imagem-navegador
imagem-navegador:
	$(MAKE) OUT=out/navegador all out/navegador/sparse-copy
	python3 tools/live-image.py out/navegador

.PHONY: chrome imagem-chrome
imagem-chrome:
	$(MAKE) CHROME=1 OUT=out/chrome all out/chrome/sparse-copy
	python3 tools/live-image.py out/chrome
chrome: imagem-chrome
	npm ci --prefix tools/chrome --ignore-scripts --no-audit --no-fund
	node tools/chrome/start.mjs
