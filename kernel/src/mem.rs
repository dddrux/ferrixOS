//! Memoria: mapa E820 (deixado pelo boot em 0x500) -> alocador de quadros + heap global do kernel.
use crate::sync::IrqLock;
use core::alloc::{GlobalAlloc, Layout};
use core::ptr::{addr_of_mut, read_unaligned};
use kcore::{e820::{usable_regions, E820Entry, Region}, frame::FrameAlloc, heap::Heap};

static mut BITMAP: [u32; 32768] = [0; 32768];                  // 4 GiB / 4 KiB / 32 bits = 128 KiB
static FRAMES: IrqLock<Option<FrameAlloc<'static>>> = IrqLock::new(None);
static HEAP: IrqLock<Heap> = IrqLock::new(Heap::empty());
const HEAP_MAX: u32 = 96 << 20;    // o /home fica no pendrive (so indice + cache na RAM); o heap precisa caber no mapeamento direto (paging::KDIRECT)
static TOP: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);
/// Fim (exclusivo) do maior endereco de RAM utilizavel.
pub fn ram_top() -> u32 { TOP.load(core::sync::atomic::Ordering::Relaxed) }

pub struct KernelAlloc;
unsafe impl GlobalAlloc for KernelAlloc {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { HEAP.lock(|h| h.alloc(l)) }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { HEAP.lock(|h| h.dealloc(p, l)) }
}
#[global_allocator] static ALLOCATOR: KernelAlloc = KernelAlloc;

#[allow(dead_code)]
pub struct Info { pub regions: usize, pub ram_kib: u32, pub heap_start: u32, pub heap_kib: u32, pub free_frames: u32 }

pub fn init() -> Info {
    let n = unsafe { (0x500 as *const u16).read_volatile() as usize }.min(64);
    let mut entries = [E820Entry::default(); 64];
    for (i, e) in entries.iter_mut().enumerate().take(n) { *e = unsafe { read_unaligned((0x504 + i * 24) as *const E820Entry) } }
    let mut regs = [Region::default(); 32];
    extern "C" { static __kernel_end: u8; }
    #[allow(unused_unsafe)] let kend = (unsafe { core::ptr::addr_of!(__kernel_end) } as u32 + 0xFFF) & !0xFFF;      // .bss fica a partir de 1 MiB
    let cnt = usable_regions(&entries[..n], kend.max(0x10_0000), &mut regs);       // so acima do fim do kernel
    assert!(cnt > 0, "sem memoria util acima de 1 MiB no mapa E820");
    TOP.store(regs[..cnt].iter().map(|r| r.end).max().unwrap(), core::sync::atomic::Ordering::Relaxed);
    let big = *regs[..cnt].iter().max_by_key(|r| r.len()).unwrap();
    let heap_len = HEAP_MAX.min(big.len() / 2).min(crate::paging::KDIRECT.saturating_sub(big.start)) & !0xFFF;
    unsafe { HEAP.lock(|h| h.init(big.start as usize, heap_len as usize)) };
    let mut fa = FrameAlloc::new(unsafe { &mut *addr_of_mut!(BITMAP) });
    for r in &regs[..cnt] { fa.add_region(r.start, r.end) }
    fa.reserve(big.start, big.start + heap_len);
    let free = fa.free_frames();
    *FRAMES_SLOT() = Some(fa);
    Info { regions: cnt, ram_kib: regs[..cnt].iter().map(|r| r.len() / 1024).sum(), heap_start: big.start, heap_kib: heap_len / 1024, free_frames: free }
}
#[allow(non_snake_case)] fn FRAMES_SLOT() -> &'static mut Option<FrameAlloc<'static>> { FRAMES.lock(|f| unsafe { &mut *(f as *mut _) }) }

pub fn frame_alloc() -> Option<u32> { FRAMES.lock(|f| f.as_mut()?.alloc()) }
pub fn frame_free(a: u32) -> bool { FRAMES.lock(|f| f.as_mut().map_or(false, |f| f.free(a))) }
pub fn free_frames() -> u32 { FRAMES.lock(|f| f.as_ref().map_or(0, |f| f.free_frames())) }
pub fn heap_free() -> usize { HEAP.lock(|h| h.free_bytes()) }
