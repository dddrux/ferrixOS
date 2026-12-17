# 26 — formato FAT32 (1 de 3)
**Data:** 2026-12-16 · **Zip:** patch-26.zip
## Objetivo
Uma particao que o Linux e o Ferrix leiam.
## Solucao
`tools/pendrive-fat32.py` troca a particao 0xDA por FAT32 (0x0C) "FERRIX" com /home/live e /root. `install.sh` so usa com `FERRIX_FAT32=1`.
## Como testar
`FERRIX_FAT32=1 ./install.sh`, replugar no Linux. O Ferrix ainda nao grava nela como / (patch 2).
## Testado de fato
Script numa imagem de 600 MiB: `mdir` lista os arquivos, `fsck.vfat -n` sem erros. `install.sh` so com `bash -n`.
## Falta
Patch 2: kernel usa a FAT32 como / e /home, LOG.TXT dentro dela. Patch 3: Instalador grava o mesmo formato, com usuario e senha.
## Como reverter
Voltar `install.sh` e apagar o script.
