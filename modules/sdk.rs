//! SDK minimo para modulos externos do Ferrix (no_std, sem alloc). Uso: `module!(init)` ou `module!(init, exit)`.
#![allow(dead_code)]
#[path = "../abi/kapi.rs"] mod kapi;
pub use kapi::{KApi, PciDev, KAPI_VERSION};
static mut API: Option<&'static KApi> = None;
pub fn api() -> &'static KApi { unsafe { API.unwrap_unchecked() } }
pub fn set_api(a: &'static KApi) { unsafe { API = Some(a) } }
pub fn log(s: &str) { (api().log)(s.as_ptr(), s.len()) }
pub fn log_hex(prefix: &str, v: u32) {
    let mut b = [0u8; 40]; let p = prefix.as_bytes(); let n = p.len().min(28); b[..n].copy_from_slice(&p[..n]);
    let mut i = n; b[i] = b'0'; b[i + 1] = b'x'; i += 2;
    for s in (0..8).rev() { b[i] = b"0123456789abcdef"[((v >> (s * 4)) & 15) as usize]; i += 1 }
    (api().log)(b.as_ptr(), i)
}
pub fn pci_find(vendor: u16, device: u16, class: u32) -> Option<PciDev> {
    let mut d = PciDev::default();
    if (api().pci_find)(vendor, device, class, &mut d) != 0 { Some(d) } else { None }
}
#[panic_handler] fn panic(_: &core::panic::PanicInfo) -> ! { log("PANIC em modulo externo"); loop {} }
#[macro_export] macro_rules! module {
    ($init:path) => { $crate::module!($init, || {}); };
    ($init:path, $exit:expr) => {
        #[no_mangle] pub extern "C" fn ferrix_module_init(a: &'static $crate::sdk::KApi) -> i32 {
            if a.version != $crate::sdk::KAPI_VERSION { return -1 }
            $crate::sdk::set_api(a);
            match $init() { Ok(()) => 0, Err(m) => { $crate::sdk::log(m); -2 } }
        }
        #[no_mangle] pub extern "C" fn ferrix_module_exit() { let f: fn() = $exit; f() }
    };
}
