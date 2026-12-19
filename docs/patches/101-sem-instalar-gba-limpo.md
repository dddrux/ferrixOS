# 101 - sem "Instalar Ferrix" no sistema instalado; GBA sem textos
**Mudou:** `rdesk` apaga `Instalar Ferrix.desktop` (Iniciar e area de trabalho) quando nao e sessao live (`sys::instalador(2,0,0) != 1`), inclusive no HOME clonado pelo instalador; nao recria o atalho fora do live. Janela do GBA sem "Nenhuma ROM carregada" e sem a dica de abrir .gba (so barra "Abrir ROM..." + icone).
**Testado:** `cargo check -p app-gba`. **Nao testado:** rdesk/kernel (nao compilam no ambiente do Claude); instalar de fato num disco.
