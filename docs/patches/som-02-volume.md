# som-02 — volume mais alto
Com volume padrao 30 o ganho do kernel e ~9% (curva quadratica), e o PCM dos emuladores saia fraco demais. Agora: padrao 60 (~36%), FIFO do GBA x2, PSG x2, J2ME x1,5 e tom x2. Diagnostico: FERRIX.LOG mostra `som: lpib .. aceitos .. pico ..` (pico 0 = so silencio; lpib parado = DMA do HDA nao anda).
