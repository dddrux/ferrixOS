# 24 — Instalador leva a particao ROMS
**Data:** 2026-12-16 · **Zip:** patch-24.zip
## Problema
Sistema instalado so montava a particao do log.
## Causa
`installer::syscall` apagava da MBR tudo depois do HOME (inclusive ROMS) e nao copiava a ROMS.
## Solucao
Copia a ROMS para depois do HOME (`kcore::instala::planejar`) e recria a entrada na MBR. So se sobrarem 256 MiB para o HOME.
## Arquivos
`kernel/src/installer.rs`, `kcore/src/{instala,lib}.rs`.
## Como testar
`make -s`, reinstalar; `ls /roms` e `ls /home/live` no instalado.
## Testado de fato
`cargo test -p kcore`. Kernel nao compilado nem testado no hardware.
## Riscos e limites
Precisa reinstalar (apaga o disco). O LOG.TXT continua copiado do pendrive.
## Como reverter
Voltar os 3 arquivos.
