# 108 — Arquivos estilo Nautilus + rdesk sem Terminal no boot
## Mudou
- rdesk nao abre mais o Terminal ao iniciar (so Ctrl+Alt+T / Iniciar). Esc agora chega ao Arquivos.
- Arquivos reescrito: DUPLO clique abre (600 ms), clique seleciona (Ctrl alterna, Shift faixa), menu de botao direito (Abrir, Abrir com, Recortar, Copiar, Colar, Renomear, Lixeira, Apagar de vez, Nova pasta/arquivo, Selecionar tudo, Ocultos, Atualizar, Esvaziar Lixeira).
- Grade/lista, barra lateral (Lugares + /mnt), historico voltar/avancar, caminho clicavel (Ctrl+L digita), 256 itens, ordenacao, tamanho/tipo, status, rolagem.
- Atalhos: Enter, F2, Del, Shift+Del (confirma Enter/Esc), F5, Ctrl+C/X/V/A/H/L, Ctrl+Shift+N, Ctrl+1/2, Ctrl+Setas, Backspace, digitar = ir ao item.
- Copiar/colar/mover recursivo em blocos de 8 KiB; conflito vira "nome (copia)"; entre volumes = copiar+apagar; nunca pasta dentro de si.
- libferrix: `sys::{rmdir,tamanho,ms,copiar}`, `Aplicativo::clique_mod` (Shift/Ctrl).
## Testado
`cargo test -p app-arquivos` (12, incl. copia/mover/apagar contra std::fs) e `-p libferrix` (35). UI type-checada no PC com libferrix real (asm removido).
## NAO testado
Kernel/rdesk nao compilados aqui; visual e syscall 403 so no QEMU/HP 2133. Sem progresso/cancelar em copias grandes; sem arrastar e soltar.
