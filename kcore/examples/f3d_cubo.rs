//! `cargo run -p kcore --example f3d_cubo > cubo.ppm`
use kcore::f3d::*;
use std::io::Write;
fn main() {
    const W: usize = 320;
    const H: usize = 240;
    let mut px = vec![0u32; W * H];
    let mut t = Target { px: &mut px, w: W, h: H, pitch: W };
    t.clear(0x202030);
    let mut c = Context::new(W as i32, H as i32);
    c.mvp = Mat4::rot_y(ONE / 9).then(&Mat4::rot_x(-ONE / 12)).then(&Mat4::translate(0, 0, fx(5))).then(&Mat4::perspective(fx(2), fx(4) / 3, ONE / 2, fx(100)));
    c.draw(&mut t, &CUBE_V, &CUBE_I, &CUBE_C);
    let mut o = std::io::stdout().lock();
    write!(o, "P6\n{W} {H}\n255\n").unwrap();
    for p in px { o.write_all(&p.to_be_bytes()[1..]).unwrap() }
}
