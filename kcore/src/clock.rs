//! Relogio de alta resolucao: o TSC interpola entre dois ticks do PIT. A frequencia do TSC e recalibrada A CADA TICK
//! (diferenca de TSC entre IRQ0 consecutivas), entao SpeedStep/troca de clock do C7-M nao desvia o relogio.
//! Monotonico por construcao: `micros` = tick * periodo + fracao limitada a periodo - 1; o proximo tick comeca em (tick+1) * periodo.
#[derive(Clone, Copy, Debug, Default)]
pub struct Tsc {
    last: u64,   // TSC no ultimo tick (0 = ainda nao houve)
    inv: u64,    // microssegundos por ciclo, ponto fixo 32.32 (0 = sem calibracao ainda)
}
impl Tsc {
    pub const fn new() -> Self { Tsc { last: 0, inv: 0 } }
    /// Chamar na IRQ0 com o TSC lido naquele instante; `period_us` = duracao nominal do tick (10000 a 100 Hz).
    pub fn on_tick(&mut self, tsc: u64, period_us: u32) {
        if self.last != 0 && tsc > self.last {
            let d = tsc - self.last;
            self.inv = (((period_us as u64) << 32) / d).min(u32::MAX as u64 * 4);
        }
        self.last = tsc;
    }
    /// Microssegundos desde o boot, dado o contador de ticks e o TSC agora.
    pub fn micros(&self, ticks: u32, tsc: u64, period_us: u32) -> u64 {
        let base = ticks as u64 * period_us as u64;
        if self.last == 0 || tsc < self.last { return base }
        let frac = ((tsc - self.last) as u128 * self.inv as u128 >> 32) as u64;
        base + frac.min(period_us as u64 - 1)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    const P: u32 = 10_000;
    #[test] fn converte_a_1_ghz() {
        let mut c = Tsc::new();
        c.on_tick(1_000, P); c.on_tick(1_000 + 10_000_000, P);          // 10 ms = 10M ciclos
        let t0 = 1_000 + 10_000_000;
        assert_eq!(c.micros(2, t0, P), 20_000);
        assert!((c.micros(2, t0 + 2_000_000, P) as i64 - 22_000).abs() <= 1);   // +2 ms
        assert!((c.micros(2, t0 + 5_000_000, P) as i64 - 25_000).abs() <= 1);
    }
    #[test] fn sem_calibracao_devolve_a_base() {
        let mut c = Tsc::new();
        assert_eq!(c.micros(7, 123, P), 70_000);
        c.on_tick(500, P);
        assert_eq!(c.micros(8, 900, P), 80_000);
    }
    #[test] fn nunca_recua_nem_passa_do_proximo_tick() {
        let mut c = Tsc::new(); let mut tsc = 5_000u64; let mut ultimo = 0u64;
        // clock variavel (SpeedStep): 1200, 400, 1200 ciclos/us; atrasos de IRQ e leituras fora de ordem de ate 15 ms
        for (k, mhz) in [1200u64, 1200, 400, 400, 1200, 800].iter().enumerate() {
            let tick = k as u32 + 1;
            c.on_tick(tsc, P);
            for passo in 0..40u64 {
                let m = c.micros(tick, tsc + passo * mhz * 400, P);
                assert!(m >= ultimo, "recuou: {m} < {ultimo}");
                assert!(m < (tick as u64 + 1) * P as u64, "passou do proximo tick");
                ultimo = m;
            }
            tsc += mhz * P as u64;
        }
    }
    #[test] fn adapta_a_mudanca_de_frequencia() {
        let mut c = Tsc::new();
        c.on_tick(1, P); c.on_tick(1 + 12_000_000, P);                  // 1,2 GHz
        let t = 1 + 12_000_000; c.on_tick(t + 4_000_000, P);            // caiu para 400 MHz
        let m = c.micros(3, t + 4_000_000 + 2_000_000, P);               // 2M ciclos a 400 MHz = 5 ms
        assert!((m as i64 - 35_000).abs() <= 2, "{m}");
    }
    #[test] fn tsc_menor_que_o_ultimo_tick() { let mut c = Tsc::new(); c.on_tick(100, P); assert_eq!(c.micros(1, 50, P), 10_000) }
}

/// Segundos desde 1970 (UTC) -> (ano, mes, dia, hora, minuto, segundo).
pub fn civil(t: u32) -> (u32, u8, u8, u8, u8, u8) {
    let (days, s) = (t / 86400 + 719_468, t % 86400);
    let (era, doe) = (days / 146_097, days % 146_097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + (m <= 2) as u32, m as u8, d as u8, (s / 3600) as u8, (s / 60 % 60) as u8, (s % 60) as u8)
}
#[cfg(test)] mod civil_tests {
    #[test] fn datas_conhecidas() {
        assert_eq!(super::civil(0), (1970, 1, 1, 0, 0, 0));
        assert_eq!(super::civil(951_827_696), (2000, 2, 29, 12, 34, 56));
        assert_eq!(super::civil(1_798_761_599), (2026, 12, 31, 23, 59, 59));
    }
}
