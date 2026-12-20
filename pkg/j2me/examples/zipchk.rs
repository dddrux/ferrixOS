//! Diagnostico: extrai cada entrada do jar e imprime nome, tamanho e crc OK/erro. `cargo run -p j2me --example zipchk -- JOGO.jar`
fn main() {
    let jar = std::fs::read(std::env::args().nth(1).unwrap()).unwrap();
    let z = j2me::zip::Zip::abrir(&jar).unwrap();
    for n in std::fs::read_to_string("/tmp/names.txt").unwrap().lines() {
        match z.ler(n) { Ok(d) => println!("{} {} {:x}", n, d.len(), j2me::zip::crc32(&d)), Err(e) => println!("{} ERRO {:?}", n, e) }
    }
}
