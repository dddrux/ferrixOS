# 69 - apps separados do desktop, sem C
**Mudou:** removido todo o codigo em C (rx, mgba, tinygl, libgl, pacotes) e as ROMs. O emulador GBA continua em Rust (`pkg/gba` + `pkg/gba/frontend`; `make gba-bin` compila o `gba-fe`).
Terminal, Arquivos, Notas, Calculadora e Ajustes sairam do `rdesk` e viraram crates (`pkg/app-*`). Cada um tem a logica pura (testada no PC) e implementa `libferrix::app::Aplicativo` (titulo, tamanho, desenhar, tecla, clique, roda). O `rdesk` so cuida de janelas/painel/menu e aplica o `Efeito` devolvido (abrir Notas, trocar papel de parede).
Novos atalhos: Ctrl+Alt+F Arquivos, N Notas, C Calculadora, A Ajustes (T Terminal). A janela de teste ("Info") foi removida.
**Testes:** `cargo test -q -p libferrix -p app-arquivos -p app-terminal -p app-notas -p app-calculadora -p app-ajustes`.
**Limite:** continua um unico processo (sem compositor/IPC); apps em processos separados exigem um servidor de janelas.
