//! Copia uma imagem para um arquivo novo sem gravar blocos de zeros.
//! O chamador mantém o lock da origem e só publica a cópia depois da validação.
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom, Write};

const BLOCK: usize = 16384;
fn copy(mut src: impl Read, mut dst: impl Write + Seek, size: u64) -> io::Result<u64> {
    let mut buf = vec![0; BLOCK];
    let mut done = 0;
    let mut written = 0;
    while done < size {
        let n = (size - done).min(BLOCK as u64) as usize;
        src.read_exact(&mut buf[..n])?;
        if buf[..n].iter().all(|&b| b == 0) {
            dst.seek(SeekFrom::Current(n as i64))?;
        } else {
            dst.write_all(&buf[..n])?;
            written += n as u64;
        }
        done += n as u64;
    }
    Ok(written)
}
fn main() -> io::Result<()> {
    let mut args = std::env::args_os().skip(1);
    let src = File::open(args.next().expect("origem"))?;
    let size = src.metadata()?.len();
    let mut dest = File::create_new(args.next().expect("destino"))?;
    let written = copy(src, &mut dest, size)?;
    dest.set_len(size)?;
    dest.sync_all()?;
    println!("Copia FAT: {written} bytes enviados para escrita em {size} bytes logicos");
    Ok(())
}
#[test]
fn boundaries() {
    use std::io::Cursor;
    for n in [0, 1, BLOCK - 1, BLOCK, BLOCK + 1, 4 * BLOCK + 17] {
        let mut input = vec![0; n];
        for i in [0, BLOCK - 1, 2 * BLOCK + 3] {
            if i < n {
                input[i] = 42
            }
        }
        let mut out = Cursor::new(Vec::new());
        copy(input.as_slice(), &mut out, n as u64).unwrap();
        let mut bytes = out.into_inner();
        bytes.resize(n, 0);
        assert_eq!(bytes, input);
    }
    assert!(copy(&[][..], Cursor::new(Vec::new()), 1).is_err());
}
