# j2me-24 — Random.nextInt(int)
`nativos.rs`: `Random.nextInt(I)I` (faltava; The Sims 3 chamava em r.b e a VM ignorava o metodo). Testado no PC com `examples/rodar`.
**Limite conhecido**: The Sims 3 usa M3G (`javax.microedition.m3g.*`, 3D) ao entrar no jogo; sem M3G o menu abre mas a cena 3D da NullPointerException em `r.paint`.
