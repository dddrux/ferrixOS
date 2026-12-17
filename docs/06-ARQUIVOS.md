# Gerenciador de arquivos e /home (a fazer)

## 1. Pastas padrao no home, como no Linux
No primeiro login criar, se nao existirem, em `/home/<usuario>/`:
`Desktop` `Documents` `Downloads` `Music` `Pictures` `Videos`.
- `Desktop/` e o conteudo da area de trabalho: o rx desenha um icone por item.
- Aparecem como atalhos na barra lateral do gerenciador (`T_FILES` em `userland/rx.c`).

## 2. Detectar pendrives
- Kernel: enumerar discos e particoes (MBR; FAT16/FAT32 primeiro) e montar em `/media/<rotulo>`.
- (P19: ja feito para pendrives USB 2.0: `usb.rs` + `discos.rs`, /mnt/<rotulo> com escrita. Texto abaixo e o plano original.) Antes so existia INT 13h (`bios.rs`), que ve os discos presentes no boot. Plugar com o sistema ligado exige driver USB (UHCI/EHCI + mass storage).
- O leitor `kcore/src/fatfs.rs` e so leitura e so FAT16: falta escrita e FAT32.
- UI: secao "Dispositivos" na barra lateral, com nome, espaco livre e botao ejetar.

## 3. Copiar e colar entre unidades
- Ctrl+C / Ctrl+X / Ctrl+V e menu de contexto, inclusive pastas (recursivo).
- Entre unidades, recortar = copiar, conferir e so entao apagar a origem.
- Copiar em blocos (nunca o arquivo inteiro na RAM), com progresso e cancelar.
- Perguntar se o nome ja existe; checar espaco livre antes; `sync` antes de ejetar.

## Ordem sugerida
pastas padrao -> montar no boot -> copiar/colar -> escrita FAT -> USB a quente.

# Instalador (estado atual)
`kernel/src/installer.rs` + `T_INST` no rx. So BIOS/MBR, apaga o disco inteiro, /home comeca vazio.
Falta: dual boot, redimensionar particoes, usuario/senha, copiar o /home da live (inclui o `gba`), restringir a syscall 500 ao instalador.
