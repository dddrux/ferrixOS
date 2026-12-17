# 27 — GBA na janela: rumo aos 60 fps (VIS)
1. Sem o teto de ~30 quadros/s na janela (pula quadro só se atrasar).
2. Contador de quadros em /tmp/gba.fb; o rx olha a cada ~4 ms e só lê quadro novo.
3. /tmp/gba.fps gravado também na janela (`cat /tmp/gba.fps`: emu=60 render=60 é a meta).
Testado: compila (userland, gba-bin) e quadro_test passa. Não testado em QEMU/2133.
