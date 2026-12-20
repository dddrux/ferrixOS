# gba-03 — save em arquivo (ROM.sav)
Precisa do patch gba-02 (EEPROM) aplicado antes.
- `lib.rs`: `Gba::save_load(&[u8])` (512/8192 = EEPROM, 65536 = SRAM) e `Gba::save_take()` (devolve o save se o jogo gravou algo novo). `bus.rs`: flag `save_dirty` (so quando o conteudo muda de fato), tamanho da EEPROM detectado (6 bits = 512 B, 14 bits = 8 KB), SRAM tambem marca.
- `frontend`: o save fica ao lado da ROM, com `.sav` no nome (ex.: `sonic.gba.sav`). Carrega ao abrir; grava ~1x/s se o jogo gravou, e ao sair (Esc, fechar a janela, erro). Usa a syscall 36 (grava o HOME) como o j2me.
- `examples/rodar.rs`: carrega/grava `ROM.sav` tambem no PC.
- Testado no PC: gravou 512 B no Genesis, reabriu carregando. `cargo test -p gba`: 17 ok. Frontend: so type-check. Nao testado no 2133.
- Reverter: restaurar lib.rs, bus.rs e frontend/src/main.rs (o save ja gravado fica no arquivo .sav, pode apagar).
