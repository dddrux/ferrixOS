# 31 — Menu de volume na barra
1. Kernel: volume mestre por software em `som.rs` (escala as amostras no `write`, curva quadrática) + mudo. Controle por `/proc/volume`: lê `vol N` / `mute M`; escreve `set N`, `up`, `down`, `mute`, `unmute`, `toggle`.
2. rx: ícone de volume na barra (ao lado do Wi-Fi) que muda com o nível (alto/médio/baixo/mudo, tema Adwaita Legacy). Clique abre o menu (barra de nível, aumentar/diminuir 10%, silenciar, 50%, 100%); roda do mouse sobre o ícone muda 5%.
3. Ícones novos no fim de icons.bin (IC_VOLH/VOLM/VOLL/VOLX/DOWN); tools/mkicons.py atualizado.
