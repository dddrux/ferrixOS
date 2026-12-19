# rdesk: desktop em Rust puro (pkg/rdesk)
Mesmo layout do rx (painel embaixo, janelas com barra azul e 3 botoes), com melhorias. Uma parte por vez; cada uma compila sozinha.
1. [feito] Base: libferrix (syscall6, poll, read, mmap do fb, `tela`, `cor`) + esqueleto `rdesk` (fundo, painel, 1 janela fixa, Esc sai). `make rdesk` -> out/rdesk.
2. [feito] lightdm: seletor de sessao no greeter (dm.rs: F1/F2 ou setas) + embutir rdesk no pacote (mkimage `@rdesk=`, uland.rs `/bin/rdesk`); fallback para startx se faltar.
3. [feito] Entrada: mouse (cursor, clique), teclado, back buffer + page flip (ioctl 0x4621).
4. [feito] Gerenciador de janelas: mover, redimensionar, foco, Alt+Tab, maximizar, fechar; logica pura em kcore/libferrix com testes no PC.
5. [feito] Painel: menu Iniciar (mouse, Super/Alt+F1, setas+Enter), relogio, Wi-Fi e volume (/proc/wifi, /proc/volume; clicar ou girar a roda no volume), seletor do Alt+Tab; Esc nao sai mais (use Iniciar > Sair ou Ctrl+Alt+Backspace).
6. [feito, sem processos] Apps como janelas de cliente do proprio rdesk: Terminal (shell do kernel, syscall 503), Arquivos, Notas (Ctrl+S) e Calculadora. Falta rodar apps como processos separados: precisa de memoria compartilhada entre processos e de um protocolo de janela (o rx.c continua sendo o unico servidor com isso).
7. [feito, menos atalhos configuraveis] Redesenho so do retangulo que mudou (recorte na Tela), 5 temas (Iniciar > Tema, gravado em /home/live/.rdesk-tema), 4 areas de trabalho (Ctrl+Alt+1..4; Alt+Shift+1..4 move a janela).
8. [feito, patch 71] rx (C/Openbox) DESCONTINUADO: greeter e `startx` abrem so o RDesk; rx so entra como fallback se `rdesk` faltar na imagem. Pendente p/ remover o rx de vez: portar Instalador e Configuracoes (apps C clientes do rxserver) e mover a foto do fundo (`uland::foto`, hoje dentro do rx.elf).
9. [feito, patch 72] Area de trabalho estilo Windows 7 (sem Aero): fundo azul, 4 icones (Terminal, Arquivos, Notas, Calculadora), clique seleciona e duplo clique abre. Proximo: barra de tarefas Win7 (40 px, orbe Iniciar, bandeja), depois janelas/menu Iniciar.
