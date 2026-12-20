# j2me-12 — Arquivos: "Abrir com" (botao direito)
## O que mudou
- Botao direito num arquivo do Arquivos abre um popup **Abrir com**: `Abrir (padrao)`, `Notas (texto)`, `Fotos`, `GBA`, `J2ME`. Clique no item abre; clique fora ou Esc fecha; roda do mouse tambem fecha. Pasta e area vazia nao abrem popup. A linha do arquivo fica realcada enquanto o popup esta aberto.
- `Aplicativo::clique_direito` (novo, padrao = nada) e `Efeito::AbrirCom(app, caminho)` (0 Notas, 1 Fotos, 2 GBA, 3 J2ME) em `libferrix/app.rs`. `rdesk` entrega o botao direito ao app sob o mouse (se nao houver menu Iniciar aberto) e `aplicar` abre: Notas/Fotos como antes; GBA/J2ME rodam `gba CAMINHO` / `j2me CAMINHO` em tela cheia (mesmo caminho do duplo clique).
- Padrao (duplo clique ou "Abrir (padrao)"): `.gba`/`.jar` = emulador, imagem = Fotos, resto = Notas (inalterado, agora em `Arquivos::padrao`).
- Correcao: nomes no Arquivos eram cortados em 28 bytes, entao arquivos de `extras/` com nome longo (ex.: `Sonic_The_Hedgehog_-_Genesis_USA.gba`) nao abriam (caminho errado). Buffer passou para 64 (o HOME aceita ate 63).
## Testar
`cargo test -q -p app-arquivos -p libferrix` (passam; novos: `nome_longo_inteiro`, `popup_cabe_e_acerta`). `./teste.sh`: Arquivos > extras > botao direito num `.gba`/`.jar`. (VIS)
## Limites
Nao compilado em i686 nem rodado no QEMU (cargo check no PC com cfg trocado em copia). Nao ha "Sempre abrir com" (associacao gravada) nem lista de apps instalados: os 4 destinos sao fixos. Caminho com espaco nao funciona nos emuladores.
