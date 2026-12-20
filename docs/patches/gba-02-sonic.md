# gba-02 — Sonic roda (Genesis e Stealth)
- **Stealth (Sonic1GBAStealth.gba)**: parava com "instrucao ou SWI nao implementada" (SWI 0x0A, ArcTan2). `bios.rs`/`cpu.rs`: novos SWIs 0x09 ArcTan, 0x0A ArcTan2, 0x0D checksum da BIOS, 0x10 BitUnPack, 0x13 HuffUnComp, 0x16/0x17 Diff8, 0x18 Diff16.
- **Genesis (Sonic The Hedgehog - Genesis)**: usa save EEPROM (EEPROM_V124); o emulador respondia "sempre pronto" e o jogo lia zona/ato 0xFF -> laco infinito (tela preta). `bus.rs`/`hw.rs`: EEPROM de verdade (512 B / 8 KB), protocolo serial via DMA3 (leitura 9/17 bits, escrita 73/81 bits). Save em memoria (nao grava arquivo ainda).
- `examples/rodar.rs`: `cargo run --release -p gba --example rodar -- ROM [quadros]`; env `K=quadro:mascara,...` (A=1 B=2 SEL=4 START=8 DIR=16 ESQ=32 CIMA=64 BAIXO=128), `DUMP=q1,q2` (/tmp/gN.ppm), `REGS=q`, `PEEK=hex,...`.
- PC (headless): Stealth chega ao titulo e a Green Hill; Genesis chega ao menu, Original Mode, seletor de fase e fase (Green Hill, cronometro andando). `cargo test -p gba`: 15 ok (novo teste da EEPROM). Nao testado no 2133.
- Velocidade no PC: ~450 quadros/s; no C7 deve ficar apertado (o frontend ja desenha 1 de cada 3).
- Reverter: restaurar bios.rs, cpu.rs, bus.rs, hw.rs.
