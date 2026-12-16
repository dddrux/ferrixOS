//! Lógica pura do xrandr: argumentos, EDID e escolha de modo.
pub const SAIDA: &str = "LVDS-1";
#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Pedido { Consulta, Modo(u32, u32), Auto }

pub fn resolucao(s: &str) -> Option<(u32, u32)> {
    let (w, h) = s.split_once('x')?;
    let (w, h) = (w.parse().ok()?, h.parse().ok()?);
    if w == 0 || h == 0 || w > 0xFFFF || h > 0xFFFF { None } else { Some((w, h)) }
}

pub fn argumentos<'a>(mut a: impl Iterator<Item = &'a str>) -> Result<Pedido, &'static str> {
    let mut p = Pedido::Consulta;
    while let Some(x) = a.next() {
        match x {
            "--query" | "-q" => {}
            "--auto" => p = Pedido::Auto,
            "--output" => if a.next() != Some(SAIDA) { return Err("saida desconhecida (use LVDS-1)") },
            "--mode" => { let (w, h) = a.next().and_then(resolucao).ok_or("--mode precisa de LARGURAxALTURA")?; p = Pedido::Modo(w, h) }
            "--rate" => if !matches!(a.next(), Some("60") | Some("60.0")) { return Err("so ha 60 Hz (a BIOS nao troca a taxa)") },
            "--rotate" => if a.next() != Some("normal") { return Err("rotacao nao suportada (so normal)") },
            _ => return Err("uso: xrandr [--query] [--output LVDS-1] [--mode WxH] [--auto] [--rate 60] [--rotate normal]"),
        }
    }
    Ok(p)
}

/// Resolução nativa: primeiro descritor detalhado do EDID.
pub fn preferido(e: &[u8; 128]) -> Option<(u32, u32)> {
    if e[..8] != [0, 255, 255, 255, 255, 255, 255, 0] || (e[54] == 0 && e[55] == 0) { return None }
    let w = e[56] as u32 | ((e[58] as u32 & 0xF0) << 4);
    let h = e[59] as u32 | ((e[61] as u32 & 0xF0) << 4);
    if w == 0 || h == 0 { None } else { Some((w, h)) }
}

/// `--auto`: o nativo se estiver na lista; senão o maior.
pub fn automatico(lista: &[(u32, u32)], nativo: Option<(u32, u32)>) -> Option<(u32, u32)> {
    nativo.filter(|n| lista.contains(n)).or_else(|| lista.iter().copied().filter(|m| m.0 > 0).max_by_key(|m| m.0 * m.1))
}

#[cfg(test)]
mod t {
    use super::*;
    fn a(s: &str) -> Result<Pedido, &'static str> { argumentos(s.split_whitespace()) }
    #[test] fn args() {
        assert_eq!(a(""), Ok(Pedido::Consulta));
        assert_eq!(a("--output LVDS-1 --mode 1024x600"), Ok(Pedido::Modo(1024, 600)));
        assert_eq!(a("--auto --rate 60"), Ok(Pedido::Auto));
        assert!(a("--mode 0x600").is_err() && a("--rotate left").is_err() && a("--output VGA").is_err() && a("--mode").is_err());
    }
    #[test] fn edid_e_auto() {
        let mut e = [0u8; 128]; e[1..7].fill(255);
        e[54] = 1; e[56] = 0; e[58] = 0x50; e[59] = 0; e[61] = 0x30;
        assert_eq!(preferido(&e), Some((1280, 768)));
        let l = [(800, 600), (1280, 768), (0, 0)];
        assert_eq!(automatico(&l, Some((800, 600))), Some((800, 600)));
        assert_eq!(automatico(&l, Some((1920, 1080))), Some((1280, 768)));
    }
}
