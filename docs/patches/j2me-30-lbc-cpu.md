# j2me-30 — CPU do Little Big City
- `lbc.rs`: `s.a([I[IIIIZZ)[I` (cinza/alfa dos sprites) roda em Rust; só ativa se o bytecode bater (tamanho + hash).
- PC, harness: desenho ~0,5 -> ~0,18 ms/iteração; telas dos quadros 300/900/1500/2400 idênticas às de antes.
- `cargo test -p j2me`: 59 ok, 1 ignorado. Rodar `make pkg-j2me`. (VIS)
