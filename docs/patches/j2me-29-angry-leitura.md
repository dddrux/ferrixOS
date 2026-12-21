# j2me-29 — InputStreamReader e laço síncrono
- `java/io/InputStreamReader` (UTF-8): faltava; `read()` nunca dava -1 e o Angry Birds travava na abertura.
- Chamada síncrona longa: o relógio anda e, após ~2 bilhões de instruções, retorna erro em vez de travar.
- `cargo test -p j2me`: 58 ok, 1 ignorado. Angry Birds ainda NÃO abre: `ArrayIndexOutOfBoundsException` no construtor. Rodar `make pkg-j2me`. (VIS)
