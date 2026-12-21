# j2me-21 — Diamond Rush e Little Big City jogaveis
- `host.rs` `FIXOS`: Diamond Rush fixo em 320x240 (antes o canvas 568x320 deixava o jogo num canto); Little Big City fixo em 240x320 (o nome na tabela nao batia: "Little Big City").
- LBC desenha tudo girado 90 graus horario: o host gira o quadro de volta (anti-horario, mostra 320x240) e mapeia o toque de volta ao canvas. `midlet.rs`: `tela_dim()`.
- Log de saida lista ate 25 metodos de API ignorados. `testes_rodar.rs`: harness de PC (`RODAR="jar w h quadros" cargo test -p j2me testes_rodar -- --ignored`).
## Nao feito / nao testado
- Cursor do mouse invisivel no j2me tela cheia (frontend/main.rs, `mostrar`): NAO corrigido.
- Toque dentro da janela do rdesk (-w) continua sem suporte. Binario i686 nao recompilado; cargo test nao rodado.
