//! Politica termica da ventoinha (sem hardware) + configuracao de EC. A ventoinha so tem dois modos: automatico (EC) e maximo manual.
//! Trava: se pedir maximo e a temperatura passar do limite, ou o sensor falhar, volta ao automatico e o pedido e cancelado.
#[derive(Clone, Copy, Debug, PartialEq)] pub enum Mode { Auto, Max }
pub struct Guard { pub limit: i32, want: Mode, pub tripped: bool }
impl Guard {
    pub fn new(limit: i32) -> Guard { Guard { limit, want: Mode::Auto, tripped: false } }
    pub fn request(&mut self, m: Mode) { self.want = m; self.tripped = false }
    pub fn want(&self) -> Mode { self.want }
    /// Modo a aplicar agora dada a temperatura em C (`None` = sensor ilegivel).
    pub fn tick(&mut self, temp: Option<i32>) -> Mode {
        if self.want == Mode::Max && temp.map_or(true, |t| t >= self.limit) { self.want = Mode::Auto; self.tripped = true }
        self.want
    }
}
/// MSR do sensor de temperatura do VIA C7 (modelos 0xA/0xD, familia 6, fabricante Centaur); outros: sem sensor conhecido.
pub fn temp_msr(vendor: &str, fam: u32, model: u32) -> Option<u32> { if vendor == "CentaurHauls" && fam == 6 && matches!(model, 0xA | 0xD) { Some(0x1169) } else { None } }
/// Graus C da parte baixa do MSR; fora de 1..=150 = leitura invalida.
pub fn c7_temp(lo: u32) -> Option<i32> { let t = (lo & 0xFF_FFFF) as i32; if (1..=150).contains(&t) { Some(t) } else { None } }

/// Mapeamento do EC da ventoinha, vindo do arquivo `ventoinha.conf` (`reg: 0x..`, `auto: 0x..`, `max: 0x..`, `limite: 80`).
#[derive(Debug, PartialEq)] pub struct FanCfg { pub reg: u8, pub auto: u8, pub max: u8, pub limit: i32 }
fn num(s: &str) -> Option<u32> { let s = s.trim(); match s.strip_prefix("0x") { Some(h) => u32::from_str_radix(h, 16).ok(), None => s.parse().ok() } }
impl FanCfg {
    pub fn parse(t: &str) -> Option<FanCfg> {
        let f = |k| crate::tar::field(t, k).and_then(num);
        let limit = f("limite").map(|l| l as i32).unwrap_or(80);
        if !(50..=100).contains(&limit) { return None }
        Some(FanCfg { reg: u8::try_from(f("reg")?).ok()?, auto: u8::try_from(f("auto")?).ok()?, max: u8::try_from(f("max")?).ok()?, limit })
    }
}
#[cfg(test)] mod t {
    use super::*;
    #[test] fn trava() {
        let mut g = Guard::new(80); assert_eq!(g.tick(Some(90)), Mode::Auto);
        g.request(Mode::Max); assert_eq!(g.tick(Some(60)), Mode::Max); assert_eq!(g.tick(Some(79)), Mode::Max);
        assert_eq!(g.tick(Some(80)), Mode::Auto); assert!(g.tripped); assert_eq!(g.tick(Some(40)), Mode::Auto, "nao volta sozinho");
        g.request(Mode::Max); assert!(!g.tripped); assert_eq!(g.tick(None), Mode::Auto, "sensor falhou: automatico");
    }
    #[test] fn sensor() {
        assert_eq!(temp_msr("CentaurHauls", 6, 0xD), Some(0x1169)); assert_eq!(temp_msr("CentaurHauls", 6, 0xF), None); assert_eq!(temp_msr("GenuineIntel", 6, 0xD), None);
        assert_eq!(c7_temp(0xFF00_0037), Some(55)); assert_eq!(c7_temp(0), None); assert_eq!(c7_temp(500), None);
    }
    #[test] fn cfg() {
        assert_eq!(FanCfg::parse("reg: 0x2f\nauto: 0\nmax: 0xFF\n"), Some(FanCfg { reg: 0x2f, auto: 0, max: 255, limit: 80 }));
        assert!(FanCfg::parse("reg: 0x2f\nauto: 0\n").is_none() && FanCfg::parse("reg: 300\nauto: 0\nmax: 1\n").is_none() && FanCfg::parse("reg: 1\nauto: 0\nmax: 1\nlimite: 120\n").is_none());
    }
}
