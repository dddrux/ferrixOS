# 70 - kernel acima de 1 MiB (ALTO=1)
**Problema:** o setor de boot (modo real) carregava o kernel em 0x10000 e so alcanca ate 0x9F000, e o pacote de dados comecava fixo no setor 1152: teto de ~636 KiB.
**Mudou (opt-in, `make ALTO=1`):**
- `boot` (feature `alto`): cada leitura INT 13h vai para o buffer 0x10000 e a BIOS (INT 15h AH=87h) copia para 0x100000+; o setor entra no kernel em 0x100000. Sem `alto` o setor de boot e byte a byte o de antes.
- `kernel/kernel-alto.ld`: kernel linkado em 0x100000 (o .bss logo depois da reserva de modulos); `kernel/build.rs` escolhe o script pela feature `alto`.
- `mkimage` (`FERRIX_ALTO=1`): limite = ate o pacote de dados (3327 setores, ~1,6 MiB). `kcore::datapack::LBA` passou de 1152 para 3328 (o pacote tem ~110 KiB e ganha 384 KiB; a particao continua no setor 4096).
- `Makefile`: `ALTO ?= 0`; a checagem de tamanho usa o limite do modo; `make tamanho` lista o que mais pesa (tools/tamanho.sh).
**Atencao:** imagens antigas nao servem (o pacote de dados mudou de lugar): regrave a imagem inteira.
**Nao testado no QEMU/hardware** (so montado e inspecionado: setor de 512 bytes, descritor do 87h, link do .ld, mkimage nos dois modos). Teste: `make ALTO=1 && make run`, e `make test`.
**Limite novo:** ~1,6 MiB (3327 setores). Para mais, mover o pacote de dados para depois e mexer em PART_LBA.
