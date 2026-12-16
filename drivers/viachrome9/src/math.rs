//! Matemática 3D no_std (sem libm): seno/cosseno/sqrt aproximados, Vec4 e Mat4 (coluna-maior).
pub const PI: f32 = 3.14159265;
pub fn sqrt(x: f32) -> f32 { if x <= 0.0 { return 0.0 } let mut g = if x > 1.0 { x * 0.5 } else { 1.0 }; for _ in 0..12 { g = 0.5 * (g + x / g) } g }
pub fn sin(mut x: f32) -> f32 {
    let t = 2.0 * PI; x -= t * ((x / t) as i32 as f32);
    if x > PI { x -= t } if x < -PI { x += t }
    let b = 1.27323954 * x - 0.405284735 * x * (if x < 0.0 { -x } else { x });
    let p = 0.225 * (b * (if b < 0.0 { -b } else { b }) - b) + b; p
}
pub fn cos(x: f32) -> f32 { sin(x + PI / 2.0) }

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Vec4 { pub x: f32, pub y: f32, pub z: f32, pub w: f32 }
impl Vec4 { pub const fn new(x: f32, y: f32, z: f32, w: f32) -> Self { Self { x, y, z, w } } }

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mat4(pub [f32; 16]); // m[col*4+row]
impl Mat4 {
    pub const I: Mat4 = Mat4([1.,0.,0.,0., 0.,1.,0.,0., 0.,0.,1.,0., 0.,0.,0.,1.]);
    pub fn mul(&self, o: &Mat4) -> Mat4 {
        let mut r = [0f32; 16];
        for c in 0..4 { for rw in 0..4 { let mut s = 0.0; for k in 0..4 { s += self.0[k*4+rw] * o.0[c*4+k] } r[c*4+rw] = s } }
        Mat4(r)
    }
    pub fn apply(&self, v: Vec4) -> Vec4 {
        let m = &self.0;
        Vec4::new(m[0]*v.x+m[4]*v.y+m[8]*v.z+m[12]*v.w, m[1]*v.x+m[5]*v.y+m[9]*v.z+m[13]*v.w,
                  m[2]*v.x+m[6]*v.y+m[10]*v.z+m[14]*v.w, m[3]*v.x+m[7]*v.y+m[11]*v.z+m[15]*v.w)
    }
    pub fn translate(x: f32, y: f32, z: f32) -> Mat4 { let mut m = Self::I; m.0[12]=x; m.0[13]=y; m.0[14]=z; m }
    pub fn rot_y(a: f32) -> Mat4 { let (s, c) = (sin(a), cos(a)); let mut m = Self::I; m.0[0]=c; m.0[8]=s; m.0[2]=-s; m.0[10]=c; m }
    pub fn rot_x(a: f32) -> Mat4 { let (s, c) = (sin(a), cos(a)); let mut m = Self::I; m.0[5]=c; m.0[9]=-s; m.0[6]=s; m.0[10]=c; m }
    /// Projeção perspectiva (z de clip em [-w, w]); fov vertical em radianos.
    pub fn perspective(fovy: f32, aspect: f32, n: f32, f: f32) -> Mat4 {
        let t = sin(fovy / 2.0) / cos(fovy / 2.0); let mut m = Mat4([0.; 16]);
        m.0[0] = 1.0 / (t * aspect); m.0[5] = 1.0 / t;
        m.0[10] = (f + n) / (n - f); m.0[11] = -1.0; m.0[14] = 2.0 * f * n / (n - f); m
    }
}
