# 76 — rdesk: atalhos .desktop reais, Lixeira, selecao translucida, janelas de vidro
- Icones da area de trabalho = arquivos `*.desktop` em `/home/live/Desktop` (freedesktop: `Name=`, `Exec=`, `Icon=`, `Hidden=true` ignora). `Exec=rdesk:terminal|arquivos|notas|calculadora|ajustes` abre app embutido; outro `Exec=` roda no shell do kernel (syscall 503). Na 1a vez os 5 atalhos padrao sao criados (marca `/home/live/.rdesk-desktop`: se voce apagar um, ele nao volta). Logica pura em `libferrix/src/desktop.rs` (6 testes).
- Lixeira fixa no canto inferior direito (`/home/live/.Trash`): arraste atalhos ate ela (ou Delete) = rename; duplo clique abre o Arquivos nela; Delete com a Lixeira selecionada esvazia; R restaura tudo. Icone muda cheia/vazia.
- Retangulo de selecao translucido (arrastar no fundo), multi-selecao; so redesenha area velha+nova.
- Janelas: titulo, botoes e bordas em vidro (mesmo `degrade_alfa` da barra, brilho no topo, borda clara). Conteudo continua opaco.
- sys: `mkdir`, `renomear`, `apagar`. `Arquivos::em(pasta)`.
## Riscos
- NAO testado no Ferrix/QEMU; i686 nao compila aqui (so cargo check no host + `cargo test -p libferrix`). Depende de mkdir/rename/unlink do vfs em /home (syscalls 39/38/10).
- Borda visivel continua 2 px (area cliente dos apps e fixa); o vidro aparece mais na barra de titulo.
- Lixeira nao guarda arquivos do Arquivos app, so atalhos da area de trabalho.
