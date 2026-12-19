# 99 — GBA: janela no rdesk + duplo clique numa .gba roda o emulador
Causa do "nao pega": `GBA.desktop` rodava `gba` sem ROM (so imprime o uso; o shell captura a saida) e nada abria.
- `pkg/app-gba` (novo, tipo 8): janela preta com o console (GBA 128 px no oxygen.dat) e "Abrir ROM..." (clique ou tecla O) que abre o Arquivos. `Exec=rdesk:gba` (e `Exec=gba` de atalhos antigos) abre essa janela.
- Duplo clique numa `.gba` no Arquivos -> `Efeito::AbrirRom` -> rdesk roda `gba CAMINHO` em tela cheia via `sys::shell` (o rdesk fica parado ate o jogo sair, Esc), depois redesenha tudo e descarta as teclas do jogo (`DRENAR`).
- Arquivos: `Cargo.toml`, `pkg/rdesk/Cargo.toml`, `libferrix/{app,desktop}.rs`, `app-arquivos`, `tools/mkoxygen.py` (GBA 128/48/32), `userland/oxygen.dat`.
## Limites
Caminho com espaco nao funciona (o shell separa por espaco). Erro do gba ao carregar a ROM nao aparece na tela. O jogo nao roda dentro da janela, e sim em tela cheia. `/home/live/gba` precisa existir (Makefile `run` ja coloca). cargo check do rdesk ok com cfg trocado; testes do libferrix passam; nao compilado em i686. (VIS)
