# gba-04-som — som no GBA
**Mudou**: `pkg/gba/src/apu.rs` (novo): FIFO A/B (timer 0/1 + DMA especial) e canais PSG 1-4 → PCM s16 estéreo 48 kHz em `bus.apu.out`. `hw.rs`: registradores 0x60..0xA7 → `apu.write`, overflow de timer → `apu.timer` + `dma_fifo`, `tick` → `apu.run`. `bus.rs`: campo `apu`. `frontend/src/main.rs`: `audio()` escreve em /dev/dsp após cada `run_frame` (modo tela cheia e `-w`).
**Testado**: `rustc --test pkg/gba/src/lib.rs` (18 ok, inclui teste do APU). Frontend (i686) não compilado aqui: rode `make pkg-gba`.
**Conferir (VIS/ouvido)**: Sonic (FIFO/m4a) e jogos com PSG; sem som → ver se `/dev/dsp` está ocupado (som de abertura) — o frontend tenta de novo a cada ~1 s.
