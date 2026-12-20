# j2me-17 — desempenho (alvo: HP 2133, igual ao GBA)
- `vm.rs`: `Oc` usa `Rc<str>` (antes cada invoke/getfield/new/ldc clonava 1-3 `String`); cache de resolução por ponteiro do pool: `cache_inv` (método virtual/estático -> alvo+nº args), `cache_cls`, `cache_slot` (getfield/putfield), `cache_est` (get/putstatic). `invocar` sem `split_off`/`params()` (novo `nparams`, sem alocar).
- `host.rs`: quadro alvo 50 ms (20 fps) -> 16 ms (`QUADRO_MS`; se a VM demorar mais, não dorme); imagem de trabalho da barra de softkeys reaproveitada (antes `px.to_vec()` por quadro).
- `frontend`: tabela de colunas e linha de escala em cache (antes `Vec` novo por quadro); `get_unchecked` no laço de escala; cópia direta se largura igual.
- `Cargo.toml` (raiz): `opt-level = 3` só para `j2me` e `j2me-fe` (global continua "s").
- Medido no PC (release, `fat(12)`+`objeto` x100000): 417 ms -> 208 ms. `cargo test -p j2me`: 54 ok. Frontend: só type-check (sem target i686 aqui). **Não testado no 2133.**
- Reverter: restaurar vm.rs, host.rs, frontend/src/main.rs e o fim do Cargo.toml.
## Parte 2
- `vm.rs`: `Vec` de locais/pilha dos frames são reciclados (`vpool`) em vez de alocar 2 por chamada.
- `grafico.rs`: `draw_regiao` (sprites) calcula o clip uma vez e escreve direto no buffer (sem `put` por pixel); `fill_rect` preenche por fatia de linha.
- Testes: 54 ok. Microbench no PC não mudou (203 ms; o alocador do PC já é rápido); o ganho esperado é no alocador do Ferrix e nos jogos com muitos sprites. Não medido no 2133.
## Parte 3
- `grafico.rs`: `draw_texto` e `draw_rgb` calculam o clip uma vez (`limites`) e escrevem direto no buffer (sem `put` por pixel).
- `vm.rs`: caches para `ldc` de String (`cache_str`), `new` (via `cls_rc`) e `checkcast/instanceof` (`cache_sub`), que antes buscavam por texto a cada execução.
- Testes: 54 ok. Não medido no 2133.
## Parte 4
- `frontend/src/main.rs` (tela cheia): guarda o quadro anterior da origem (`ant`) e só escala/escreve no framebuffer as linhas que mudaram (menus, telas paradas e fundos fixos quase não escrevem na memória de vídeo). Primeiro quadro e troca de tamanho forçam repintura total.
- Só type-check (sem target i686). Não medido no 2133.
## Parte 5 — LittleBigCity (extras/lbc.jar)
- Faltava `java/lang/Runtime` (getRuntime/freeMemory/totalMemory/gc): o jogo caía com `NaoAchada(java/lang/Runtime)` no quadro ~346. Adicionado em `vm.rs`/`nativos.rs`.
- `Graphics.drawImage(Image,int,int,int)` em MIDP 2.0 devolve `void`; só existia a versão `boolean`, então as chamadas eram ignoradas (cidade/sprites sumiam). Adicionada a versão `V` (`lcdui.rs`). Vale para qualquer jogo MIDP 2.
- O jogo desenha sempre em 320x240 (ignora getWidth/getHeight): `host.rs` tem a tabela `FIXOS` (MIDlet-Name -> tamanho) e ignora o redimensionamento do rdesk para ele. Frontend em tela cheia agora mantém a proporção do canvas (320x240 fica 4:3, 568x320 continua ~16:9).
- `examples/rodar.rs`: env `SIZE=LARGxALT`.
- Verificado no PC (headless): abertura, "Do you want sound?", título, tutorial e mapa da cidade renderizam, 2500 quadros sem erro. Não testado no 2133 nem na janela do rdesk (a janela é 240x320; o quadro 320x240 pode precisar de ajuste no app-j2me).
