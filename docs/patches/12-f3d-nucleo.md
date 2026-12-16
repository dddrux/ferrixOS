# 12 — F3D-1: núcleo 3D em ponto fixo
**Data:** 2026-12-16 · **Zip:** patch-12.zip · **Plano:** P12 (removido de PLANO.md)

## Problema
Não havia API 3D própria para o 2133 (Chrome9 sem 3D útil).
## Causa
O 3D de `viachrome9` é um rasterizador de demonstração, sem clipping completo nem ponto fixo de ponta a ponta.
## Solução — como funciona
- `kcore/src/f3d.rs` (no lugar de `drivers/f3d`, para não criar crate nem mexer no Cargo.lock).
- Matrizes 4x4 16.16 em vetor coluna (`a.then(b)`), seno por polinômio, perspectiva com 0<=z<=w, câmera olhando +z.
- `draw`: transforma, corta nos 6 planos (máx. 9 vértices), projeta para 28.4, descarta faces de trás, divide em leque.
- `raster`: scanline com arestas em DDA exato, regra topo-esquerda no centro do pixel; sem divisão por pixel nem por linha.
- Saída XRGB8888 em memória (`Target`), cor chapada por triângulo.
## Arquivos
| Arquivo | O que mudou |
|---|---|
| kcore/src/f3d.rs, lib.rs | API e testes |
| kcore/examples/f3d_cubo.rs | gera um PPM do cubo |
## Como testar
`cargo test -p kcore f3d` e `cargo run -p kcore --example f3d_cubo > cubo.ppm`.
## Testado de fato
PC: kcore 87 testes (seno, cobertura em leque, comparação com função de aresta, culling, clipping); imagem do cubo conferida. **Não testado:** kernel, 2133, desempenho.
## Riscos e limites
Sem Z-buffer, textura ou luz (P13): só objetos convexos saem certos. Coordenadas 16.16 (±32767). Nada usa o módulo ainda (P14).
## Como reverter
Apagar os dois arquivos e `pub mod f3d;`.
