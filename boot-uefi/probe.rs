//! Aplicativo autonomo PIC, ABI System V x86-64. Sem libc ou syscalls.
#![no_std]

#[no_mangle]
pub extern "sysv64" fn ferrix_start(limit: u64) -> u64 {
    let mut count = 0;
    for n in 2..=limit {
        let mut d = 2u64;
        while d <= n / d && n % d != 0 {
            d += 1
        }
        count += u64::from(d > n / d);
    }
    count
}
