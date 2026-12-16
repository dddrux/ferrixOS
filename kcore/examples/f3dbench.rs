//! cargo run --release -p kcore --example f3dbench
fn main() {
    let t0 = std::time::Instant::now();
    print!("{}", kcore::f3d::r2::bench::run(800, 480, kcore::f3d::r2::copy_scalar, &|| t0.elapsed().as_micros() as u64));
}
