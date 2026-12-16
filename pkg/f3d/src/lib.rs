//! libf3d.a: API em C (ver include/f3d.h) sobre `kcore::f3d::r2`. Para programas de userland em C.
//! Memoria: heap do kcore sobre `brk` (arena de 12 MiB pedida na primeira chamada). Sem threads: estado global unico.
#![no_std]
extern crate alloc;
use alloc::{boxed::Box, vec::Vec};
use core::alloc::{GlobalAlloc, Layout};
use kcore::f3d::r2::{self, Fog, Frame, Object, Opts, Texture, Vertex, CV};
use kcore::f3d::{Mat4, Target};
use kcore::heap::Heap;

const ARENA: u32 = 12 << 20;
fn sc(n: u32, a: u32) -> u32 { let r: u32; unsafe { core::arch::asm!("int 0x80", inlateout("eax") n => r, in("ebx") a, options(nostack)) } r }

struct A;
static mut HEAP: Heap = Heap::empty();
unsafe impl GlobalAlloc for A {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { (*core::ptr::addr_of_mut!(HEAP)).alloc(l) }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { (*core::ptr::addr_of_mut!(HEAP)).dealloc(p, l) }
}
#[global_allocator]
static ALLOC: A = A;
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! { loop { sc(1, 70); } }

#[no_mangle]
pub extern "C" fn f3d_init() -> i32 {
    unsafe {
        let h = &mut *core::ptr::addr_of_mut!(HEAP);
        if h.total_bytes() != 0 { return 0 }
        let base = sc(45, 0);
        if sc(45, base + ARENA) != base + ARENA { return -1 }
        h.init(base as usize, ARENA as usize);
    }
    0
}

#[repr(C)]
pub struct COpts { clear: u32, fog: i32, fog_color: u32, fog_start: i32, fog_end: i32, cull: i32, load: i32, tile: i32 }
impl COpts {
    fn get(&self) -> Opts {
        Opts { clear: self.clear, fog: (self.fog != 0).then_some(Fog { color: self.fog_color, start: self.fog_start, end: self.fog_end }),
               cull: self.cull != 0, load: self.load != 0, tile: if self.tile > 0 { self.tile as usize } else { 64 }, ..Opts::default() }
    }
}
fn opts(p: *const COpts) -> Opts { if p.is_null() { Opts { cull: false, ..Opts::default() } } else { unsafe { (*p).get() } } }

static mut TEX: Vec<Option<Box<Texture>>> = Vec::new();
fn texs() -> &'static mut Vec<Option<Box<Texture>>> { unsafe { &mut *core::ptr::addr_of_mut!(TEX) } }
fn tex(n: i32) -> Option<&'static Texture> { if n < 0 { None } else { texs().get(n as usize).and_then(|t| t.as_deref()) } }

#[no_mangle]
pub extern "C" fn f3d_tex_new(w: i32, h: i32, px: *const u32) -> i32 {
    f3d_init();
    if w <= 0 || h <= 0 || px.is_null() { return -1 }
    let s = unsafe { core::slice::from_raw_parts(px, (w * h) as usize) };
    let Some(t) = Texture::new(w as usize, h as usize, s) else { return -1 };
    let v = texs();
    let i = v.iter().position(|t| t.is_none()).unwrap_or_else(|| { v.push(None); v.len() - 1 });
    v[i] = Some(Box::new(t));
    i as i32
}
#[no_mangle]
pub extern "C" fn f3d_tex_update(n: i32, px: *const u32) -> i32 {
    let Some(t) = texs().get_mut(n.max(0) as usize).and_then(|t| t.as_deref_mut()) else { return -1 };
    let len = t.len();
    if t.update(unsafe { core::slice::from_raw_parts(px, len) }) { 0 } else { -1 }
}
#[no_mangle]
pub extern "C" fn f3d_tex_free(n: i32) { if let Some(t) = texs().get_mut(n.max(0) as usize) { *t = None } }

#[repr(C)]
pub struct CObj { mvp: [i32; 16], v: *const Vertex, nv: i32, idx: *const u16, ni: i32, tex: i32 }

#[no_mangle]
pub extern "C" fn f3d_render(dst: *mut u32, w: i32, h: i32, pitch: i32, o: *const CObj, n: i32, op: *const COpts) -> i32 {
    f3d_init();
    if dst.is_null() || w <= 0 || h <= 0 || pitch < w || n < 0 { return -1 }
    let cs = unsafe { core::slice::from_raw_parts(o, n as usize) };
    let objs: Vec<Object> = cs.iter().map(|c| {
        let m = &c.mvp;
        Object { mvp: Mat4([[m[0], m[1], m[2], m[3]], [m[4], m[5], m[6], m[7]], [m[8], m[9], m[10], m[11]], [m[12], m[13], m[14], m[15]]]),
                 verts: unsafe { core::slice::from_raw_parts(c.v, c.nv.max(0) as usize) },
                 idx: unsafe { core::slice::from_raw_parts(c.idx, c.ni.max(0) as usize) }, tex: tex(c.tex) }
    }).collect();
    let mut t = Target { px: unsafe { core::slice::from_raw_parts_mut(dst, (pitch * h) as usize) }, w: w as usize, h: h as usize, pitch: pitch as usize };
    r2::render(&mut t, &objs, &opts(op)).triangles as i32
}

static mut FR: Option<(Frame<'static>, Opts, usize, usize)> = None;
fn fr() -> &'static mut Option<(Frame<'static>, Opts, usize, usize)> { unsafe { &mut *core::ptr::addr_of_mut!(FR) } }
#[no_mangle]
pub extern "C" fn f3d_begin(w: i32, h: i32, op: *const COpts) {
    f3d_init();
    let o = opts(op);
    let mut px = [0u32; 0];
    let t = Target { px: &mut px, w: w.max(1) as usize, h: h.max(1) as usize, pitch: w.max(1) as usize };
    *fr() = Some((Frame::new(&t, &o), o, w.max(1) as usize, h.max(1) as usize));
}
#[no_mangle]
pub extern "C" fn f3d_tri(cv: *const i32, t: i32) {
    let Some((f, o, _, _)) = fr().as_mut() else { return };
    let s = unsafe { core::slice::from_raw_parts(cv, 27) };
    let v = |i: usize| -> CV { let mut c = [0; 9]; c.copy_from_slice(&s[i * 9..i * 9 + 9]); c };
    f.add(o, [v(0), v(1), v(2)], tex(t), 0);
}
#[no_mangle]
pub extern "C" fn f3d_end(dst: *mut u32, pitch: i32) -> i32 {
    let Some((f, o, w, h)) = fr().take() else { return -1 };
    let mut t = Target { px: unsafe { core::slice::from_raw_parts_mut(dst, pitch as usize * h) }, w, h, pitch: pitch as usize };
    f.finish(&mut t, &o).triangles as i32
}

fn rd(m: *const i32) -> Mat4 { let s = unsafe { core::slice::from_raw_parts(m, 16) }; Mat4([[s[0], s[1], s[2], s[3]], [s[4], s[5], s[6], s[7]], [s[8], s[9], s[10], s[11]], [s[12], s[13], s[14], s[15]]]) }
fn wr(m: *mut i32, a: Mat4) { let s = unsafe { core::slice::from_raw_parts_mut(m, 16) }; for i in 0..16 { s[i] = a.0[i / 4][i % 4] } }
#[no_mangle] pub extern "C" fn f3d_mat_ident(m: *mut i32) { wr(m, Mat4::ID) }
#[no_mangle] pub extern "C" fn f3d_mat_persp(m: *mut i32, f: i32, a: i32, n: i32, fa: i32) { wr(m, Mat4::perspective(f, a, n, fa)) }
#[no_mangle] pub extern "C" fn f3d_mat_trans(m: *mut i32, x: i32, y: i32, z: i32) { wr(m, Mat4::translate(x, y, z)) }
#[no_mangle] pub extern "C" fn f3d_mat_scale(m: *mut i32, x: i32, y: i32, z: i32) { wr(m, Mat4::scale(x, y, z)) }
#[no_mangle] pub extern "C" fn f3d_mat_rot(m: *mut i32, e: i32, a: i32) { wr(m, match e { 0 => Mat4::rot_x(a), 1 => Mat4::rot_y(a), _ => Mat4::rot_z(a) }) }
#[no_mangle] pub extern "C" fn f3d_mat_mul(o: *mut i32, a: *const i32, b: *const i32) { wr(o, rd(a).then(&rd(b))) }
#[no_mangle] pub extern "C" fn f3d_sin(a: i32) -> i32 { kcore::f3d::sin(a) }
#[no_mangle] pub extern "C" fn f3d_cos(a: i32) -> i32 { kcore::f3d::cos(a) }
