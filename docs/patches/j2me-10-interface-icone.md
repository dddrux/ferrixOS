# j2me-10 — Interface do J2ME no rdesk (.desktop + icone Java arredondado)
## O que mudou
- `pkg/app-j2me` (novo, tipo 9): mesma janela do GBA (`app-gba`), com o icone Java no centro e "Abrir JAR..." (clique ou tecla O) que abre o Arquivos. Duplo clique numa `.jar` la roda `j2me CAMINHO` em tela cheia (`Efeito::AbrirRom`, ja existente).
- `tools/j2me.png`: logo Java do PNG enviado, recortado quadrado e com cantos arredondados (alfa suavizado). Nova entrada `J2ME` (id 26, 128/48/32 px) em `tools/mkoxygen.py`; `userland/oxygen.dat` atualizado com `tools/addicone.py J2ME j2me.png 128 48 32`. `oxygen_ids.rs`: `J2ME = 26`, `N_ICONES = 27`.
- `libferrix::desktop`: `J2ME.desktop` (`Exec=rdesk:j2me`, `Icon=j2me`), `Icon=j2me|java|java-me` vira o icone novo, `rdesk:j2me`/`j2me` abre o app tipo 9, teste `atalho_j2me`.
- `rdesk`: `App::J2me`, icone na barra de tarefas, `J2ME.desktop` em `/home/live/.apps` (tambem acrescentado em home antigo). Na area de trabalho: Iniciar > botao direito > Enviar para a area de trabalho.
- `pkg/j2me/rootfs/usr/share/icons/hicolor/{48x48,256x256}/apps/j2me.png` (icone do `j2me.desktop` do pacote).
## Testar
`cargo test -q -p libferrix` (35 passam). `cargo check` de rdesk/app-j2me ok no PC (cfg x86 trocado em copia). `make run`: Iniciar > J2ME; Abrir JAR...; duplo clique numa `.jar`. (VIS)
## Limites
Nao compilado em i686 nem rodado no QEMU. Caminho com espaco nao funciona (como no GBA).
