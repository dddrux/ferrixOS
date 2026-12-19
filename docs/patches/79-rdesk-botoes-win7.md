# 79 — rdesk: botoes de legenda estilo Windows 7
- Grupo unico de 3 botoes colado no topo, a 5 px da borda direita (26 + 26 + 40 px, 18 de altura), cantos de baixo arredondados nas pontas, vidro com brilho na metade de cima; fechar vermelho brilhante (mais apagado sem foco). Geometria pura em `libferrix::janelas::botao` (usada no desenho e no clique; teste atualizado).
- Icones: minimizar = barra grossa embaixo; maximizar = janela com topo grosso (restaurar = duas janelas sobrepostas); fechar = X em negrito; brancos com sombra escura.
- Hover agora nos 3 botoes e redesenha so o retangulo do botao (antes a janela inteira).
## Riscos
- Nao visto em tela nem compilado em i686 (cargo check no host + 27 testes do libferrix). Cores em `botao_vidro()` (rdesk/src/main.rs).
