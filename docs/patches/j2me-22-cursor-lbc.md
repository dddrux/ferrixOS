# j2me-22 — cursor do mouse na tela cheia (+ diagnostico do pause do LBC)
- `frontend/src/main.rs` `mostrar`: desenha uma seta (preta com miolo branco) sobre uma copia do quadro na posicao do mouse (so se ha mouse). NAO compilado/testado (so o PC, sem o nightly i686).
## Pause do Little Big City — NAO corrigido
- No PC (harness `testes_rodar`): depois do splash+loading o jogo abre sozinho o menu RESUME/EXIT/OPTIONS. Tocar em RESUME no harness nao saiu do menu (toque pode ter errado o botao).
- Descartado: `Displayable.isShown` (forcar true nao muda), o host nunca chama pauseApp/hideNotify. A causa esta no jogo (classes `j.class`/`GloftLBCE`) — proximo passo: rastrear quem chama o menu.
