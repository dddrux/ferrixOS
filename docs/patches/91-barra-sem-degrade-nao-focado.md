# 91 — Barra de tarefas: apps nao focados sem fundo
**Data:** 2026-12-19

`painel()` em `pkg/rdesk/src/main.rs` desenhava um degrade de vidro e uma borda nos botoes de janelas visiveis mas nao focadas. Agora so o botao focado tem degrade e borda; o nao focado fica apenas com o icone. Janela minimizada continua com o retangulo escuro (para distinguir de nao focada).

NAO compilado aqui (rdesk e i686/no_std): confira com `./teste.sh`.
