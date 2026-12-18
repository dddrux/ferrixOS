# 61 — HP 2133 lento: vsync so em area grande
**Zip:** patch-61.zip
## Causa
Sem 2 paginas (`fon` falso, caso do HP 2133), `render()` chamava `FBIO_WAITFORVSYNC` em TODO redesenho (mouse, hover, texto). `fb::wait_vsync` dorme ate ~2,5 ms antes da borda e depois gira em `inb(0x3DA)` sem ceder a CPU; essa porta e lenta no VIA, entao cada redesenho gastava ms de CPU e a interface ficava pesada.
## Solucao
`wallpaper.c`: so espera o vsync se a area suja > 1/8 da tela (mover janela, abrir/fechar, menus grandes), onde o tearing e visivel. Cursor, hover, digitacao e barra nao esperam.
## Ajuste
Se ainda houver tearing em janelas menores, baixar o divisor (`W*H/8` -> `/16`); se ainda pesar, subir (`/4`).
## Como reverter
Voltar a linha `if(!fon)S3(54,vfd,0x40044620,0);`.
