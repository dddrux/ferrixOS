# 100 — Area de trabalho so com a Lixeira + Iniciar > botao direito > "Enviar para a area de trabalho"
- 1a vez (sem `/home/live/.rdesk-desktop`): nenhum atalho padrao no Desktop, so a Lixeira; marca `4`. Homes antigos (marcas 1..3) mantem os atalhos que ja tem.
- Menu Iniciar: botao direito num app abre um popup "Enviar para a area de trabalho"; clicar nele copia o `.desktop` de `/home/live/.apps` para `/home/live/Desktop` e recarrega os icones (sobrescreve se ja existir). Clicar fora fecha so o popup; botao direito fora de um app tambem fecha.
- Codigo: `rdesk` (`Est.ctx`, `popup`, `enviar_desktop`, evento 0x111). O popup so vale para apps (nao para Pasta pessoal/Desligar etc.).
## Testar
`make run` com home novo: Desktop so com a Lixeira; Iniciar > botao direito em Notas > Enviar; o icone aparece. cargo check do rdesk ok com cfg trocado; nao compilado em i686. (VIS)
