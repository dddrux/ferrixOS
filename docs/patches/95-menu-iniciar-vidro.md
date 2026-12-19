# 95 — Menu Iniciar translucido (mesmo vidro da barra e das janelas)
`rdesk::menu`, `realce` e o submenu usam `degrade_alfa` (borda ~80%, corpo ~65%, realce ~80%, botoes ~60%) em vez de `rect`/`degrade` opacos; texto e icones inalterados.
Testar: `make` e abrir o Iniciar sobre o wallpaper/janelas. Compila? rdesk nao compilado em i686 (sem target aqui). (VIS)
