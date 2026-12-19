# 83 — Todos os icones trocados pelo tema Oxygen (KDE)
**Data:** 2026-12-19 · **Zip:** patch-83.zip

## Problema
Os icones eram desenhados a mao por retangulos (`arte()` no rdesk, barras do Wi-Fi, alto-falante, glifos dos botoes da janela, botao Iniciar liso, "/" e "[..]" no gerenciador de arquivos) mais bitmaps BeOS antigos (`icons.bin`, `icons32.bin`, `dm_icons.dat`, nao usados pelo Rust). Pedido: remover tudo e usar o tema https://github.com/KDE/oxygen-icons/.
## Solucao — como funciona
- `tools/mkoxygen.py <pasta do oxygen-icons>` le os PNG do Oxygen (16/22/32/48 px), quantiza cada um (paleta de ate 256 cores ARGB, indice 0 = transparente) e gera: `userland/oxygen.dat` (~63 KiB, 28 imagens), `userland/dm_icons.dat` (tela de login, layout identico ao anterior) e `pkg/libferrix/src/oxygen_ids.rs` (consts `TERMINAL`, `PASTA`...). Para trocar/adicionar icone: edite a tabela `ICONS` e rode de novo.
- Formato de `oxygen.dat`: `"OXY1"`, n:u16, n x {id:u8, lado:u8, ncor:u16, desl:u32}, blobs (paleta + indices). Leitor puro e testado: `libferrix::icones` (`achar(id, lado)` usa o tamanho exato ou o mais proximo; `sobre()` mistura com alfa).
- `Tela::icone(id, lado, x, y)` desenha com transparencia (respeita o recorte).
- rdesk: area de trabalho e arrasto 48 px (rotulo desceu 3 px); barra de tarefas 32 px; botao Iniciar e botoes da janela (min/max/fechar) ficaram como antes (desenhados, a pedido do usuario); bandeja 22 px (Wi-Fi: conectado/buscando/desligado; volume: alto/medio/baixo/mudo); `arte()` foi apagada.
- `Icon=` dos `.desktop` agora vira o id do Oxygen (`desktop::icone_idx`; aceita nomes curtos do Ferrix e do tema; desconhecido = engrenagem generica). Foto passou de 8 para 6 (so interno, nada em disco guarda o numero).
- Arquivos: pasta/arquivo 16 px em cada linha e icone "subir" no lugar de `[..]`.
- Removidos: `tools/mkicons.py`, `userland/icons.bin`, `userland/icons32.bin`, `userland/dm_icons.bin` (dados novos usam extensao `.dat` porque tools/patch.py ignora `*.bin`) (BeOS; ja listados em REMOVIDOS.txt).
## Licenca
Oxygen e LGPL-3.0-ou-posterior (copyright dos autores do Oxygen). Texto em `userland/OXYGEN-COPYING.txt`; fonte: github.com/KDE/oxygen-icons, commit f241d6f. Os icones estao embutidos em `oxygen.dat` (obra derivada: reduzida/quantizada); redistribuir o Ferrix com eles exige manter essa licenca.
## Arquivos
pkg/libferrix/src/{icones.rs,oxygen_ids.rs,lib.rs,tela.rs,desktop.rs} · pkg/rdesk/src/main.rs · pkg/app-arquivos/src/lib.rs · pkg/lightdm/src/dm.rs (so comentario) · userland/{oxygen.dat,dm_icons.dat,OXYGEN-COPYING.txt} · tools/mkoxygen.py
## Como testar
`cargo test -q -p libferrix` (inclui: todos os 18 ids existem, tamanhos, alfa). `make` e abrir o rdesk: desktop, barra, bandeja, botoes de janela, Arquivos, tela de login.
## Testado de fato
Testes do libferrix passam. Todo o codigo x86 (rdesk, apps, tela) foi type-checado no host (cfg trocado), sem erros/avisos. NAO compilado em i686, nao visto na tela, e o lightdm (no kernel) nao foi recompilado (so os dados mudaram, mesmo layout/tamanho).
## Riscos e limites
Imagem final cresce ~69 KiB (pacote de dados limitado a 448 KiB: confira `make`). Quantizacao em 256 cores pode mostrar leve banding em degrades. Menu Iniciar continua so com texto.
## Como reverter
Restaurar os arquivos do patch anterior (e `icons*.bin` se quiser o BeOS).

## Atualizacao (patch 85)
Botao Iniciar = logo radioativo do Ferrix (`tools/iniciar-ferrix.png`, 128 px com alfa; `mkoxygen.py` aceita fontes `@arquivo.png` em `tools/`), 32 px, com realce no hover/menu aberto. Unico icone do pacote que nao e do Oxygen. Terminal sem a mensagem inicial (patch 84).
