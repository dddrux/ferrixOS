# P87 — Instalador no rdesk (layout Windows 7, visual rdesk)
- Novo crate `pkg/app-instalador` (trait `Aplicativo`): Instalar agora > Onde instalar > Tipo > Instalando > Concluido/Erro. Sem icones. Usa syscall 500 (kernel/src/installer.rs).
- `libferrix`: `Efeito::{Reiniciar,Sair}`, `Aplicativo::{tick,ativo}`, `sys::instalador`.
- `rdesk`: modo instalador (`rdesk -i` ou menu Iniciar > "Instalar Ferrix"): some icones, painel, menu e outras janelas; fica so wallpaper + janela centrada, sem min/max/redim., sem atalhos (Ctrl+Alt+Backspace sai).
## Riscos
- NAO compilado (sem cargo no ambiente): rodar `make -s 2>&1 | tail -20`. Instalacao real so testada no hardware/QEMU com 2 discos.
- Iniciar refeito (layout Win7, estilo rdesk): esquerda = apps lidos de `/home/live/.apps/*.desktop` (criados na 1a vez: Terminal, Arquivos, Notas, Calculadora, Ajustes, Fotos, Instalar Ferrix; `Exec=rdesk:app` ou linha de shell); direita = Pasta pessoal, Imagens, Lixeira, Ajustes, Tema, Desligar + seta (Reiniciar, Sair do rdesk). Clique do botao vai ate o canto da tela.
