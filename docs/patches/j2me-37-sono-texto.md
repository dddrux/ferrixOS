# j2me-37 — espera de quadro com timer fino + texto por bits acesos
- Achado: o kernel ja tem timer fino (RTC 1024 Hz, `pit::fine_arm`, erro < ~1 ms) para sleeps < 12 ms, mas `dormir` do frontend ainda esperava com `sched_yield` quando faltava < 12 ms (CPU ocupada o tempo todo, competindo com som/rdesk). Agora usa `nanosleep` (162) ate ~1,5 ms antes do instante e so gira nos ultimos instantes.
- `grafico.rs` `draw_texto`: so itera os bits acesos do glifo dentro do clip (`leading_zeros`), em vez de testar cada coluna com varios `if`. Hash dos quadros identico (Bounce Tales, Diamond Rush, LBC, estes dois com menus de texto); 62 testes ok.
- Perfil (callgrind, Bounce, 400 quadros, sem SIMD): `Vm::passo` ~22%, `linha_sprite` 9%, `draw_regiao`/`fill_rect`/`draw_texto` ~6% cada (antes deste patch). A VM e o proximo alvo.
- Frontend: so `cargo check` no PC; **nao medido no 2133.** Se a animacao ficar irregular, voltar `dormir` ao anterior (ms >= 12 com sc(168)).
