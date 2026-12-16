//! ABI entre o kernel e modulos externos (.ko). Incluido pelos dois lados via `#[path]`. So adicione campos no FIM e suba KAPI_VERSION.
pub const KAPI_VERSION: u32 = 1;
#[repr(C)] #[derive(Clone, Copy, Default)]
pub struct PciDev { pub bus: u8, pub dev: u8, pub func: u8, pub _p: u8, pub vendor: u16, pub device: u16, pub class: u32 }
#[repr(C)]
pub struct KApi {
    pub version: u32,
    pub log: extern "C" fn(*const u8, usize),
    pub alloc: extern "C" fn(usize, usize) -> *mut u8,            // zerada
    pub free: extern "C" fn(*mut u8, usize, usize),
    pub dma_alloc: extern "C" fn(usize, usize) -> *mut u8,        // zerada; endereco fisico == virtual (sem paginacao ainda)
    pub map_phys: extern "C" fn(u32, usize) -> *mut u8,
    pub pci_find: extern "C" fn(u16, u16, u32, *mut PciDev) -> i32, // 0xFFFF / 0xFFFF_FFFF = qualquer; classe = base<<8|sub (so os 16 bits altos do PCI class code)
    pub pci_read32: extern "C" fn(u8, u8, u8, u8) -> u32,
    pub pci_write32: extern "C" fn(u8, u8, u8, u8, u32),
    pub outb: extern "C" fn(u16, u8), pub inb: extern "C" fn(u16) -> u8,
    pub outl: extern "C" fn(u16, u32), pub inl: extern "C" fn(u16) -> u32,
    pub delay_us: extern "C" fn(u32),
    pub ticks: extern "C" fn() -> u32,
}
