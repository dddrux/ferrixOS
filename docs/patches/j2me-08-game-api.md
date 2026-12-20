# j2me-08 — Game API: GameCanvas, Layer, Sprite, TiledLayer, LayerManager
**Data:** 2026-12-19 · **Zip:** patch-j2me8.zip · **Plano:** porte J2ME (serie em `j2me-03-java-util.md`)

## Problema
Quase todo jogo MIDP usa `javax.microedition.lcdui.game` (sprites, mapas de tiles, loop com `getKeyStates`). Nao existia.
## Solução — como funciona
- `jogo.rs`: natives das 5 classes. Estado nos **campos do objeto** (indices no cabecalho do arquivo; padroes em `vm.rs`), pixels em `vm.imagens`. Desenho = `grafico::draw_regiao` (8 transformacoes, alfa, clip, translate).
- `Layer`: `setPosition move getX/Y/Width/Height setVisible isVisible`.
- `Sprite`: 3 construtores, quadros e `setFrameSequence`, `defineReferencePixel/setRefPixelPosition/getRefPixelX/Y`, `setTransform` (o pixel de referencia fica parado no painter), `setImage` (preserva a referencia; se o tamanho do quadro muda, referencia e retangulo de colisao voltam ao padrao), `defineCollisionRectangle`, `collidesWith(Sprite|TiledLayer|Image, pixelLevel)` (pixel opaco = alfa != 0), `paint`.
- `TiledLayer`: `setCell getCell fillCells setStaticTileSet createAnimatedTile setAnimatedTile getAnimatedTile getCellWidth/Height getColumns getRows paint` (so pinta as celulas dentro do clip).
- `LayerManager`: `append insert remove getSize getLayerAt setViewWindow paint(g,x,y)`; indice 0 = topo; camada repetida e movida, nao duplicada. `paint` translada, recorta pela janela e restaura translate/clip.
- `GameCanvas(boolean)`: `getGraphics` (buffer fora da tela, branco, do tamanho da tela), `flushGraphics()/(x,y,w,h)` (marca `sujo`; o host chama `paint`, que copia o buffer), `getKeyStates` (bits `1<<gameAction`, com latch). `suppressKeyEvents` = true => `keyPressed/Released/Repeated` nao sao chamados. Teclas alimentam o estado em `Midlet::tecla_*` (`vm.ks`).
## Arquivos
`pkg/j2me/src/{jogo.rs,testes_jogo.rs,lib.rs,lcdui.rs,vm.rs,midlet.rs}`.
## Como testar
`make j2me-test` (49 testes). Os 6 novos chamam as natives direto (sem bytecode): quadros/sequencia, as 8 transformacoes comparadas com o rasterizador + referencia imovel, colisao (retangulo, pixel, Image, TiledLayer), TiledLayer (celulas, animados, clip), LayerManager (ordem, janela, restauracao de estado), GameCanvas (buffer, flush, latch de teclas).
## Testado de fato
No PC: 49/49, `cargo build -p j2me` sem warnings. **Nao** testado: jogo real (.jar com GameCanvas), desempenho no 2133, integracao no rdesk.
## Riscos e limites
- `LayerManager.paint` so pinta `Sprite`/`TiledLayer` (e subclasses que **nao** sobrescrevem `paint`); `Layer` subclassada direto no Java e `paint` sobrescrito em subclasse de Sprite sao ignorados (chamar bytecode de dentro de uma native reentraria no interpretador).
- Sem `Sprite.setFrameSequence` com copia defensiva (o array fica compartilhado), sem `Sprite(Sprite)` clonando a sequencia.
- `flushGraphics(x,y,w,h)` copia o buffer inteiro. O buffer nao acompanha mudanca de tamanho da tela depois de criado.
- `getKeyStates` usa o mapa fixo de `lcdui::acao_de_tecla` (2/4/6/8/5, setas, 1/3/7/9 = A..D).
## Como reverter
Remover `jogo.rs`, `testes_jogo.rs`, as linhas `mod` em `lib.rs`, o braco `_ => crate::jogo::procurar` (voltar a `recursos::procurar`) e os `pub(crate)` em `lcdui.rs`, as 5 classes de `BUILTIN`/`padrao` e o campo `ks` em `vm.rs`, e as chamadas `jogo::` em `midlet.rs`.
