# j2me-11 — `extras/` aparece no Arquivos no teste
- `tools/home.py extras PASTA`: copia a pasta para `/home/live/extras` na imagem. Nomes saneados (espaco, parenteses e colchetes viram `_`, ate 63 bytes, extensao mantida) porque o HOME limita o nome a 63 bytes e o shell separa caminhos por espaco; o mapeamento e impresso.
- `Makefile` (`run`): apos colocar os programas, roda `home.py extras extras` se a pasta existir. `teste.sh` usa `make run`, entao vale para os dois.
- Ex.: `Bounce Tales [240x320] (...).jar` -> `Bounce_Tales_240x320_Nokia_2700_Classic_andrew-lviv.net.jar`; duplo clique abre no j2me/gba.
## Testar
`./teste.sh` e abrir Arquivos > extras. Testado no PC com imagem HOME sintetica (listar/extrair, 2 rodadas sem duplicar).
