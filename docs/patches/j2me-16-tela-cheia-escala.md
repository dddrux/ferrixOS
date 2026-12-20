# 16 — j2me/gba em 16:9 (canvas de verdade) e janela normal
**Pedido:** em tela cheia o jogo roda em 16:9 de verdade (sem esticar o Java); fora da tela cheia fica normal (240x320).
**j2me tela cheia (`j2me JAR`):** canvas padrão 568x320 (16:9), `-t` sobrescreve; o quadro é desenhado na maior área 16:9 da tela (mesma proporção, sem distorção).
**j2me janela do rdesk (`-w`):** `app-j2me` pede o tamanho por `/tmp/j2me.size` (`[u32 w][u32 h]`): janela >= 90% da largura e 75% da altura da tela -> 568x320, senão 240x320. O `j2me` consulta o arquivo a cada passo e chama `Midlet::redimensionar` (recria `vm.tela` e chama `sizeChanged(w,h)` do jogo). Janela pequena: quadro 1:1 centralizado; janela grande: quadro 16:9 escalado (`Tela::copiar_esc`, novo) na maior área 16:9.
**Protocolo de `/tmp/j2me.fb`:** agora `[u32 contador][u32 w][u32 h][w*h pixels]` (contador por último); o app lê w/h do cabeçalho.
**GBA tela cheia:** a resolução do GBA é fixa (240x160), então continua esticado para 16:9 (`pkg/gba/frontend`).
**Risco:** o jogo precisa ler `getWidth/getHeight` de novo ou tratar `sizeChanged`; se não tratar, o canvas maior pode aparecer com o conteúdo num canto (testar Bounce Tales no 2133). Janela grande redesenha mais pixels por quadro.
**Testado:** `cargo test -p j2me` (54 ok); lógica da escala em PC; frontends gba/j2me passam no type-check (só falta o target i686). **Não testado:** app-j2me, libferrix/tela.rs (código x86) e hardware.
**Reverter:** restaurar os arquivos anteriores de pkg/j2me, pkg/gba/frontend, pkg/app-j2me e libferrix/tela.rs.
