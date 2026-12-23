//! MP1: tabela de paridade. Toda plataforma precisa declarar TODA funcao (os `match` nao tem `_`):
//! criar uma `Funcao` ou uma `Plataforma` sem preencher a tabela nao compila.

/// Alvos do Ferrix. UEFI ainda tem somente o shell de diagnóstico.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Plataforma { BiosI686, UefiIa32, UefiX86_64, Aarch64 }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Funcao { Boot, Video, Entrada, Disco, Usb, Som, RedeCabo, Wifi, Energia, Desktop }

/// `Pronto` = existe codigo (nao quer dizer testado em todo hardware). `Falta` = ainda nao funciona.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Estado { Pronto, Falta }

pub const PLATAFORMAS: [Plataforma; 4] = [Plataforma::BiosI686, Plataforma::UefiIa32, Plataforma::UefiX86_64, Plataforma::Aarch64];
pub const FUNCOES: [Funcao; 10] = [Funcao::Boot, Funcao::Video, Funcao::Entrada, Funcao::Disco, Funcao::Usb,
    Funcao::Som, Funcao::RedeCabo, Funcao::Wifi, Funcao::Energia, Funcao::Desktop];

pub fn estado(p: Plataforma, f: Funcao) -> Estado {
    use {Estado::*, Funcao::*, Plataforma::*};
    match p {
        // HP 2133 e PC generico i686 usam o mesmo binario
        BiosI686 => match f {
            Boot | Video | Entrada | Disco | Usb | Som | RedeCabo | Energia | Desktop => Pronto,
            Wifi => Falta, // WPA2 pronto, falta o radio
        },
        UefiIa32 | UefiX86_64 => match f {
            Boot | Video | Entrada => Pronto,
            Disco | Usb | Som | RedeCabo | Wifi | Energia | Desktop => Falta,
        },
        Aarch64 => match f {
            Boot | Video | Entrada | Disco | Usb | Som | RedeCabo | Wifi | Energia | Desktop => Falta,
        },
    }
}

pub fn faltando(p: Plataforma) -> impl Iterator<Item = Funcao> {
    FUNCOES.into_iter().filter(move |&f| estado(p, f) == Estado::Falta)
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn pc_atual_so_deve_o_wifi() {
        assert!(faltando(Plataforma::BiosI686).eq([Funcao::Wifi]));
    }
    #[test]
    fn uefi_apenas_console() {
        for p in &PLATAFORMAS[1..3] { assert_eq!(faltando(*p).count(), 7); }
        assert_eq!(faltando(Plataforma::Aarch64).count(), FUNCOES.len());
    }
}
