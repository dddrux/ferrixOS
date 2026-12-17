# 32 — Ajustes / troca de resolução
- Terminal: depois do `xrandr` redesenha a tela toda (o kernel pintava o console por cima).
- Janelas nascem e redimensionam dentro da tela (640x480 cortava o Ajustes).
- "Voltar" na confirmação devolve janelas e ícones ao lugar.
- Verificado: compila e passa nos testes headless. (VIS) falta conferir no QEMU/2133.
- Tecla solta durante a confirmação não é mais ignorada (Enter ficava repetindo após `xrandr --mode`).
