//! Fila de PCM sobre o buffer ciclico do DMA (logica pura). `pos` = LPIB.
const LEAD: usize = 4096;  // folga apos um esvaziamento (~10 ms a 48 kHz)
const GUARD: usize = 256;  // nunca encosta no ponteiro do DMA
#[derive(Default)]
pub struct Ring { w: usize, queued: usize, last: usize }
impl Ring {
    /// Copia o que couber de `data` (quadros de 4 bytes) e devolve os bytes aceitos.
    /// Zera o que ja tocou mesmo sem dado novo: sem isto o DMA (circular) repetia o ultimo trecho quando o jogo travava ou calava.
    pub fn service(&mut self, buf: &mut [u8], pos: usize) {
        let n = buf.len(); let pos = pos % n; let played = (pos + n - self.last) % n;
        if played >= self.queued { if self.queued != 0 { buf.fill(0); self.queued = 0 } }
        else { for i in 0..played { buf[(self.last + i) % n] = 0 } self.queued -= played }
        self.last = pos;
    }
    pub fn push(&mut self, buf: &mut [u8], pos: usize, data: &[u8]) -> usize {
        let n = buf.len();
        let pos = pos % n;
        let played = (pos + n - self.last) % n;
        if played >= self.queued { // esvaziou (ou primeira escrita)
            buf.fill(0);
            self.w = (pos + LEAD) % n; self.queued = LEAD;
        } else {
            for i in 0..played { buf[(self.last + i) % n] = 0; } // o que ja tocou vira silencio
            self.queued -= played;
        }
        self.last = pos;
        let take = data.len().min(n.saturating_sub(self.queued + GUARD)) & !3;
        for i in 0..take { buf[(self.w + i) % n] = data[i]; }
        self.w = (self.w + take) % n; self.queued += take;
        take
    }
}
#[cfg(test)]
mod t {
    use super::*;
    #[test] fn enche_toca_e_esvazia() {
        let (mut r, mut b) = (Ring::default(), [0u8; 16384]);
        let d = [7u8; 20000];
        assert_eq!(r.push(&mut b, 0, &d), 16384 - LEAD - GUARD);
        assert_eq!((b[0], b[LEAD]), (0, 7));
        assert_eq!(r.push(&mut b, 0, &d), 0);
        assert_eq!(r.push(&mut b, 4096, &d), 4096);
        assert_eq!(r.push(&mut b, 4000, &[9u8; 8]), 8); // DMA passou de tudo: recomeca
        assert_eq!((b[4000 + LEAD], b[100]), (9, 0));
    }
}
