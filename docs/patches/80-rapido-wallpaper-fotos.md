# 80 — rdesk: trocar wallpaper e abrir foto bem mais rapido
## Causa
- Wallpaper: `carregar_fundo` lia o `.ppm` em fluxo, ~1 leitura (de DISCO, arquivo ainda sem cache) por linha da imagem + 1 por byte do cabecalho, e refazia tudo a cada troca.
- Fotos: decodificador JPEG lia bit a bit (chamada por bit, ate 16 por simbolo Huffman), IDCT densa em todo bloco e 2 divisoes por pixel.
## Mudou
- `pkg/rdesk/src/main.rs`: `carregar_fundo(t, k)` le o arquivo inteiro (`sys::ler_tudo`, leitura grande = fica em cache no VFS), converte sem divisao por pixel e **guarda o resultado de cada papel** (`FCACHE`); voltar a um papel ja visto = trocar ponteiro. Cabecalho P6 agora aceita comentarios `#`.
- `pkg/libferrix/src/imagem.rs`: Huffman com tabela de 9 bits + acumulador de 32 bits; IDCT com atalho so-DC e pula linhas zeradas; amostragem de croma por deslocamento. **Saida identica** a anterior (comparada pixel a pixel em 11 JPEGs: 4:4:4/4:2:2/4:2:0, cinza, restart, tamanho impar) e ~1,5-1,8x mais rapido no PC.
## Foto grande: decodificacao reduzida (1/2, 1/4, 1/8)
- `imagem::decodificar_esc(d, out, den)` (so JPEG): IDCT reduzida de 4x4/2x2/1x1 com os coeficientes de baixa frequencia (`idct_n`, tabelas `TR`). No PC: 4000x3000 = 130 ms cheio, 49 ms a 1/2, 23 ms a 1/4. Erro medio vs. `reduce` do PIL: 1 a 5 niveis (de 255).
- `Fotos`: so reduz quando sobra resolucao (resultado ainda >= 1280x720); ao dar zoom (+, 1, clique no meio) decodifica de novo no tamanho real, mantendo zoom/posicao. Barra de status mostra tamanho e % da foto ORIGINAL. Fotos maiores que 8 MP agora abrem (reduzidas) em vez de dar "grande demais"; so nao ampliam alem do reduzido.
- `MAXJPEG` (120 MP) = limite so do cabecalho JPEG; quem decodifica confere o tamanho de saida.
## Riscos
- Cache de wallpaper: ate 4 buffers do tamanho da tela (4 B/pixel cada; 800x480 = 1,5 MB cada). A 1a troca para cada papel ainda le o arquivo do disco 1x.
- A 1a vez que se amplia uma foto reduzida ha uma 2a decodificacao (tempo cheio) so nesse momento.
- Nao compilado em i686 nem testado no QEMU/2133 (`rustc --test` de `imagem.rs` (7 testes, novo `jpeg_reduzido`), typecheck do `app-fotos` com stubs da libferrix e teste isolado de `ppm_cab`/`pintar_fundo` no PC).
