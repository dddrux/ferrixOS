# 97 — Fotos abre vazio e ganha barra de ferramentas (estilo IrfanView)
- Iniciar > Fotos / `Fotos.desktop` abre a janela **sem imagem** (so a barra). Duplo clique numa imagem no Arquivos carrega no Fotos vazio ja aberto (senao abre outro).
- Barra de 30 px, tema escuro, icones Oxygen 22 px (`tools/oxy/*.png`, ids 20..25): Abrir (abre o Arquivos; tecla O), anterior, proxima, contador `i/n`, zoom +, zoom -, ajustar. Botoes sem uso ficam esmaecidos. Sem menu, sem cortar/copiar/colar/desfazer/salvar/apagar/ferramentas.
- Novo `Efeito::AbrirArquivos`; `Fotos::{novo, esta_vazio}`. Barra de status mantida.
## Testar
`cargo test -q -p libferrix` (33 ok). app-fotos e rdesk passam no cargo check do host com cfg trocado; nao compilados em i686. `make` e abrir o Fotos. (VIS)
