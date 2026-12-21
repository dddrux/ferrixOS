# j2me-33 — LBC touch: sprites em Rust
- `m.a(I[BIII)Z` (decodificador, 9 formatos) e `m.a([IIII[I)[I` (giro/espelho) em Rust; só ativam se o bytecode bater.
- Teste diferencial contra o bytecode original (dados aleatórios): iguais. `cargo test -p j2me`: 60 ok, 1 ignorado.
- Rodar `make pkg-j2me`. (VIS)
