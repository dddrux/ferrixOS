# 44 — GBA como aplicativo (estilo mGBA)
**Mudou:** removido o submenu "GBA > Sonic Advance / Sonic Advance 2". Agora "GBA" no menu Iniciar abre a janela GBA **vazia (tela preta)** com o botão "Abrir ROM...", que abre o Arquivos; dois cliques numa `.gba` carrega a ROM na mesma janela (se já houver ROM rodando, troca). Ao terminar/cair, a janela volta à tela preta (demos 3D continuam fechando a janela). `gba_load()` unifica menu, "Abrir com" e demos 3D; troca de ROM usa espera limitada (~2 s, kill -9 após 1 s).
**Arquivos:** pkg/openbox/src/{janelas,gerente,entrada,desenho,wallpaper,cliques}.c · pkg/arquivos/src/abrircom.c
**Não mudou:** os arquivos sonic*.gba ainda existem no pacote/PREFETCH (kernel/src/vfs.rs); só não há mais atalho.
**Testar:** `make userland && make run`; Iniciar > GBA; Abrir ROM...; duas vezes numa .gba; abrir outra ROM com a primeira rodando; fechar. rx compila; **(VIS) no app.**
