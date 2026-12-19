# 77 — rdesk: visualizador de fotos (pkg/app-fotos)
- App `Fotos` (Iniciar > Fotos, Ctrl+Alt+P, icone `Fotos.desktop` na area de trabalho, ou duplo clique numa imagem no Arquivos). Navega pelas imagens da pasta (ordem alfabetica, ate 48).
- Teclas: esq/dir, PgUp/PgDn, espaco, Backspace, Home/End = trocar; +/- zoom (ajustar, 100, 200, 400%); 0 ajustar; 1 = 100%; cima/baixo e Shift+esq/dir rolam. Mouse: 1/3 esquerdo/direito = anterior/proxima, meio = ajustar/100%, roda = zoom.
- Decodificador sem alloc em `libferrix/src/imagem.rs` (testado no PC; 6 testes, JPEG comparado com o PIL em `userland/wall.jpg`): **JPEG baseline** (1 ou 3 componentes, subamostragem ate 2x2, restart), **BMP** 24/32 bits, **PPM/PGM** (P6/P5). Nao ha PNG nem JPEG progressivo (mostra aviso).
- Limites: 8 MP por imagem (MAXPIX), arquivo ate 24 MiB. Pixels em `mmap` anonimo, liberado ao trocar de foto/fechar (Drop).
- Novos: `sys::{munmap, ler_tudo}`, `Efeito::AbrirFoto`, `imagem::{eh_imagem, ajustar}`, `Fotos.desktop` (a marca `/home/live/.rdesk-desktop` '1' do patch 76 vira '2' e so acrescenta o Fotos).
## Riscos
- NAO testado no Ferrix/QEMU nem compilado em i686 (so cargo check no host + `cargo test -p libferrix`: 27 testes).
- JPEG usa upsampling por vizinho mais proximo (bordas de cor ligeiramente mais duras que o libjpeg) e IDCT inteiro; ~1 s para 1280x720 no C7 e estimativa, nao medido.
- Ampliar so redimensiona por vizinho mais proximo (sem suavizacao).
