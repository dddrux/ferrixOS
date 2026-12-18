# 40 — Botão direito na barra de tarefas (g02)
**O que mudou:** clique direito na barra (parte de baixo) abre menu com "Gerenciador de Tarefas" (abre ou foca o já aberto). Fecha o controle de volume se estiver aberto.
**Arquivos:** pkg/openbox/src/entrada.c
**Testar:** `make userland && make run`; botão direito na barra, em vários pontos (perto do relógio/volume/borda direita). rx compila; **(VIS) no app.**
