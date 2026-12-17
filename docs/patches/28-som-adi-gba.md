# 28 — Som: init ADI + /dev/dsp + GBA (VIS)
1. `drivers/hda2133/src/adi.rs`: 31 verbos da engenharia reversa (HP 103C:3030/3056), antes da descoberta do codec.
2. `/dev/dsp` (s16le estéreo 48 kHz, um dono, escrita não bloqueia): `ring.rs`, `kernel/src/som.rs`; flush por CLFLUSH.
3. GBA escreve o áudio do mGBA em `/dev/dsp` (reamostrado para 48 kHz).
Testado: hda2133 (33 testes), kernel e gba compilam. Sem QEMU e sem HP 2133.
Se ficar mudo: enviar a linha `hda: subsystem ...` do LOG.TXT.
