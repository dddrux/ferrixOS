# 96 — Mouse sumia durante a copia da instalacao
Causa provavel: a copia (`installer::syscall`, int 0x13 da BIOS) rodava 4 x 64 KiB por chamada com IRQs mascaradas e so entregava mouse/teclado no fim; bytes do PS/2 se perdiam e o cursor parava/sumia. (Nao reproduzido aqui: so leitura do codigo.)
Mudou: 2 x 64 KiB por chamada com `input::service` depois de cada bloco (`kernel/src/installer.rs`); rdesk refaz a seta a cada volta no modo instalador (`pkg/rdesk/src/main.rs`).
Testar: `make run`, instalar num disco e mexer o mouse durante a copia. Nao compilado em i686 (sem target). (VIS)
Risco: copia um pouco mais lenta (mais chamadas por segundo).
