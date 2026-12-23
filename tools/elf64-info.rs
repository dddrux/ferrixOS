//! Inspecao offline de um ELF64. Nao carrega nem executa o arquivo.
#[path = "../kcore/src/elf64.rs"]
mod elf64;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args_os()
        .nth(1)
        .ok_or("informe o caminho ELF64")?;
    let bytes = std::fs::read(path)?;
    let elf = elf64::Image::parse(&bytes)?;
    println!("ELF64 x86-64 ET_DYN  entrada {:#x}", elf.entry);
    if let Some(path) = elf.interpreter {
        println!("PT_INTERP {path}")
    }
    match elf.flat_rx() {
        Ok((code, _)) => println!(
            "Segmento RX simples de {} bytes. A ABI precisa de verificacao separada.",
            code.len()
        ),
        Err(e) => println!("Perfil fora do piloto UEFI: {e}"),
    }
    Ok(())
}
