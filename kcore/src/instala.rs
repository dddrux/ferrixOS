//! Particionamento do Instalador: HOME em `home`, ROMS (se couber) logo depois.

/// Devolve (setores do HOME, inicio da ROMS no alvo). A ROMS so entra se sobrarem 256 MiB para o HOME.
pub fn planejar(total: u64, home: u32, roms: u32, pct: u32) -> (u32, Option<u32>) {
    let livre = total.min(u32::MAX as u64).saturating_sub(home as u64);
    let cabe = roms > 0 && livre >= roms as u64 + 4 * 131072;
    let resto = if cabe { livre - roms as u64 } else { livre };
    let n = ((resto * pct as u64 / 100) as u32) & !7;
    (n, cabe.then(|| home + n))
}

#[cfg(test)]
mod t {
    use super::*;
    #[test] fn roms_depois_do_home() {
        let (total, home, roms) = (8_000_000u64, 20000, 262144);
        for pct in [25, 50, 100] {
            let (n, r) = planejar(total, home, roms, pct);
            assert_eq!(r, Some(home + n));
            assert!((home + n + roms) as u64 <= total && n % 8 == 0);
        }
        assert_eq!(planejar(600_000, home, roms, 100).1, None);
        assert_eq!(planejar(total, home, 0, 100).1, None);
    }
}
