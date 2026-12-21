# j2me-31 — vídeo em baixa resolução ampliado para a tela
- Kernel: `WANT` aceita 400x300 e 320x240 (prioridade mínima; não muda o modo do boot).
- `j2me`: usa 400x300; sem esse modo, 640x480; por último 800x600. Restaura ao sair.
- Frontend: só type-check. Kernel: não compilado. Regravar a imagem (kernel) e `make pkg-j2me`. (VIS)
