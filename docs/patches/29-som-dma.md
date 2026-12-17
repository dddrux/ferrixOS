# 29 — Som: DMA do HDA (VIS)
No 2133 o CORB/RIRB deu timeout (DMA do controlador não anda). Hipótese: ponte PCI até o barramento 0x80 sem bus master.
1. Bus master nas pontes até o HDA. 2. TCSEL=TC0. 3. LOG: `som: lpib N aceitos N pico N`.
Testado: hda2133 no PC; kernel compila. Sem QEMU/2133.
