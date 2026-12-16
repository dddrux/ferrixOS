//! Trava para CPU unica: protege contra interrupcoes (cli/restore). Nao reentrante.
use crate::arch;
use core::cell::UnsafeCell;
pub struct IrqLock<T> { v: UnsafeCell<T> }
unsafe impl<T: Send> Sync for IrqLock<T> {}
impl<T> IrqLock<T> {
    pub const fn new(v: T) -> Self { IrqLock { v: UnsafeCell::new(v) } }
    pub fn lock<R>(&self, f: impl FnOnce(&mut T) -> R) -> R {
        let was = arch::irq_save();
        let r = f(unsafe { &mut *self.v.get() });
        arch::irq_restore(was);
        r
    }
}
/// Celula para estado global do kernel (CPU unica, kernel nao preemptivel dentro de syscalls). Quem chama garante que nao ha dois `&mut` vivos.
pub struct Kcell<T>(core::cell::UnsafeCell<T>);
unsafe impl<T: Send> Sync for Kcell<T> {}
unsafe impl<T: Send> Send for Kcell<T> {}
impl<T> Kcell<T> {
    pub const fn new(v: T) -> Self { Kcell(core::cell::UnsafeCell::new(v)) }
    #[allow(clippy::mut_from_ref)]
    pub fn get(&self) -> &mut T { unsafe { &mut *self.0.get() } }
}
