//! Som do J2ME: sintetizador MIDI simples (ondas quadrada/triangulo/ruido), WAV PCM e `Manager.playTone`. Saida: PCM s16 estereo 48 kHz via `gerar`.
use alloc::vec::Vec;
pub const RATE: u64 = 48_000;
/// Incremento de fase (u32, 48 kHz) das notas 0..11 da oitava 0 (C-1); as demais = deslocamento a esquerda.
const INC: [u32; 12] = [731558, 775059, 821146, 869974, 921705, 976513, 1034579, 1096099, 1161276, 1230329, 1303488, 1380998];
fn inc_nota(n: u8) -> u32 { INC[(n % 12) as usize] << (n / 12).min(10) }
struct Ev { t: u64, ch: u8, k: u8, a: u8, b: u8 }
struct Voz { ch: u8, nota: u8, vel: u8, ph: u32, inc: u32, env: i32, solta: bool, perc: bool, onda: u8, idade: u32, atk: i32, g: i32 }
enum Fonte { Midi { ev: Vec<Ev>, prox: usize }, Wav { d: Vec<i16>, passo: u64 }, Tom { inc: u32, ph: u32, vol: i32, resta: u64 } }
pub struct Pl { fonte: Fonte, pub tocando: bool, pub loops: i32, pub vol: i32, pos: u64, voz: Vec<Voz>, prog: [u8; 16], cvol: [u8; 16], ruido: u32, lp: i32, alvo: i32 }
#[derive(Default)]
pub struct Som { pub pl: Vec<Option<Pl>> }
fn u16be(d: &[u8], o: usize) -> Option<u32> { Some((*d.get(o)? as u32) << 8 | *d.get(o + 1)? as u32) }
fn u32be(d: &[u8], o: usize) -> Option<u32> { Some(u16be(d, o)? << 16 | u16be(d, o + 2)?) }
fn vlq(d: &[u8], o: &mut usize) -> Option<u32> { let mut v = 0u32; for _ in 0..4 { let b = *d.get(*o)?; *o += 1; v = v << 7 | (b & 0x7F) as u32; if b & 0x80 == 0 { return Some(v) } } Some(v) }
/// Le um arquivo MIDI (SMF 0/1) e devolve os eventos em ordem de tempo (em amostras de 48 kHz).
fn midi(d: &[u8]) -> Option<Vec<Ev>> {
    if d.get(0..4)? != b"MThd" { return None }
    let (nt, div) = (u16be(d, 10)? as usize, u16be(d, 12)?.max(1) as u64);
    let mut o = 8 + u32be(d, 4)? as usize;
    let mut bruto: Vec<(u64, u8, u8, u8, u8)> = Vec::new(); // tick, canal/0xFF=tempo, tipo, a, b
    for _ in 0..nt {
        if d.get(o..o + 4)? != b"MTrk" { break }
        let len = u32be(d, o + 4)? as usize; let (mut p, fim) = (o + 8, (o + 8 + len).min(d.len())); o = fim;
        let (mut tick, mut run) = (0u64, 0u8);
        while p < fim {
            tick += vlq(d, &mut p)? as u64;
            let mut s = *d.get(p)?;
            if s & 0x80 != 0 { p += 1; if s < 0xF0 { run = s } } else { s = run }
            match s >> 4 {
                0x8 | 0x9 | 0xA | 0xB | 0xE => { let (a, b) = (*d.get(p)?, *d.get(p + 1)?); p += 2; let ch = s & 15;
                    match s >> 4 { 0x8 => bruto.push((tick, ch, 0, a, b)), 0x9 => bruto.push((tick, ch, if b == 0 { 0 } else { 1 }, a, b)), 0xB if a == 7 => bruto.push((tick, ch, 3, a, b)), 0xB if a == 123 || a == 120 => bruto.push((tick, ch, 4, a, b)), _ => {} } }
                0xC => { bruto.push((tick, s & 15, 2, *d.get(p)?, 0)); p += 1 }
                0xD => p += 1,
                0xF => { if s == 0xFF { let t = *d.get(p)?; p += 1; let l = vlq(d, &mut p)? as usize;
                        if t == 0x51 && l == 3 { let us = (*d.get(p)? as u32) << 16 | (*d.get(p + 1)? as u32) << 8 | *d.get(p + 2)? as u32; bruto.push((tick, 0xFF, 0, (us >> 16) as u8, 0)); bruto.push((tick, 0xFF, 1, (us >> 8) as u8, us as u8)) }
                        p += l } else { let l = vlq(d, &mut p)? as usize; p += l } }
                _ => return None,
            }
        }
    }
    bruto.sort_by_key(|e| e.0); // estavel: mantem a ordem dentro do mesmo tick
    let (mut us, mut t_ant, mut t_s, mut ev) = (500_000u64, 0u64, 0u64, Vec::new());
    let mut hi = 0u32;
    for (tick, ch, k, a, b) in bruto {
        t_s += (tick - t_ant) * us * RATE / (div * 1_000_000); t_ant = tick;
        if ch == 0xFF { if k == 0 { hi = a as u32 } else { us = ((hi << 16) | (a as u32) << 8 | b as u32) as u64; if us == 0 { us = 500_000 } } continue }
        ev.push(Ev { t: t_s, ch, k, a, b });
    }
    Some(ev)
}
fn wav(d: &[u8]) -> Option<(Vec<i16>, u64)> {
    if d.get(0..4)? != b"RIFF" || d.get(8..12)? != b"WAVE" { return None }
    let le16 = |o: usize| Some(*d.get(o)? as u32 | (*d.get(o + 1)? as u32) << 8);
    let (mut o, mut fmt, mut dados) = (12usize, None, None);
    while o + 8 <= d.len() {
        let l = (le16(o + 4)? | le16(o + 6)? << 16) as usize; let c = &d[o..o + 4];
        if c == b"fmt " { fmt = Some((le16(o + 8)?, le16(o + 10)?, le16(o + 12)? | le16(o + 14)? << 16, le16(o + 22)?)) }
        if c == b"data" { dados = Some(&d[o + 8..(o + 8 + l).min(d.len())]); break }
        o += 8 + l + (l & 1);
    }
    let (f, ca, rate, bits) = fmt?; let dados = dados?;
    if f != 1 || ca == 0 || ca > 2 || (bits != 8 && bits != 16) { return None }
    let mut s: Vec<i16> = Vec::new(); let bw = (bits / 8) as usize * ca as usize;
    for fr in dados.chunks_exact(bw) {
        let mut acc = 0i32;
        for c in 0..ca as usize { acc += if bits == 8 { (fr[c] as i32 - 128) << 8 } else { i16::from_le_bytes([fr[c * 2], fr[c * 2 + 1]]) as i32 } }
        s.push((acc / ca as i32) as i16);
    }
    Some((s, rate as u64))
}
impl Som {
    fn novo(&mut self, p: Pl) -> i32 { for (i, s) in self.pl.iter_mut().enumerate() { if s.is_none() { *s = Some(p); return i as i32 } } self.pl.push(Some(p)); self.pl.len() as i32 - 1 }
    fn base(fonte: Fonte) -> Pl { Pl { fonte, tocando: false, loops: 1, vol: 100, pos: 0, voz: Vec::new(), prog: [0; 16], cvol: [100; 16], ruido: 1, lp: 0, alvo: 0 } }
    /// Cria um player a partir dos bytes de um arquivo (MIDI ou WAV PCM). `None` = formato sem suporte.
    pub fn criar(&mut self, d: &[u8]) -> Option<i32> {
        let f = if let Some(ev) = midi(d) { Fonte::Midi { ev, prox: 0 } } else if let Some((d, rate)) = wav(d) { Fonte::Wav { d, passo: (rate << 32) / RATE } } else { return None };
        Some(self.novo(Self::base(f)))
    }
    pub fn tom(&mut self, nota: i32, ms: i32, vol: i32) {
        let n = nota.clamp(0, 127) as u8; let mut p = Self::base(Fonte::Tom { inc: inc_nota(n), ph: 0, vol: vol.clamp(0, 100), resta: ms.max(1) as u64 * RATE / 1000 }); p.tocando = true;
        self.novo(p);
    }
    pub fn tocar(&mut self, id: i32) { if let Some(Some(p)) = self.pl.get_mut(id as usize) { if !p.tocando { p.tocando = true } } }
    pub fn parar(&mut self, id: i32) { if let Some(Some(p)) = self.pl.get_mut(id as usize) { p.tocando = false; p.voz.clear() } }
    pub fn fechar(&mut self, id: i32) { if let Some(s) = self.pl.get_mut(id as usize) { *s = None } }
    pub fn loops(&mut self, id: i32, n: i32) { if let Some(Some(p)) = self.pl.get_mut(id as usize) { p.loops = n } }
    pub fn volume(&mut self, id: i32, v: i32) { if let Some(Some(p)) = self.pl.get_mut(id as usize) { p.vol = v.clamp(0, 100) } }
    pub fn ativo(&self) -> bool { self.pl.iter().any(|p| matches!(p, Some(p) if p.tocando)) }
    /// Soma `n` quadros estereo em `out` (que ja contem o que veio antes; aqui so acrescenta no fim).
    pub fn gerar(&mut self, n: usize, out: &mut Vec<i16>) {
        let ini = out.len(); out.resize(ini + n * 2, 0);
        for s in self.pl.iter_mut() {
            let Some(p) = s else { continue }; if !p.tocando { continue }
            for i in 0..n { let v = p.amostra(); if !p.tocando { break } let k = ini + i * 2; let m = (out[k] as i32 + v * p.vol / 100).clamp(-32768, 32767) as i16; out[k] = m; out[k + 1] = m }
        }
        self.pl.iter_mut().for_each(|s| if matches!(s, Some(Pl { fonte: Fonte::Tom { .. }, tocando: false, .. })) { *s = None });
    }
}
impl Pl {
    fn amostra(&mut self) -> i32 {
        match &mut self.fonte {
            Fonte::Tom { inc, ph, vol, resta } => { if *resta == 0 { self.tocando = false; return 0 } *resta -= 1; *ph = ph.wrapping_add(*inc);
                // triangulo suavizado + rampa de saida: a quadrada seca estalava e cansava
                let t = ((*ph >> 16) as i32 - 32768).abs() - 16384; let env = (*resta).min(128) as i32;
                let bruto = (t * 2).clamp(-24000, 24000) / 2; self.lp += (bruto - self.lp) >> 1; self.lp * *vol / 100 * env / 128 }
            // interpolacao linear (WAV de 8/11 kHz repetindo amostra soava aspero), em ponto fixo 32.32 sem divisao
            Fonte::Wav { d, passo } => {
                let x = self.pos * *passo; let i = (x >> 32) as usize;
                if i >= d.len() { if self.loops != 1 && !d.is_empty() { if self.loops > 1 { self.loops -= 1 } self.pos = 0; return 0 } self.tocando = false; self.pos = 0; return 0 }
                self.pos += 1;
                let (a, b) = (d[i] as i32, d.get(i + 1).map_or(0, |&v| v as i32));
                a + (((b - a) * ((x >> 18) as i32 & 0x3FFF)) >> 14)
            }
            Fonte::Midi { .. } => self.midi_amostra(),
        }
    }
    fn midi_amostra(&mut self) -> i32 {
        let Fonte::Midi { ev, prox } = &mut self.fonte else { return 0 };
        while *prox < ev.len() && ev[*prox].t <= self.pos {
            let e = &ev[*prox]; *prox += 1; let c = (e.ch & 15) as usize;
            match e.k {
                1 => { let perc = c == 9; if self.voz.len() >= 12 { self.voz.remove(0); }
                    let pr = self.prog[c]; let onda = if perc { 3 } else if pr >= 80 && pr < 104 || (24..32).contains(&pr) || (56..64).contains(&pr) { 1 } else if pr >= 32 && pr < 40 { 0 } else { 2 };
                    self.voz.push(Voz { ch: e.ch & 15, nota: e.a, vel: e.b, ph: 0, inc: inc_nota(e.a), env: 32767, solta: false, perc, onda, idade: 0, atk: 0, g: 0 }) }
                0 => for v in self.voz.iter_mut() { if v.ch == e.ch & 15 && v.nota == e.a && !v.perc { v.solta = true } },
                2 => self.prog[c] = e.a, 3 => self.cvol[c] = e.b,
                _ => for v in self.voz.iter_mut() { if v.ch == e.ch & 15 { v.solta = true } },
            }
        }
        // vozes calculadas a 24 kHz (metade da CPU); a amostra impar sai do passa-baixa, que interpola
        if self.pos & 1 == 1 { self.lp += ((self.alvo - self.lp) * 5) >> 3; self.pos += 1; return self.lp }
        let mut soma = 0i32;
        for v in self.voz.iter_mut() {
            let dec = if v.perc { match v.nota { 42 | 44 | 46 | 49 | 51 | 57 => 8, _ => 11 } } else if v.onda == 2 && self.prog[v.ch as usize] < 24 { 14 } else { 0 };
            if dec > 0 { v.env -= v.env >> (dec - 1) } if v.solta { v.env -= (v.env >> 7) + 2 } else if v.perc { v.solta = v.env < 64 }
            v.idade += 2; if v.idade > 288_000 { v.solta = true } // nota sem note-off: solta apos 6 s
            v.ph = v.ph.wrapping_add(v.inc << 1);
            let p = (v.ph >> 16) as i32;
            let w = if v.perc && !matches!(v.nota, 35 | 36 | 41 | 43 | 45 | 47 | 48 | 50) { self.ruido ^= self.ruido << 13; self.ruido ^= self.ruido >> 17; self.ruido ^= self.ruido << 5; (self.ruido >> 16) as i32 - 32768 }
                    else { match v.onda { 0 => if p < 32768 { 32767 } else { -32767 }, 1 => if p < 16384 { 32767 } else { -32767 }, _ => (p - 32768).abs() * 2 - 32768 } };
            let w = if v.perc && matches!(v.nota, 35 | 36 | 41 | 43 | 45 | 47 | 48 | 50) { ((v.ph >> 16) as i32 - 32768).abs() * 2 - 32768 } else { w };
            // ganho recalculado a cada 32 amostras (3 divisoes por voz/amostra antes); ataque de ~5 ms tira os estalos
            if v.idade & 62 == 2 { v.g = v.vel as i32 * self.cvol[v.ch as usize] as i32 * (v.env >> 4) / 16129; }
            if v.atk < 256 { v.atk += 2 }
            soma += (((w >> 4) * v.g) >> 11) * v.atk >> 8;
        }
        self.voz.retain(|v| v.env > 200);
        // passa-baixa de 1 polo: amacia o serrilhado (aliasing) das ondas quadradas; 3/2 = mesmo volume de antes
        self.alvo = soma * 3 / 2; self.lp += ((self.alvo - self.lp) * 5) >> 3; let soma = self.lp;
        self.pos += 1;
        if *prox >= ev.len() && self.voz.is_empty() {
            if self.loops != 1 { if self.loops > 1 { self.loops -= 1 } self.pos = 0; *prox = 0 } else { self.tocando = false }
        }
        soma
    }
}
