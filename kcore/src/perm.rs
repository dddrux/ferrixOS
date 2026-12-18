//! Regras de permissao puras (testaveis no PC).

/// `kill`: root sinaliza qualquer processo; os demais so os proprios.
pub fn can_signal(caller_uid: u32, target_uid: u32) -> bool { caller_uid == 0 || caller_uid == target_uid }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn dono_e_root() { assert!(can_signal(0, 1000)); assert!(can_signal(1000, 1000)); assert!(can_signal(0, 0)); }
    #[test] fn outro_usuario_negado() { assert!(!can_signal(1000, 0)); assert!(!can_signal(1000, 1001)); }
}
