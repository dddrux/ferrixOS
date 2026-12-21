# j2me-28 — menos escrita na VRAM
- `j2me::video::trechos`: reescreve só os blocos de 16 px alterados, também com escala (antes: a linha inteira).
- Medido no PC (bytes para a VRAM em 800x600): Bounce 33%, Diamond Rush 50%, LBC 12% do anterior.
- `cargo test -p j2me`: 57 ok, 1 ignorado. Frontend: só type-check. Rodar `make pkg-j2me`. (VIS)
