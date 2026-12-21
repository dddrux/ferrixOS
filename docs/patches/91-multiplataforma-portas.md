# 91 — MP2b: portas de E/S isoladas
- `diag`, `fb`, `vga` e `testexit` agora usam funcoes de `arch` (bipe, vblank, DISPI, cursor e fonte VGA, saida do QEMU).
- `bochs hal input kelf keyboard pci pic pit power rtc serial uhci` continuam usando portas: sao hardware de PC ou pontes
  para drivers. No MP5/MP8 cada um precisa de equivalente (ECAM, APIC/GIC, UART...).
- `tools/arqcheck.py` barra portas em qualquer outro arquivo.
