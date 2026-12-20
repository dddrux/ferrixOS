# P88 — Ícone de arquivo no gerenciador (tamanho 32/48)
- **Problema:** no app Arquivos (grade), arquivos genéricos (free, gba, hostname, README...) apareciam com página minúscula, bem menor que as pastas.
- **Causa:** `oxygen_ids::ARQUIVO` só existia em 16 px em `userland/oxygen.dat`; a grade pede 32 px e `icones::achar` cai no tamanho mais próximo (16) sem escalar.
- **Solução:** `ARQUIVO` agora em 48/32/16 (Oxygen `application-x-zerosize`, página em branco com dobra). `tools/mkoxygen.py` atualizado (`ICONS`); `oxygen.dat` reconstruído mantendo os demais blobs.
- **Arquivos:** `userland/oxygen.dat`, `tools/mkoxygen.py`.
- **Testado:** entradas do .dat validadas (offsets, 43 entradas, ARQUIVO 48/32/16). `cargo` não existe no ambiente do assistente: não compilado. (VIS) conferir no HP 2133 / QEMU: `make userland && make run`, abrir Arquivos em /home/live.
