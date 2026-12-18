//! Uso de CPU (sem hardware): % a partir de contadores de ticks e texto de /proc/stat.
use alloc::{format, string::String};

/// % de CPU ocupada numa janela: `total` ticks decorridos, `idle` deles em espera (hlt). Arredonda; `idle` > `total` conta como 0%.
pub fn cpu_pct(total: u32, idle: u32) -> u32 {
    if total == 0 { return 0 }
    let busy = (total - idle.min(total)) as u64;
    ((busy * 100 + total as u64 / 2) / total as u64) as u32
}

/// Conteudo de /proc/stat: ticks desde o boot, ticks ociosos e a frequencia do timer.
pub fn proc_stat(ticks: u32, idle: u32, hz: u32) -> String { format!("ticks: {}\nidle: {}\nhz: {}\n", ticks, idle, hz) }

#[cfg(test)] mod t {
    use super::*;
    #[test] fn pct() { assert_eq!(cpu_pct(0, 0), 0); assert_eq!(cpu_pct(100, 100), 0); assert_eq!(cpu_pct(100, 0), 100); assert_eq!(cpu_pct(100, 75), 25); assert_eq!(cpu_pct(3, 1), 67); assert_eq!(cpu_pct(100, 150), 0); assert_eq!(cpu_pct(u32::MAX, 0), 100); }
    #[test] fn stat() { assert_eq!(proc_stat(5, 2, 100), "ticks: 5\nidle: 2\nhz: 100\n"); }
}
