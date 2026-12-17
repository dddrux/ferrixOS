# 31 — Menu de volume na barra
1. Kernel: volume mestre por software em `som.rs` (escala as amostras no `write`, curva quadrática) + mudo. Controle por `/proc/volume`: lê `vol N` / `mute M`; escreve `set N`, `up`, `down`, `mute`, `unmute`, `toggle`.
2. rx: ícone de volume na barra (ao lado do Wi-Fi). Clique abre um slider vertical; arrastar (swipe) ajusta 0..100; roda do mouse muda 5%.
4. Correção: write em /proc/volume e /proc/wifi vai direto como comando (antes era mesclado ao texto lido e mutava).
3. Ícones novos no fim de icons.bin (IC_VOLH/VOLM/VOLL/VOLX/DOWN); tools/mkicons.py atualizado.
5. Volume inicial 30% após o boot; fade-in de 1 s a cada abertura de /dev/dsp.
